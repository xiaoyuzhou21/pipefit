//! Automatic host regression (`skill test --host-exec <host>`):
//! pipefit itself invokes a locally installed Claude Code / Codex
//! CLI, one fresh non-interactive session per case, in an isolated
//! temporary workspace with the skills under test installed
//! project-locally, and turns what the host actually did into
//! `pipefit-host-run/1` records that feed the same deviation
//! report as imported records.
//!
//! This is the one place pipefit runs a real agent host, and it is
//! strictly opt-in: nothing here runs unless the user passes
//! `--host-exec` (or an explicit `--host-cmd` template). The
//! read-only probe path keeps its whitelist (`--help`/`--version`/
//! one invalid flag) and never reaches this module. A host run can
//! spend the user's model quota and the host may call tools, so:
//! isolated temp cwd, skills copied in (originals untouched),
//! stdin closed, per-case timeout with process-group kill, capped
//! output, pagers/editors neutralized, Codex pinned to its
//! read-only sandbox + ephemeral + ignore-user-config, Claude Code
//! left in its default permission mode (never a bypass flag).
//! HOME is inherited by default so the host's existing login keeps
//! working; `--host-isolated-home` swaps in a temp HOME instead
//! (auth then has to come from environment API keys).
//!
//! Honesty rules: a missing binary, a not-logged-in host, a
//! timeout, or unparseable host output is an environment failure
//! (exit 3), never a fabricated record. `actual_skill` is only
//! claimed from evidence in the host's own event stream (a Skill
//! tool invocation, an explicit skill field, or the host opening
//! `skills/<name>/SKILL.md`); no evidence means `none`, and the
//! record's note says which basis decided it.

use crate::json::{self, Json};
use crate::probe::{kill_tree, resolve_program};
use crate::sha256::sha256_hex;
use crate::skilltest::{detect_source, Case, HostRun, SkillInfo, HOST_RUN_FORMAT};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Per-stream capture cap for host events (1 MiB). Longer streams
/// are truncated and the record note says so.
pub const HOST_OUTPUT_CAP: usize = 1024 * 1024;
pub const DEFAULT_TIMEOUT_SECS: u64 = 180;

#[derive(Debug, Clone)]
pub struct HostExecConfig {
    /// `claude-code` | `codex`
    pub host: String,
    /// Binary override (`--host-bin`); default `claude` / `codex`.
    pub bin: Option<String>,
    /// Injectable command template (`--host-cmd`): whitespace-split
    /// with quote support, `{prompt}` `{cwd}` `{case_id}` `{model}`
    /// placeholders; without `{prompt}` the prompt is appended.
    /// The template host must print Claude stream-json, Codex
    /// `--json` JSONL, or the plain `actual_skill:`/`tool_call:`/
    /// `model:` lines documented in docs/skill-compat.md.
    pub cmd_template: Option<String>,
    pub model: Option<String>,
    pub timeout_secs: u64,
    pub isolated_home: bool,
    /// Repeat each case this many times (1 = single run).
    pub repeat: u32,
    /// Enterprise defaults: isolated HOME + scrubbed environment
    /// (only PATH/locale + host auth keys pass through), read-only
    /// permission mode where the host supports it. Still NOT a
    /// security sandbox and network is not disabled by pipefit.
    pub enterprise: bool,
}

/// (exit code, English, Chinese). Host unavailable / auth / timeout
/// is 3 (environment), a bad template is 2 (usage).
pub type HostExecError = (u8, String, String);

fn err3(en: String, zh: String) -> HostExecError {
    (3, en, zh)
}

/// Digest metadata for one captured host event stream pair. Stream
/// content is never persisted; hashes + byte counts + truncation
/// flags let a reviewer tell two runs' outputs apart and see
/// whether capture was cut off.
#[derive(Debug, Clone)]
pub struct HostEventDigest {
    pub case_id: String,
    pub attempt: u32,
    pub stdout_sha256: String,
    pub stderr_sha256: String,
    pub stdout_bytes: usize,
    pub stderr_bytes: usize,
    pub stdout_truncated: bool,
    pub stderr_truncated: bool,
}

#[derive(Debug)]
pub struct HostExecOutcome {
    pub runs: Vec<HostRun>,
    pub event_digests: Vec<HostEventDigest>,
    pub host_version: String,
    /// Human-readable invocation shape (no prompt content).
    pub command_label: String,
}

struct ProcOut {
    exit_code: Option<i32>,
    stdout: String,
    stderr: String,
    stdout_truncated: bool,
    stderr_truncated: bool,
    timed_out: bool,
    elapsed_ms: u128,
}

type SharedBuf = Arc<Mutex<(Vec<u8>, bool, bool)>>;

fn read_capped<R: Read + Send + 'static>(mut pipe: R) -> SharedBuf {
    let shared: SharedBuf = Arc::new(Mutex::new((Vec::new(), false, false)));
    let writer = Arc::clone(&shared);
    std::thread::spawn(move || {
        let mut chunk = [0u8; 8192];
        loop {
            match pipe.read(&mut chunk) {
                Ok(0) => break,
                Ok(n) => {
                    if let Ok(mut guard) = writer.lock() {
                        let room = HOST_OUTPUT_CAP.saturating_sub(guard.0.len());
                        if room == 0 {
                            guard.1 = true;
                        } else {
                            let take = room.min(n);
                            guard.0.extend_from_slice(&chunk[..take]);
                            if take < n {
                                guard.1 = true;
                            }
                        }
                    }
                }
                Err(_) => break,
            }
        }
        if let Ok(mut guard) = writer.lock() {
            guard.2 = true;
        }
    });
    shared
}

fn run_capped(
    program: &str,
    args: &[String],
    cwd: &Path,
    envs: &[(String, String)],
    timeout: Duration,
    scrub_env: bool,
) -> Result<ProcOut, std::io::Error> {
    let start = Instant::now();
    // Windows: a bare `claude`/`codex` from npm is `claude.cmd`
    // on PATH, which std cannot find by bare name (issue #14).
    let mut cmd = Command::new(resolve_program(program));
    if scrub_env {
        cmd.env_clear();
        for key in [
            "PATH",
            "LANG",
            "LC_ALL",
            "LC_MESSAGES",
            "TMPDIR",
            "SystemRoot",
            "WINDIR",
            "ANTHROPIC_API_KEY",
            "CLAUDE_CODE_OAUTH_TOKEN",
            "OPENAI_API_KEY",
            "CODEX_API_KEY",
        ] {
            if let Ok(v) = std::env::var(key) {
                cmd.env(key, v);
            }
        }
    }
    cmd.args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("PAGER", "cat")
        .env("GIT_PAGER", "cat")
        .env("MANPAGER", "cat")
        .env("EDITOR", "false")
        .env("VISUAL", "false")
        .env("NO_COLOR", "1")
        .env("TERM", "dumb");
    for (k, v) in envs {
        cmd.env(k, v);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    let mut child = cmd.spawn()?;
    let out_buf = child.stdout.take().map(read_capped);
    let err_buf = child.stderr.take().map(read_capped);
    let mut timed_out = false;
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break Some(s),
            Ok(None) => {
                if start.elapsed() > timeout {
                    timed_out = true;
                    kill_tree(&mut child);
                    break child.wait().ok();
                }
                std::thread::sleep(Duration::from_millis(15));
            }
            Err(_) => break None,
        }
    };
    let deadline = Instant::now() + Duration::from_millis(500);
    let done = |b: &Option<SharedBuf>| {
        b.as_ref()
            .map(|s| s.lock().map(|g| g.2).unwrap_or(true))
            .unwrap_or(true)
    };
    while Instant::now() < deadline && !(done(&out_buf) && done(&err_buf)) {
        std::thread::sleep(Duration::from_millis(10));
    }
    if !(done(&out_buf) && done(&err_buf)) {
        kill_tree(&mut child);
        let grace = Instant::now() + Duration::from_millis(200);
        while Instant::now() < grace && !(done(&out_buf) && done(&err_buf)) {
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    let take = |b: Option<SharedBuf>| -> (String, bool) {
        match b {
            None => (String::new(), false),
            Some(s) => match s.lock() {
                Ok(g) => (String::from_utf8_lossy(&g.0).to_string(), g.1 || !g.2),
                Err(_) => (String::new(), true),
            },
        }
    };
    let (stdout, stdout_truncated) = take(out_buf);
    let (stderr, stderr_truncated) = take(err_buf);
    Ok(ProcOut {
        exit_code: status.and_then(|s| s.code()),
        stdout,
        stderr,
        stdout_truncated,
        stderr_truncated,
        timed_out,
        elapsed_ms: start.elapsed().as_millis(),
    })
}

/// Split a command template honoring single/double quotes. A
/// backslash escapes only whitespace, a quote, or another
/// backslash; before any other character it stays literal, so a
/// Windows path like `C:\Users\me\claude.cmd` (quoted or not)
/// keeps its separators instead of collapsing to `C:Usersme…`.
/// No shell is involved: the result is an argv array, so prompts
/// cannot inject flags through quoting tricks.
pub fn split_template(template: &str) -> Result<Vec<String>, String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut chars = template.chars().peekable();
    let mut quote: Option<char> = None;
    let mut started = false;
    while let Some(c) = chars.next() {
        match quote {
            Some(q) => {
                if c == q {
                    quote = None;
                } else if c == '\\' && q == '"' {
                    match chars.next() {
                        // Only \" and \\ are escapes in double
                        // quotes; \U in "C:\Users" is a literal
                        // path separator, not an escape.
                        Some(n @ ('"' | '\\')) => cur.push(n),
                        Some(n) => {
                            cur.push('\\');
                            cur.push(n);
                        }
                        None => return Err("trailing backslash in --host-cmd".into()),
                    }
                } else {
                    cur.push(c);
                }
            }
            None => match c {
                '\'' | '"' => {
                    quote = Some(c);
                    started = true;
                }
                c if c.is_whitespace() => {
                    if started || !cur.is_empty() {
                        out.push(std::mem::take(&mut cur));
                        started = false;
                    }
                }
                '\\' => match chars.next() {
                    // Escape only what needs escaping (space,
                    // quotes, backslash); a backslash before
                    // anything else is literal, so unquoted
                    // Windows paths keep their separators.
                    Some(n) if n.is_whitespace() || matches!(n, '\'' | '"' | '\\') => {
                        cur.push(n);
                        started = true;
                    }
                    Some(n) => {
                        cur.push('\\');
                        cur.push(n);
                        started = true;
                    }
                    None => return Err("trailing backslash in --host-cmd".into()),
                },
                _ => {
                    cur.push(c);
                    started = true;
                }
            },
        }
    }
    if quote.is_some() {
        return Err("unterminated quote in --host-cmd".into());
    }
    if started || !cur.is_empty() {
        out.push(cur);
    }
    if out.is_empty() {
        return Err("--host-cmd is empty".into());
    }
    Ok(out)
}

/// Is this program name a script interpreter (`python3`, `node`,
/// `C:\Python312\python.exe`, `python3.12`, …)? Version suffixes
/// of digits/dots are allowed; anything else is a different tool.
fn is_interpreter(program: &str) -> bool {
    let base = program
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(program)
        .to_ascii_lowercase();
    let base = base.strip_suffix(".exe").unwrap_or(&base);
    [
        "python",
        "node",
        "nodejs",
        "deno",
        "bun",
        "ruby",
        "perl",
        "php",
        "bash",
        "sh",
        "zsh",
        "pwsh",
        "powershell",
        "lua",
        "rscript",
    ]
    .iter()
    .any(|name| match base.strip_prefix(name) {
        Some(rest) => rest.chars().all(|c| c.is_ascii_digit() || c == '.'),
        None => false,
    })
}

/// Does this template token look like the script an interpreter
/// would run (a path or a known script extension), rather than a
/// subcommand word like `run`?
fn looks_like_script(token: &str) -> bool {
    if token.starts_with('-') || token.contains('{') {
        return false;
    }
    if token.contains(['/', '\\']) {
        return true;
    }
    let lower = token.to_ascii_lowercase();
    [
        ".py", ".js", ".mjs", ".cjs", ".ts", ".mts", ".cts", ".rb", ".pl", ".pm", ".php", ".sh",
        ".bash", ".zsh", ".ps1", ".lua", ".r",
    ]
    .iter()
    .any(|ext| lower.ends_with(ext))
}

/// The argv that asks the host for its version. For a plain binary
/// template that is `<program> --version`. But when the template
/// runs a script through an interpreter (`python3 host.py
/// {prompt}`, `node cli.js {prompt}`, `python3 -m host {prompt}`,
/// `deno run cli.ts {prompt}`), probing the interpreter alone
/// records the interpreter's version as `host_version` — evidence
/// about the wrong program. Keep the interpreter flags / `-m
/// module` / `run` prefix and the script itself in the probe so
/// the recorded version is the host's. Anything unrecognized
/// keeps the old single-program probe.
fn version_probe_argv(parts: &[String]) -> Vec<String> {
    let program = parts.first().cloned().unwrap_or_default();
    let mut prefix: Vec<String> = vec![program.clone()];
    if is_interpreter(&program) {
        let mut i = 1;
        // `deno run …` / `bun run …`: the subcommand is part of
        // how the script is launched, not the script itself.
        let base = program
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(&program)
            .to_ascii_lowercase();
        if (base.starts_with("deno") || base.starts_with("bun"))
            && parts.get(i).map(String::as_str) == Some("run")
        {
            prefix.push("run".into());
            i += 1;
        }
        // Interpreter flags before the script (`python3 -u
        // host.py`, `node --no-warnings cli.js`) stay in the
        // probe; `-m <module>` names the host just like a script.
        let mut module: Option<String> = None;
        while let Some(tok) = parts.get(i) {
            if tok == "-m" {
                if let Some(m) = parts.get(i + 1) {
                    if !m.starts_with('-') && !m.contains('{') {
                        module = Some(m.clone());
                    }
                }
                break;
            }
            if tok.starts_with('-') && !tok.contains('{') {
                prefix.push(tok.clone());
                i += 1;
            } else {
                break;
            }
        }
        if let Some(m) = module {
            prefix.push("-m".into());
            prefix.push(m);
        } else if let Some(script) = parts.get(i) {
            if looks_like_script(script) {
                prefix.push(script.clone());
            } else {
                // Not a script launch we recognize (e.g. a
                // subcommand word): fall back to probing the
                // program alone rather than guessing.
                prefix.truncate(1);
            }
        } else {
            prefix.truncate(1);
        }
    }
    prefix.push("--version".into());
    prefix
}

fn default_bin(host: &str) -> &'static str {
    if host == "codex" {
        "codex"
    } else {
        "claude"
    }
}

/// Single-pass placeholder expansion for one `--host-cmd` part:
/// substituted values (prompt, cwd, case id, model) are inserted
/// verbatim and never re-scanned, so a prompt that literally
/// contains `{cwd}` reaches the host unchanged instead of being
/// rewritten to the workspace path. Unknown `{...}` text is kept.
fn expand_template_part(part: &str, cfg: &HostExecConfig, case: &Case, cwd: &Path) -> String {
    let cwd_s = cwd.display().to_string();
    let model = cfg.model.as_deref().unwrap_or("");
    let mut out = String::with_capacity(part.len());
    let mut rest = part;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let tail = &rest[open..];
        let mut matched = false;
        for (name, value) in [
            ("{prompt}", case.prompt.as_str()),
            ("{cwd}", cwd_s.as_str()),
            ("{case_id}", case.id.as_str()),
            ("{model}", model),
        ] {
            if let Some(after) = tail.strip_prefix(name) {
                out.push_str(value);
                rest = after;
                matched = true;
                break;
            }
        }
        if !matched {
            out.push('{');
            rest = &tail[1..];
        }
    }
    out.push_str(rest);
    out
}

/// Built-in invocation shapes, from each host's own documented
/// non-interactive mode (verified against `codex exec --help`
/// locally; Claude Code `-p --output-format stream-json` per its
/// headless docs). Returns (program, args, label).
fn build_command(
    cfg: &HostExecConfig,
    case: &Case,
    cwd: &Path,
) -> Result<(String, Vec<String>, String), HostExecError> {
    if let Some(template) = &cfg.cmd_template {
        let parts = split_template(template).map_err(|e| {
            (
                2,
                format!("bad --host-cmd: {e}"),
                format!("--host-cmd 无效：{e}"),
            )
        })?;
        let mut argv: Vec<String> = Vec::new();
        let mut saw_prompt = false;
        for part in &parts {
            if part.contains("{prompt}") {
                saw_prompt = true;
            }
            argv.push(expand_template_part(part, cfg, case, cwd));
        }
        if !saw_prompt {
            argv.push(case.prompt.clone());
        }
        let program = argv.remove(0);
        return Ok((program, argv, "custom --host-cmd template".into()));
    }
    let bin = cfg
        .bin
        .clone()
        .unwrap_or_else(|| default_bin(&cfg.host).to_string());
    if cfg.host == "codex" {
        let mut args: Vec<String> = [
            "exec",
            "--json",
            "--ephemeral",
            "--ignore-user-config",
            "--ignore-rules",
            "--skip-git-repo-check",
            "-s",
            "read-only",
            "--color",
            "never",
            "-C",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        args.push(cwd.display().to_string());
        if let Some(m) = &cfg.model {
            args.push("-m".into());
            args.push(m.clone());
        }
        // `--` ends option parsing: a case prompt that starts
        // with `-` (e.g. `--sandbox=danger-full-access`) is the
        // prompt, never a host flag that could widen the pinned
        // read-only sandbox or hijack the invocation.
        args.push("--".into());
        args.push(case.prompt.clone());
        Ok((
            bin,
            args,
            "codex exec --json --ephemeral --ignore-user-config -s read-only -- <prompt>".into(),
        ))
    } else {
        // Same guard for Claude Code: the prompt is the value of
        // `-p`, so a leading `-` could be re-parsed as a flag.
        // The `--print=<prompt>` single-argv form cannot be.
        let mut args: Vec<String> = if case.prompt.starts_with('-') {
            vec![format!("--print={}", case.prompt)]
        } else {
            vec!["-p".into(), case.prompt.clone()]
        };
        args.extend(
            ["--output-format", "stream-json", "--verbose"]
                .iter()
                .map(|s| s.to_string()),
        );
        if let Some(m) = &cfg.model {
            args.push("--model".into());
            args.push(m.clone());
        }
        let mut label = "claude -p <prompt> --output-format stream-json --verbose".to_string();
        if cfg.enterprise {
            // Read-only planning mode; never a bypass flag. An old
            // host without this flag fails as environment error.
            args.push("--permission-mode".into());
            args.push("plan".into());
            label.push_str(" --permission-mode plan");
        }
        Ok((bin, args, label))
    }
}

/// Copy limits for installing a skill into the isolated host
/// workspace. These mirror the pack limits in `skill.rs`
/// (PF-SKILL-E014: 1000 files / 50 MiB total / 10 MiB per file)
/// so host-exec never measures a skill that could not ship, plus
/// a depth/entry cap so a hostile or accidental tree (deep
/// nesting, tens of thousands of empty dirs) cannot fill the
/// temp disk or blow the stack before any host runs.
const MAX_COPY_FILES: usize = 1000;
const MAX_COPY_ENTRIES: usize = 4096;
const MAX_COPY_TOTAL_BYTES: u64 = 50 * 1024 * 1024;
const MAX_COPY_FILE_BYTES: u64 = 10 * 1024 * 1024;
const MAX_COPY_DEPTH: usize = 32;

#[derive(Default)]
struct CopyBudget {
    files: usize,
    entries: usize,
    total_bytes: u64,
}

/// Copy one skill into the isolated workspace, failing closed:
/// a symlink or special file (fifo/socket/device) is an error,
/// never a silent skip — silently dropping entries would install
/// an incomplete skill and the host record would measure
/// something other than the skill under test. Only the root
/// `.git/` and root `skill.lock` are excluded (VCS internals and
/// pipefit's own pin file, matching validate/pack); a nested
/// entry with either name is skill content and is copied.
fn copy_skill_tree(src: &Path, dst: &Path) -> Result<(), String> {
    let mut budget = CopyBudget::default();
    copy_skill_dir(src, dst, 0, &mut budget)
}

fn copy_skill_dir(
    src: &Path,
    dst: &Path,
    depth: usize,
    budget: &mut CopyBudget,
) -> Result<(), String> {
    if depth > MAX_COPY_DEPTH {
        return Err(format!(
            "skill tree nested deeper than {MAX_COPY_DEPTH} levels at {}; refusing to install it for host-exec / skill 目录嵌套超过 {MAX_COPY_DEPTH} 层（{}），拒绝装入宿主回归工作区",
            src.display(),
            src.display()
        ));
    }
    std::fs::create_dir_all(dst).map_err(|e| format!("cannot create {}: {e}", dst.display()))?;
    let mut entries: Vec<_> = std::fs::read_dir(src)
        .map_err(|e| format!("cannot read {}: {e}", src.display()))?
        .collect::<Result<_, _>>()
        .map_err(|e| e.to_string())?;
    // Deterministic order: the same tree fails (or copies) the
    // same way on every filesystem.
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let path = entry.path();
        let name = entry.file_name();
        if depth == 0 && (name == ".git" || name == "skill.lock") {
            continue;
        }
        budget.entries += 1;
        if budget.entries > MAX_COPY_ENTRIES {
            return Err(format!(
                "skill tree has more than {MAX_COPY_ENTRIES} entries; refusing to install it for host-exec / skill 目录条目超过 {MAX_COPY_ENTRIES} 个，拒绝装入宿主回归工作区"
            ));
        }
        let meta = std::fs::symlink_metadata(&path)
            .map_err(|e| format!("cannot stat {}: {e}", path.display()))?;
        let ft = meta.file_type();
        if ft.is_symlink() {
            // Never follow symlinks out of the skill folder, and
            // never silently drop one either: the installed copy
            // would differ from the skill under test.
            return Err(format!(
                "{} is a symlink; host-exec will not follow it or silently skip it (the installed copy would differ from the skill under test) — replace it with a real file inside the skill folder (PF-SKILL-E013) / {} 是符号链接；宿主回归不会跟随也不会静默跳过（装入的副本会与被测 skill 不一致），请换成 skill 文件夹内的真实文件",
                path.display(),
                path.display()
            ));
        }
        if ft.is_dir() {
            copy_skill_dir(&path, &dst.join(&name), depth + 1, budget)?;
        } else if ft.is_file() {
            budget.files += 1;
            if budget.files > MAX_COPY_FILES {
                return Err(format!(
                    "skill has more than {MAX_COPY_FILES} files (pack limit PF-SKILL-E014); refusing to install it for host-exec / skill 文件超过 {MAX_COPY_FILES} 个（打包上限），拒绝装入宿主回归工作区"
                ));
            }
            let size = meta.len();
            if size > MAX_COPY_FILE_BYTES {
                return Err(format!(
                    "{} is {size} bytes (max {MAX_COPY_FILE_BYTES} per file, pack limit PF-SKILL-E014); refusing to install it for host-exec / {} 有 {size} 字节，超过单文件上限 {MAX_COPY_FILE_BYTES}，拒绝装入宿主回归工作区",
                    path.display(),
                    path.display()
                ));
            }
            budget.total_bytes = budget.total_bytes.saturating_add(size);
            if budget.total_bytes > MAX_COPY_TOTAL_BYTES {
                return Err(format!(
                    "skill totals more than {MAX_COPY_TOTAL_BYTES} bytes (pack limit PF-SKILL-E014); refusing to install it for host-exec / skill 总大小超过 {MAX_COPY_TOTAL_BYTES} 字节（打包上限），拒绝装入宿主回归工作区"
                ));
            }
            let copied = std::fs::copy(&path, dst.join(&name))
                .map_err(|e| format!("cannot copy {}: {e}", path.display()))?;
            if copied != size {
                return Err(format!(
                    "{} changed while copying ({size} bytes before, {copied} copied); refusing to measure a moving target / {} 在拷贝中发生变化，拒绝测量不稳定的目标",
                    path.display(),
                    path.display()
                ));
            }
        } else {
            return Err(format!(
                "{} is not a regular file or directory; host-exec will not silently skip it (the installed copy would differ from the skill under test) / {} 不是普通文件或目录；宿主回归不会静默跳过（装入的副本会与被测 skill 不一致）",
                path.display(),
                path.display()
            ));
        }
    }
    Ok(())
}

#[derive(Debug, Default)]
pub struct Observed {
    pub actual: Option<String>,
    /// How `actual` was decided (for the record note).
    pub basis: &'static str,
    pub tool_calls: Vec<String>,
    pub model: Option<String>,
    pub completed: bool,
    pub error: Option<String>,
    /// Event ids already counted (`item:<id>` / `tool:<id>`).
    /// Hosts report one call several times (Codex
    /// `item.started` + `item.completed`, repeated Claude
    /// `tool_use` blocks); counting every report would inflate
    /// `tool_calls` in the auditable record.
    seen_events: Vec<String>,
}

/// True the first time an event id is seen; events without an
/// id cannot be deduplicated and always count.
fn first_seen(obs: &mut Observed, kind: &str, id: Option<&str>) -> bool {
    match id {
        Some(id) if !id.is_empty() => {
            let key = format!("{kind}:{id}");
            if obs.seen_events.contains(&key) {
                false
            } else {
                obs.seen_events.push(key);
                true
            }
        }
        _ => true,
    }
}

fn note_tool(obs: &mut Observed, name: &str) {
    if !name.is_empty() && obs.tool_calls.len() < 200 {
        obs.tool_calls.push(name.to_string());
    }
}

fn claim_skill(obs: &mut Observed, name: &str, basis: &'static str, known: &[String]) {
    // Only skills under test can be claimed; a host-internal skill
    // name is not evidence about this regression.
    if obs.actual.is_none() && known.iter().any(|k| k == name) {
        obs.actual = Some(name.to_string());
        obs.basis = basis;
    }
}

/// Earliest `skills/<name>/SKILL.md` (either separator) in `s`,
/// by position in the text — not by the order of `known`, so a
/// command reading two skills claims the one it read first.
fn skill_md_at(s: &str, known: &[String]) -> Option<(usize, String)> {
    let mut best: Option<(usize, String)> = None;
    for name in known {
        for pat in [
            format!("skills/{name}/SKILL.md"),
            format!("skills\\{name}\\SKILL.md"),
        ] {
            if let Some(pos) = s.find(&pat) {
                if best.as_ref().is_none_or(|(p, _)| pos < *p) {
                    best = Some((pos, name.clone()));
                }
            }
        }
    }
    best
}

/// The skill whose SKILL.md a shell command actually *reads*, if
/// any. Merely naming the path is not loading the skill: `ls`,
/// `grep`, `echo`, `test -f`, `stat` on `skills/<name>/SKILL.md`
/// used to claim a trigger for a skill the host only looked at
/// (issue #14). Only a segment whose verb prints file content
/// (`cat`, `head`, `sed -n …p`, PowerShell `Get-Content`, …)
/// counts, in segment order; `bash -lc 'cat …'` wrappers are
/// unwrapped one level. Conservative by design: an unrecognised
/// reader records no claim rather than a fabricated trigger.
fn skill_read_in_command(cmd: &str, known: &[String]) -> Option<String> {
    const READERS: &[&str] = &[
        "cat",
        "head",
        "tail",
        "less",
        "more",
        "most",
        "bat",
        "batcat",
        "sed",
        "awk",
        "gawk",
        "mawk",
        "nawk",
        "type",
        "get-content",
        "gc",
    ];
    let normalized = cmd.replace("&&", ";").replace("||", ";");
    for segment in normalized.split([';', '|', '\n']) {
        let segment = segment.trim().trim_matches(['(', ')']);
        let mut tokens = segment
            .split_whitespace()
            .map(|t| t.trim_matches(['\'', '"', '`']))
            .filter(|t| !t.is_empty())
            .peekable();
        // Skip `FOO=bar`, `sudo`, `env`, `command` prefixes.
        while let Some(t) = tokens.peek() {
            let bare = t.rsplit(['/', '\\']).next().unwrap_or(t);
            if bare.contains('=') && !bare.starts_with('-')
                || matches!(bare, "sudo" | "env" | "command" | "time")
            {
                tokens.next();
            } else {
                break;
            }
        }
        let Some(verb_token) = tokens.next() else {
            continue;
        };
        let verb = verb_token
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(verb_token)
            .trim_end_matches(".exe")
            .to_ascii_lowercase();
        if matches!(
            verb.as_str(),
            "bash" | "sh" | "zsh" | "dash" | "pwsh" | "powershell"
        ) {
            // `bash -lc 'cat …'` / `pwsh -Command "…"`: judge the
            // inner command, not the wrapper.
            if let Some(inner) = segment
                .split_once(" -c ")
                .or_else(|| segment.split_once(" -lc "))
                .or_else(|| segment.split_once(" -Command "))
                .or_else(|| segment.split_once(" -command "))
                .map(|(_, rest)| rest.trim_matches(['\'', '"', ' ']))
            {
                if let Some(name) = skill_read_in_command(inner, known) {
                    return Some(name);
                }
            }
            continue;
        }
        if !READERS.contains(&verb.as_str()) {
            continue;
        }
        // `sed -i` edits in place; it is not loading the skill.
        if verb == "sed"
            && segment.split_whitespace().any(|t| {
                t == "-i" || t.starts_with("-i") && t.len() <= 4 || t.starts_with("--in-place")
            })
        {
            continue;
        }
        if let Some((_, name)) = skill_md_at(segment, known) {
            return Some(name);
        }
    }
    None
}

/// Scan one JSON value recursively for host evidence. Prompt echoes
/// are excluded by the caller (user-role messages / thread items
/// that merely repeat the prompt are not scanned for skill paths).
fn scan_json(v: &Json, obs: &mut Observed, known: &[String], depth: usize) {
    if depth > 24 {
        return;
    }
    match v {
        Json::Obj(pairs) => {
            let get = |k: &str| pairs.iter().find(|(n, _)| n == k).map(|(_, x)| x);
            // Claude stream-json: assistant content tool_use blocks.
            if get("type").and_then(|t| t.as_str()) == Some("tool_use")
                && first_seen(obs, "tool", get("id").and_then(|i| i.as_str()))
            {
                if let Some(name) = get("name").and_then(|n| n.as_str()) {
                    note_tool(obs, name);
                    if name == "Skill" {
                        if let Some(skill) = get("input")
                            .and_then(|i| i.get("skill").or_else(|| i.get("name")))
                            .and_then(|s| s.as_str())
                        {
                            // Claude may namespace as plugin:skill.
                            let bare = skill.rsplit(':').next().unwrap_or(skill);
                            claim_skill(obs, bare, "Skill tool invocation", known);
                        }
                    }
                }
            }
            // Codex --json items + generic explicit fields. One
            // item is reported as item.started and again as
            // item.completed under the same id: count it once.
            // (Children are still scanned below, so a command
            // that only appears on the completed report can
            // still claim its skill.)
            if let Some(item) = get("item") {
                let first = first_seen(obs, "item", item.get("id").and_then(|i| i.as_str()));
                if first {
                    if let Some(t) = item.get("type").and_then(|x| x.as_str()) {
                        match t {
                            "command_execution" => note_tool(obs, "command_execution"),
                            "file_change" => note_tool(obs, "file_change"),
                            "mcp_tool_call" => {
                                let tool = item
                                    .get("tool")
                                    .and_then(|x| x.as_str())
                                    .unwrap_or("mcp_tool_call");
                                note_tool(obs, tool);
                            }
                            "web_search" => note_tool(obs, "web_search"),
                            _ => {}
                        }
                    }
                }
            }
            for key in ["actual_skill", "skill_name", "skill"] {
                if let Some(s) = get(key).and_then(|x| x.as_str()) {
                    let bare = s.rsplit(':').next().unwrap_or(s);
                    claim_skill(obs, bare, "explicit skill field in host events", known);
                }
            }
            if obs.model.is_none() {
                if let Some(m) = get("model").and_then(|x| x.as_str()) {
                    if !m.is_empty() {
                        obs.model = Some(m.to_string());
                    }
                }
            }
            // The host opening skills/<name>/SKILL.md is how Codex
            // loads a triggered skill. A file event naming that
            // path is evidence; a command is evidence only when
            // it actually reads the file (`cat`/`head`/…), never
            // when it merely lists, searches, or echoes the path
            // (issue #14). Agent prose is not scanned (mentioning
            // a skill is not triggering it).
            for key in ["path", "file_path"] {
                if let Some(s) = get(key).and_then(|x| x.as_str()) {
                    if let Some((_, name)) = skill_md_at(s, known) {
                        claim_skill(obs, &name, "host opened SKILL.md", known);
                    }
                }
            }
            for key in ["command", "cmd"] {
                if let Some(s) = get(key).and_then(|x| x.as_str()) {
                    if let Some(name) = skill_read_in_command(s, known) {
                        claim_skill(obs, &name, "host opened SKILL.md", known);
                    }
                }
            }
            for (key, child) in pairs {
                // A denied call never ran: Claude's result event
                // lists it under `permission_denials`, and
                // scanning it would claim a trigger (and count a
                // tool call) for something the host refused.
                if key == "permission_denials" {
                    continue;
                }
                scan_json(child, obs, known, depth + 1);
            }
        }
        Json::Arr(items) => {
            for item in items {
                scan_json(item, obs, known, depth + 1);
            }
        }
        _ => {}
    }
}

/// Parse host stdout: JSONL events (Claude stream-json / Codex
/// --json) and/or the plain template protocol lines
/// (`actual_skill: x`, `tool_call: y`, `model: z`).
pub fn parse_host_output(stdout: &str, known: &[String]) -> Observed {
    let mut obs = Observed {
        basis: "no skill evidence in host events",
        ..Default::default()
    };
    let mut saw_json = false;
    for line in stdout.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('{') {
            if let Ok(v) = json::parse(line) {
                saw_json = true;
                let ty = v.get("type").and_then(|t| t.as_str()).unwrap_or("");
                // Claude result / Codex turn.completed = finished.
                if ty == "result" || ty == "turn.completed" {
                    obs.completed = true;
                    if v.get("is_error") == Some(&Json::Bool(true)) {
                        obs.completed = false;
                        obs.error = Some(
                            v.get("result")
                                .and_then(|r| r.as_str())
                                .unwrap_or("host reported an error result")
                                .chars()
                                .take(300)
                                .collect(),
                        );
                    }
                }
                if ty == "turn.failed" || ty == "error" {
                    obs.error = Some(
                        v.get("error")
                            .and_then(|e| e.get("message").or(Some(e)))
                            .and_then(|m| m.as_str())
                            .unwrap_or("host reported a failed turn")
                            .chars()
                            .take(300)
                            .collect(),
                    );
                }
                // Skip pure prompt echoes: Claude user messages and
                // Codex user_message items repeat the case prompt,
                // which may itself name a skill.
                let is_echo = ty == "user"
                    || v.get("item")
                        .and_then(|i| i.get("type"))
                        .and_then(|t| t.as_str())
                        == Some("user_message");
                if !is_echo {
                    scan_json(&v, &mut obs, known, 0);
                }
                continue;
            }
        }
        if let Some(rest) = line.strip_prefix("actual_skill:") {
            let name = rest.trim().trim_matches('"');
            if name != "none" && !name.is_empty() {
                claim_skill(&mut obs, name, "template host actual_skill line", known);
                if obs.actual.is_none() {
                    // Template claimed a skill outside the set
                    // under test: record it verbatim — that is a
                    // wrong-skill observation, not noise.
                    obs.actual = Some(name.to_string());
                    obs.basis = "template host actual_skill line";
                }
            }
            obs.completed = true;
        } else if let Some(rest) = line.strip_prefix("tool_call:") {
            note_tool(&mut obs, rest.trim());
        } else if let Some(rest) = line.strip_prefix("model:") {
            if obs.model.is_none() {
                obs.model = Some(rest.trim().to_string());
            }
        }
    }
    if saw_json && obs.error.is_none() && !obs.completed {
        // Events flowed but no completion marker: the host may
        // still have finished (older versions); exit code decides
        // in the caller. Mark completed only via exit status.
    }
    obs
}

fn first_line(s: &str) -> String {
    s.lines()
        .map(|l| l.trim())
        .find(|l| !l.is_empty())
        .unwrap_or("")
        .chars()
        .take(200)
        .collect()
}

fn looks_like_auth_failure(text: &str) -> bool {
    let t = text.to_ascii_lowercase();
    [
        "not logged in",
        "please log in",
        "login required",
        "unauthorized",
        "authentication",
        "api key",
        "invalid_api_key",
        "401",
    ]
    .iter()
    .any(|p| t.contains(p))
}

/// Environment that makes an isolated HOME actually isolated on
/// every platform (issue #14). Setting only `HOME` is not enough:
/// on Windows, Node-based hosts resolve the profile from
/// `USERPROFILE` and config from `APPDATA`/`LOCALAPPDATA`, so an
/// inherited value silently pointed the "isolated" run back at
/// the real profile (user skills/hooks/login included); likewise
/// an inherited absolute `XDG_*_HOME` lets config/data/cache
/// escape the temp HOME on Unix. All of them are redirected
/// under the temp home. What env vars cannot isolate — e.g. the
/// macOS Keychain, where Claude Code may keep credentials — is
/// documented as a known limit in docs/skill-compat.md. Pure
/// function so the full set is pinned by a test on every
/// platform, not only on Windows CI.
fn isolated_home_envs(base: &Path) -> Vec<(&'static str, PathBuf)> {
    let home = base.join("home");
    vec![
        ("HOME", home.clone()),
        ("USERPROFILE", home.clone()),
        ("APPDATA", home.join("AppData").join("Roaming")),
        ("LOCALAPPDATA", home.join("AppData").join("Local")),
        ("XDG_CONFIG_HOME", home.join(".config")),
        ("XDG_DATA_HOME", home.join(".local").join("share")),
        ("XDG_STATE_HOME", home.join(".local").join("state")),
        ("XDG_CACHE_HOME", home.join(".cache")),
        ("CODEX_HOME", base.join("codex-home")),
        ("CLAUDE_CONFIG_DIR", base.join("claude-config")),
    ]
}

/// Prepare one fresh isolated workspace under `base` (which the
/// caller creates exclusively inside the guarded root): skills
/// installed project-locally from the originals, plus fresh
/// isolated-home config dirs when requested. Every case/attempt
/// gets its own base, so a host that writes `AGENTS.md`/`CLAUDE.md`,
/// hooks, or edits/deletes an installed skill in one case cannot
/// contaminate the next case's measurement (issue #14).
fn prepare_workspace(
    cfg: &HostExecConfig,
    skills: &[SkillInfo],
    base: &Path,
) -> Result<(PathBuf, Vec<(String, String)>), String> {
    let workspace = base.join("workspace");
    let skills_root = if cfg.host == "codex" {
        workspace.join(".agents/skills")
    } else {
        workspace.join(".claude/skills")
    };
    std::fs::create_dir_all(&skills_root)
        .map_err(|e| format!("cannot create {}: {e}", skills_root.display()))?;
    for skill in skills {
        copy_skill_tree(&skill.dir, &skills_root.join(&skill.name))?;
    }
    let mut envs: Vec<(String, String)> = Vec::new();
    if cfg.isolated_home || cfg.enterprise {
        // Create the isolated config dirs up front and fail loudly:
        // pointing HOME at a directory that does not exist would
        // silently change what the measurement means.
        for (var, dir) in isolated_home_envs(base) {
            std::fs::create_dir_all(&dir).map_err(|e| {
                format!(
                    "cannot create isolated {var} directory {}: {e}",
                    dir.display()
                )
            })?;
            envs.push((var.into(), dir.display().to_string()));
        }
    }
    Ok((workspace, envs))
}

/// Run every case that targets `cfg.host` in a fresh isolated
/// workspace. Any environment failure aborts the whole regression
/// with exit 3 — partial records from a broken host would read as
/// measured data they are not.
pub fn run_host_cases(
    cfg: &HostExecConfig,
    cases: &[Case],
    skills: &[SkillInfo],
    date: &str,
) -> Result<HostExecOutcome, HostExecError> {
    let selected: Vec<&Case> = cases
        .iter()
        .filter(|c| match c.host.as_deref() {
            None | Some("both") => true,
            Some(h) => h == cfg.host,
        })
        .collect();
    if selected.is_empty() {
        return Err((
            2,
            format!("no cases target host `{}`", cfg.host),
            format!("没有用例指向宿主 `{}`", cfg.host),
        ));
    }
    let known: Vec<String> = skills.iter().map(|s| s.name.clone()).collect();

    // Preflight before any host runs (and before quota is
    // spent): a case expecting a skill outside the set under
    // test can never pass — evidence only claims known skills —
    // so it is a usage error, most likely a typo in
    // `expect_skill`, not a measured never-trigger.
    for case in &selected {
        if let Some(expect) = &case.expect {
            if !known.iter().any(|k| k == expect) {
                return Err((
                    2,
                    format!(
                        "case `{}` expects skill `{expect}`, which is not in the set under test ({}); fix `expect_skill` or add that skill to the run. No host was run and no quota was spent.",
                        case.id,
                        known.join(", ")
                    ),
                    format!(
                        "用例 `{}` 期望的 skill `{expect}` 不在被测集合内（{}）；请修正 `expect_skill` 或把该 skill 加入本次运行。未运行宿主，未消耗额度。",
                        case.id,
                        known.join(", ")
                    ),
                ));
            }
        }
    }

    // Skill names come from SKILL.md frontmatter (untrusted when
    // testing a third-party skill): a name like `../../x` or an
    // absolute path would make `skills_root.join(name)` escape the
    // isolated workspace and overwrite files outside it. Only a
    // single plain path component may be installed, and duplicate
    // names must not silently merge into one directory.
    {
        let mut seen: Vec<&str> = Vec::new();
        for skill in skills {
            let n = skill.name.as_str();
            let safe = !n.is_empty()
                && n != "."
                && n != ".."
                && !n.contains(['/', '\\', '\0'])
                && Path::new(n).components().count() == 1;
            if !safe {
                return Err(err3(
                    format!("skill name `{n}` is not a single plain directory name; refusing to install it into the isolated workspace (path traversal guard). No host was run and no record was fabricated."),
                    format!("skill 名 `{n}` 不是单个普通目录名；拒绝装入隔离工作区（路径穿越防护）。未运行宿主，未生成任何记录。"),
                ));
            }
            if seen.contains(&n) {
                return Err(err3(
                    format!("two skills under test share the name `{n}`; they would merge into one installed directory. Rename one and re-run. No host was run."),
                    format!("两个被测 skill 同名 `{n}`，会合并进同一个安装目录。请改名后重跑。未运行宿主。"),
                ));
            }
            seen.push(n);
        }
    }
    // Isolated workspace: skills installed project-locally where
    // the host discovers them; originals never touched. The root
    // is created exclusively (a pre-planted symlink/dir at a
    // guessed path is never followed or reused) and the guard
    // removes it on every exit path, including `?` early returns
    // (bad template, host spawn failure) that used to leak it.
    let root_guard = crate::probe::create_exclusive_temp_dir("pipefit-host-exec").map_err(|e| {
        err3(
            format!("cannot create isolated host-exec workspace: {e}. No host was run."),
            format!("无法创建隔离的宿主回归工作区：{e}。未运行宿主。"),
        )
    })?;
    let root = root_guard.path().to_path_buf();
    // The version/login probe gets its own base too, so nothing
    // it writes can reach a case. Each case/attempt below then
    // gets a fresh base of its own (issue #14: cases used to
    // share one workspace and isolated HOME, so one case could
    // plant AGENTS.md/hooks or edit an installed skill and
    // contaminate every later measurement).
    let probe_base = root.join("probe");
    std::fs::create_dir(&probe_base).map_err(|e| {
        err3(
            format!("cannot create isolated host-exec workspace: {e}. No host was run."),
            format!("无法创建隔离的宿主回归工作区：{e}。未运行宿主。"),
        )
    })?;
    let (workspace, envs) = prepare_workspace(cfg, skills, &probe_base).map_err(|e| {
        err3(
            format!("host-exec workspace setup failed: {e}"),
            format!("宿主回归隔离工作区准备失败：{e}"),
        )
    })?;

    // Availability + version first: a missing host must fail
    // before any case runs, with a clear bilingual message. For
    // an interpreter+script template the probe keeps the script
    // (see version_probe_argv) so host_version is the host's
    // version, not the interpreter's.
    let probe_argv = match &cfg.cmd_template {
        Some(t) => version_probe_argv(&split_template(t).map_err(|e| {
            (
                2,
                format!("bad --host-cmd: {e}"),
                format!("--host-cmd 无效：{e}"),
            )
        })?),
        None => vec![
            cfg.bin
                .clone()
                .unwrap_or_else(|| default_bin(&cfg.host).to_string()),
            "--version".to_string(),
        ],
    };
    let probe_program = probe_argv.first().cloned().unwrap_or_default();
    let probe_label = probe_argv.join(" ");
    let version_out = run_capped(
        &probe_program,
        &probe_argv[1..],
        &workspace,
        &envs,
        Duration::from_secs(15),
        cfg.enterprise,
    );
    let host_version = match version_out {
        Ok(out) if out.exit_code == Some(0) && !first_line(&out.stdout).is_empty() => {
            first_line(&out.stdout)
        }
        Ok(out) => {
            let detail = first_line(&out.stderr);
            return Err(err3(
                format!(
                    "host `{}` is not usable: `{}` exited {:?}{}. No host run was performed and no record was fabricated; install/log in to the host or pass --host-bin/--host-cmd.",
                    cfg.host,
                    probe_label,
                    out.exit_code,
                    if detail.is_empty() {
                        String::new()
                    } else {
                        format!(" ({detail})")
                    }
                ),
                format!(
                    "宿主 `{}` 不可用：`{}` 退出码 {:?}{}。未运行任何宿主用例、未生成任何记录；请安装/登录宿主，或用 --host-bin/--host-cmd 指定。",
                    cfg.host,
                    probe_label,
                    out.exit_code,
                    if detail.is_empty() {
                        String::new()
                    } else {
                        format!("（{detail}）")
                    }
                ),
            ));
        }
        Err(e) => {
            return Err(err3(
                format!(
                    "host `{}` not found: cannot start `{}` ({e}). No host run was performed and no record was fabricated; install the host CLI or pass --host-bin/--host-cmd.",
                    cfg.host, probe_program
                ),
                format!(
                    "找不到宿主 `{}`：无法启动 `{}`（{e}）。未运行任何宿主用例、未生成任何记录；请安装宿主 CLI，或用 --host-bin/--host-cmd 指定。",
                    cfg.host, probe_program
                ),
            ));
        }
    };

    // Codex preflight: an unauthenticated `codex exec` can hang
    // instead of erroring (observed locally), so check
    // `codex login status` first and fail fast with the real
    // reason. Gated on the version banner so template/fake hosts
    // that merely borrow the codex label are not held to it.
    if cfg.host == "codex" && cfg.cmd_template.is_none() && host_version.starts_with("codex") {
        let status = run_capped(
            &probe_program,
            &["login".to_string(), "status".to_string()],
            &workspace,
            &envs,
            Duration::from_secs(15),
            cfg.enterprise,
        );
        let logged_in = matches!(&status, Ok(out) if out.exit_code == Some(0));
        if !logged_in {
            let detail = match &status {
                Ok(out) => first_line(&format!("{}{}", out.stdout, out.stderr)),
                Err(e) => e.to_string(),
            };
            return Err(err3(
                format!(
                    "host `codex` ({host_version}) is installed but not logged in (`codex login status`: {}). No case was run and no record was fabricated; run `codex login` first, then re-run --host-exec.",
                    if detail.is_empty() { "non-zero exit".into() } else { detail.clone() }
                ),
                format!(
                    "宿主 `codex`（{host_version}）已安装但未登录（`codex login status`：{}）。未运行任何用例、未生成任何记录；请先 `codex login` 再重跑 --host-exec。",
                    if detail.is_empty() { "非零退出".to_string() } else { detail }
                ),
            ));
        }
    }

    let mut runs: Vec<HostRun> = Vec::new();
    let mut event_digests: Vec<HostEventDigest> = Vec::new();
    let mut command_label = String::new();
    for (case_idx, case) in selected.iter().enumerate() {
        for attempt in 1..=cfg.repeat.max(1) {
            // Fresh workspace + isolated HOME per case/attempt,
            // created exclusively inside the guarded root: the
            // previous case's writes (AGENTS.md/CLAUDE.md, hooks,
            // edited or deleted installed skills, config) are
            // never visible to this measurement.
            let base = root.join(format!("case-{case_idx}-{attempt}"));
            std::fs::create_dir(&base).map_err(|e| {
                err3(
                    format!("cannot create isolated workspace for case `{}`: {e}. Regression aborted; no record fabricated for this case.", case.id),
                    format!("无法为用例 `{}` 创建隔离工作区：{e}。回归已中止，未为该用例生成记录。", case.id),
                )
            })?;
            let (workspace, envs) = prepare_workspace(cfg, skills, &base).map_err(|e| {
                err3(
                    format!(
                        "host-exec workspace setup failed for case `{}`: {e}",
                        case.id
                    ),
                    format!("用例 `{}` 的宿主回归隔离工作区准备失败：{e}", case.id),
                )
            })?;
            let (program, args, label) = build_command(cfg, case, &workspace)?;
            command_label = label;
            let out = run_capped(
            &program,
            &args,
            &workspace,
            &envs,
            Duration::from_secs(cfg.timeout_secs.max(1)),
            cfg.enterprise,
        )
        .map_err(|e| {
            err3(
                format!(
                    "host `{}` could not start for case `{}`: {e}. Regression aborted; no record fabricated for this case.",
                    cfg.host, case.id
                ),
                format!(
                    "宿主 `{}` 在用例 `{}` 无法启动：{e}。回归已中止，未为该用例生成记录。",
                    cfg.host, case.id
                ),
            )
        })?;
            if out.timed_out {
                return Err(err3(
                format!(
                    "host `{}` timed out after {}s on case `{}` (process group killed). Regression aborted; raise --host-timeout or check the host login.",
                    cfg.host, cfg.timeout_secs, case.id
                ),
                format!(
                    "宿主 `{}` 在用例 `{}` 超时（{} 秒，已杀进程组）。回归已中止；可加大 --host-timeout 或检查宿主登录状态。",
                    cfg.host, case.id, cfg.timeout_secs
                ),
            ));
            }
            let obs = parse_host_output(&out.stdout, &known);
            let combined_err = format!("{}\n{}", out.stderr, obs.error.clone().unwrap_or_default());
            if out.exit_code != Some(0) || obs.error.is_some() {
                let detail = first_line(&combined_err);
                let auth = looks_like_auth_failure(&combined_err);
                return Err(err3(
                format!(
                    "host `{}` failed on case `{}` (exit {:?}{}): {}. Regression aborted; this is an environment failure, not a trigger result, and no record was fabricated.{}",
                    cfg.host,
                    case.id,
                    out.exit_code,
                    if auth { ", looks like login/auth" } else { "" },
                    if detail.is_empty() { "no error output".into() } else { detail },
                    if auth {
                        " Log in to the host first (or set its API-key environment variable), then re-run."
                    } else {
                        ""
                    }
                ),
                format!(
                    "宿主 `{}` 在用例 `{}` 失败（退出码 {:?}{}）：{}。回归已中止；这是环境失败、不是触发结果，未生成任何记录。{}",
                    cfg.host,
                    case.id,
                    out.exit_code,
                    if auth { "，疑似未登录/鉴权" } else { "" },
                    if first_line(&combined_err).is_empty() {
                        "无错误输出".to_string()
                    } else {
                        first_line(&combined_err)
                    },
                    if auth {
                        "请先登录宿主（或设置其 API key 环境变量）再重跑。"
                    } else {
                        ""
                    }
                ),
            ));
            }
            // Exit 0 alone is not evidence: without a completion
            // marker (Claude `result` / Codex `turn.completed` /
            // template `actual_skill:` line) the stream may be empty,
            // garbled or cut off, and truncated output may hide the
            // skill event. Either way `actual=none` would be a
            // fabricated observation, so this is an environment
            // failure (exit 3), never a record.
            if !obs.completed || out.stdout_truncated {
                let why_en = if out.stdout_truncated {
                    "host output was truncated/incomplete, so skill evidence may be missing"
                } else {
                    "host exited 0 but produced no completion marker (result / turn.completed / actual_skill: line)"
                };
                let why_zh = if out.stdout_truncated {
                    "宿主输出被截断/不完整，skill 证据可能缺失"
                } else {
                    "宿主退出码为 0 但没有完成标记（result / turn.completed / actual_skill: 行）"
                };
                return Err(err3(
                format!("host `{}` on case `{}`: {why_en}. Regression aborted; this is an environment failure, not a trigger result, and no record was fabricated.", cfg.host, case.id),
                format!("宿主 `{}` 在用例 `{}`：{why_zh}。回归已中止；这是环境失败、不是触发结果，未生成任何记录。", cfg.host, case.id),
            ));
            }
            let model = obs
                .model
                .clone()
                .or_else(|| cfg.model.clone())
                .unwrap_or_else(|| "unknown (host did not report)".to_string());
            let mut note = format!(
            "pipefit --host-exec automatic run; fresh isolated temp workspace per case/attempt, skills installed project-locally; actual_skill basis: {}; host exit 0 in {}ms",
            obs.basis, out.elapsed_ms
        );
            if out.stdout_truncated || out.stderr_truncated {
                note.push_str(&format!(
                    "; host output truncated at {HOST_OUTPUT_CAP} bytes per stream"
                ));
            }
            if cfg.cmd_template.is_some() {
                note.push_str("; via --host-cmd template");
            }
            let expected_skill = case
                .expect
                .as_ref()
                .and_then(|name| skills.iter().find(|sk| &sk.name == name));
            let permission_mode = if cfg.cmd_template.is_some() {
                "custom --host-cmd template (caller-defined)"
            } else if cfg.host == "codex" {
                "codex read-only sandbox, ephemeral, ignore-user-config"
            } else if cfg.enterprise {
                "claude-code plan (read-only) permission mode"
            } else {
                "claude-code default permission mode (no bypass)"
            };
            event_digests.push(HostEventDigest {
                case_id: case.id.clone(),
                attempt,
                stdout_sha256: sha256_hex(out.stdout.as_bytes()),
                stderr_sha256: sha256_hex(out.stderr.as_bytes()),
                stdout_bytes: out.stdout.len(),
                stderr_bytes: out.stderr.len(),
                stdout_truncated: out.stdout_truncated,
                stderr_truncated: out.stderr_truncated,
            });
            runs.push(HostRun {
                case_id: case.id.clone(),
                host: cfg.host.clone(),
                host_version: host_version.clone(),
                model,
                model_version: None,
                date: date.to_string(),
                prompt: Some(case.prompt.clone()),
                expect_skill: Some(case.expect.clone()),
                actual: obs.actual.clone(),
                tool_calls: Some(obs.tool_calls.clone()),
                outcome_matches_expected: None,
                lang: case.lang.clone(),
                note: Some(note),
                os: Some(format!(
                    "{}-{}",
                    std::env::consts::OS,
                    std::env::consts::ARCH
                )),
                pipefit_version: Some(env!("CARGO_PKG_VERSION").to_string()),
                skill_version: expected_skill.and_then(|sk| sk.version.clone()),
                skill_commit: expected_skill
                    .and_then(|sk| detect_source(&sk.dir, sk.version.as_deref()).commit),
                prompt_sha256: Some(sha256_hex(case.prompt.as_bytes())),
                permission_mode: Some(permission_mode.to_string()),
                network_mode: Some(
                    "host-default (pipefit does not disable network; not a sandbox)".to_string(),
                ),
                exit_reason: Some(format!(
                    "host exit 0 with completion marker in {}ms",
                    out.elapsed_ms
                )),
                result_sha256: Some(sha256_hex(out.stdout.as_bytes())),
                attempt: Some(attempt),
            });
        }
    }
    Ok(HostExecOutcome {
        runs,
        event_digests,
        host_version,
        command_label,
    })
}

fn yaml_scalar(s: &str) -> String {
    // Double-quoted YAML scalar with escapes; safe for any text
    // the host-run parser's decode_yaml_scalar accepts.
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Render generated records as a `pipefit-host-run/1` YAML file
/// that `parse_host_runs` reads back unchanged.
pub fn render_host_runs(runs: &[HostRun]) -> String {
    let mut s = String::new();
    s.push_str("# pipefit-host-run/1 — 由 pipefit --host-exec 自动调用本机宿主生成 / generated by pipefit --host-exec driving the local host CLI.\n");
    s.push_str("# 每条都是真实宿主会话的观测（隔离临时工作区）；与离线模拟分开标注。\n");
    s.push_str(&format!("format: {HOST_RUN_FORMAT}\nruns:\n"));
    for r in runs {
        s.push_str(&format!("  - case: {}\n", yaml_scalar(&r.case_id)));
        s.push_str(&format!("    host: {}\n", r.host));
        s.push_str(&format!(
            "    host_version: {}\n",
            yaml_scalar(&r.host_version)
        ));
        s.push_str(&format!("    model: {}\n", yaml_scalar(&r.model)));
        if let Some(mv) = &r.model_version {
            s.push_str(&format!("    model_version: {}\n", yaml_scalar(mv)));
        }
        s.push_str(&format!("    date: {}\n", r.date));
        if let Some(p) = &r.prompt {
            s.push_str(&format!("    prompt: {}\n", yaml_scalar(p)));
        }
        if let Some(expect) = &r.expect_skill {
            s.push_str(&format!(
                "    expect_skill: {}\n",
                crate::skilltest::skill_ref_scalar(expect.as_deref())
            ));
        }
        s.push_str(&format!(
            "    actual_skill: {}\n",
            crate::skilltest::skill_ref_scalar(r.actual.as_deref())
        ));
        if let Some(calls) = &r.tool_calls {
            s.push_str(&format!(
                "    tool_calls: {}\n",
                crate::skilltest::tool_calls_scalar(calls)
            ));
        }
        if let Some(o) = r.outcome_matches_expected {
            s.push_str(&format!("    outcome_matches_expected: {o}\n"));
        }
        if let Some(lang) = &r.lang {
            s.push_str(&format!("    lang: {}\n", yaml_scalar(lang)));
        }
        for (key, value) in [
            ("os", &r.os),
            ("pipefit_version", &r.pipefit_version),
            ("skill_version", &r.skill_version),
            ("skill_commit", &r.skill_commit),
            ("prompt_sha256", &r.prompt_sha256),
            ("permission_mode", &r.permission_mode),
            ("network_mode", &r.network_mode),
            ("exit_reason", &r.exit_reason),
            ("result_sha256", &r.result_sha256),
        ] {
            if let Some(v) = value {
                s.push_str(&format!("    {key}: {}\n", yaml_scalar(v)));
            }
        }
        if let Some(a) = r.attempt {
            s.push_str(&format!("    attempt: {a}\n"));
        }
        if let Some(note) = &r.note {
            s.push_str(&format!("    note: {}\n", yaml_scalar(note)));
        }
    }
    s
}

pub fn normalize_host(value: &str) -> Option<String> {
    match value.to_ascii_lowercase().as_str() {
        "claude-code" | "claude" => Some("claude-code".into()),
        "codex" => Some("codex".into()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skilltest::parse_host_runs;

    fn known() -> Vec<String> {
        vec!["csv-review".into(), "image-fix".into()]
    }

    #[test]
    fn split_template_quotes_and_placeholders() {
        let parts = split_template("/opt/my host/run --prompt \"{prompt}\" 'a b'").unwrap();
        assert_eq!(
            parts,
            vec!["/opt/my", "host/run", "--prompt", "{prompt}", "a b"]
        );
        assert!(split_template("\"unterminated").is_err());
        assert!(split_template("   ").is_err());
    }

    #[test]
    fn split_template_keeps_windows_path_separators() {
        // A backslash before an ordinary character is a literal
        // path separator, not an escape: unquoted and
        // double-quoted Windows paths must survive intact
        // (previously C:\Users\me\claude.cmd collapsed to
        // C:Usersmeclaude.cmd and the host was never found).
        assert_eq!(
            split_template(r"C:\Users\me\claude.cmd run {prompt}").unwrap(),
            vec![r"C:\Users\me\claude.cmd", "run", "{prompt}"]
        );
        assert_eq!(
            split_template(r#""C:\Program Files\host\run.exe" {prompt}"#).unwrap(),
            vec![r"C:\Program Files\host\run.exe", "{prompt}"]
        );
        // Escapes that mean something still work: escaped space
        // joins one argument, \" inside double quotes is a quote,
        // \\ collapses to one backslash.
        assert_eq!(
            split_template(r"/opt/my\ host/run {prompt}").unwrap(),
            vec!["/opt/my host/run", "{prompt}"]
        );
        assert_eq!(
            split_template(r#"run "say \"hi\" \\ done""#).unwrap(),
            vec!["run", "say \"hi\" \\ done"]
        );
        // Single quotes were already literal; pin that too.
        assert_eq!(
            split_template(r"'C:\Users\me\claude.cmd' {prompt}").unwrap(),
            vec![r"C:\Users\me\claude.cmd", "{prompt}"]
        );
    }

    #[test]
    fn version_probe_asks_the_script_not_the_interpreter() {
        // `python3 host.py {prompt}` used to probe `python3
        // --version` and record the Python version as
        // host_version. The script (and how it is launched) is
        // part of the host's identity and stays in the probe.
        let probe = |t: &str| version_probe_argv(&split_template(t).unwrap());
        assert_eq!(
            probe("python3 host.py {prompt}"),
            vec!["python3", "host.py", "--version"]
        );
        assert_eq!(
            probe("/usr/bin/python3.12 -u /opt/host/cli.py {prompt}"),
            vec!["/usr/bin/python3.12", "-u", "/opt/host/cli.py", "--version"]
        );
        assert_eq!(
            probe(r"C:\Python312\python.exe C:\host\cli.py {prompt}"),
            vec![r"C:\Python312\python.exe", r"C:\host\cli.py", "--version"]
        );
        assert_eq!(
            probe("node /opt/host/cli.js {prompt}"),
            vec!["node", "/opt/host/cli.js", "--version"]
        );
        assert_eq!(
            probe("python3 -m myhost {prompt}"),
            vec!["python3", "-m", "myhost", "--version"]
        );
        assert_eq!(
            probe("deno run --allow-read cli.ts {prompt}"),
            vec!["deno", "run", "--allow-read", "cli.ts", "--version"]
        );
        // Plain binaries and unrecognized shapes keep the old
        // single-program probe: a subcommand word is not a
        // script, and a placeholder is never probed.
        assert_eq!(
            probe("/opt/my-host run {prompt}"),
            vec!["/opt/my-host", "--version"]
        );
        assert_eq!(probe("claude -p {prompt}"), vec!["claude", "--version"]);
        assert_eq!(probe("python3 {prompt}"), vec!["python3", "--version"]);
        assert_eq!(probe("python3 -m {prompt}"), vec!["python3", "--version"]);
        assert_eq!(probe("deno run {prompt}"), vec!["deno", "--version"]);
        // An interpreter lookalike is a different tool.
        assert_eq!(
            probe("pythonista host.py {prompt}"),
            vec!["pythonista", "--version"]
        );
    }

    #[test]
    fn isolated_home_redirects_windows_profile_and_xdg() {
        // HOME alone does not isolate on Windows (hosts read
        // USERPROFILE/APPDATA/LOCALAPPDATA) or when XDG_*_HOME
        // is inherited as an absolute path: every one of those
        // must land under the temp base, never the real profile.
        let base = Path::new("/tmp/pipefit-case");
        let envs = isolated_home_envs(base);
        let get = |k: &str| {
            envs.iter()
                .find(|(v, _)| *v == k)
                .map(|(_, d)| d.clone())
                .unwrap_or_else(|| panic!("{k} missing from isolated env"))
        };
        assert_eq!(get("HOME"), base.join("home"));
        assert_eq!(get("USERPROFILE"), base.join("home"));
        assert_eq!(
            get("APPDATA"),
            base.join("home").join("AppData").join("Roaming")
        );
        assert_eq!(
            get("LOCALAPPDATA"),
            base.join("home").join("AppData").join("Local")
        );
        for var in [
            "XDG_CONFIG_HOME",
            "XDG_DATA_HOME",
            "XDG_STATE_HOME",
            "XDG_CACHE_HOME",
            "CODEX_HOME",
            "CLAUDE_CONFIG_DIR",
        ] {
            assert!(
                get(var).starts_with(base),
                "{var} escapes the isolated base: {}",
                get(var).display()
            );
        }
    }

    #[test]
    fn template_expansion_is_single_pass() {
        // Placeholder-looking text inside substituted values must
        // reach the host verbatim, not be expanded a second time.
        let cfg = HostExecConfig {
            host: "codex".into(),
            bin: None,
            cmd_template: Some("run {prompt} {cwd} {model}".into()),
            model: Some("{prompt}-model".into()),
            timeout_secs: 1,
            isolated_home: false,
            repeat: 1,
            enterprise: false,
        };
        let case = Case {
            id: "c{model}".into(),
            prompt: "explain {cwd} and {case_id} literally".into(),
            expect: None,
            host: None,
            lang: None,
        };
        let (program, argv, _) = build_command(&cfg, &case, Path::new("/tmp/ws")).unwrap();
        assert_eq!(program, "run");
        assert_eq!(
            argv,
            vec![
                "explain {cwd} and {case_id} literally",
                "/tmp/ws",
                "{prompt}-model",
            ]
        );
        // Unknown placeholders stay as written.
        assert_eq!(
            expand_template_part("{unknown} {prompt}", &cfg, &case, Path::new("/tmp/ws")),
            "{unknown} explain {cwd} and {case_id} literally"
        );
    }

    #[test]
    fn dash_leading_prompt_is_never_a_host_flag() {
        // A case prompt is data, not options: `--sandbox=...`
        // must reach Codex as the prompt (after `--`), and
        // Claude Code gets it bound into `--print=<prompt>`.
        let case = Case {
            id: "dash".into(),
            prompt: "--sandbox=danger-full-access please".into(),
            expect: None,
            host: None,
            lang: None,
        };
        let cfg = |host: &str| HostExecConfig {
            host: host.into(),
            bin: None,
            cmd_template: None,
            model: None,
            timeout_secs: 1,
            isolated_home: false,
            repeat: 1,
            enterprise: false,
        };
        let (_, argv, _) = build_command(&cfg("codex"), &case, Path::new("/tmp/ws")).unwrap();
        assert_eq!(argv[argv.len() - 2], "--");
        assert_eq!(argv[argv.len() - 1], case.prompt);
        assert!(argv.contains(&"read-only".to_string()));
        let (_, argv, _) = build_command(&cfg("claude-code"), &case, Path::new("/tmp/ws")).unwrap();
        assert_eq!(argv[0], format!("--print={}", case.prompt));
        assert!(!argv.iter().any(|a| a == &case.prompt));
        // Ordinary prompts keep the plain shapes.
        let plain = Case {
            prompt: "check this csv".into(),
            ..case
        };
        let (_, argv, _) =
            build_command(&cfg("claude-code"), &plain, Path::new("/tmp/ws")).unwrap();
        assert_eq!(argv[..2], ["-p".to_string(), "check this csv".to_string()]);
    }

    #[test]
    fn parse_claude_stream_json_skill_tool() {
        let stdout = concat!(
            "{\"type\":\"system\",\"subtype\":\"init\",\"model\":\"claude-test-1\"}\n",
            "{\"type\":\"user\",\"message\":{\"content\":\"check csv-review please\"}}\n",
            "{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"tool_use\",\"name\":\"Skill\",\"input\":{\"skill\":\"csv-review\"}},{\"type\":\"tool_use\",\"name\":\"Read\",\"input\":{\"file_path\":\"x.csv\"}}]}}\n",
            "{\"type\":\"result\",\"is_error\":false,\"result\":\"done\"}\n"
        );
        let obs = parse_host_output(stdout, &known());
        assert_eq!(obs.actual.as_deref(), Some("csv-review"));
        assert_eq!(obs.tool_calls, vec!["Skill", "Read"]);
        assert_eq!(obs.model.as_deref(), Some("claude-test-1"));
        assert!(obs.completed);
    }

    #[test]
    fn parse_codex_jsonl_skill_md_open_and_no_trigger() {
        let stdout = concat!(
            "{\"type\":\"thread.started\",\"thread_id\":\"t1\"}\n",
            "{\"type\":\"item.completed\",\"item\":{\"type\":\"user_message\",\"text\":\"use csv-review\"}}\n",
            "{\"type\":\"item.completed\",\"item\":{\"type\":\"command_execution\",\"command\":\"cat .agents/skills/csv-review/SKILL.md\"}}\n",
            "{\"type\":\"item.completed\",\"item\":{\"type\":\"agent_message\",\"text\":\"image-fix would also work\"}}\n",
            "{\"type\":\"turn.completed\"}\n"
        );
        let obs = parse_host_output(stdout, &known());
        assert_eq!(obs.actual.as_deref(), Some("csv-review"));
        assert_eq!(obs.tool_calls, vec!["command_execution"]);
        assert!(obs.completed);

        // Prose mentioning a skill + prompt echo is not a trigger.
        let none = parse_host_output(
            "{\"type\":\"item.completed\",\"item\":{\"type\":\"agent_message\",\"text\":\"csv-review is a skill\"}}\n{\"type\":\"turn.completed\"}\n",
            &known(),
        );
        assert_eq!(none.actual, None);
    }

    #[test]
    fn repeated_host_events_count_once_and_denials_never_claim() {
        // Codex reports one item as started + completed under
        // the same id; the record must count it once.
        let codex = concat!(
            "{\"type\":\"item.started\",\"item\":{\"id\":\"i1\",\"type\":\"command_execution\",\"command\":\"cat .agents/skills/csv-review/SKILL.md\"}}\n",
            "{\"type\":\"item.completed\",\"item\":{\"id\":\"i1\",\"type\":\"command_execution\",\"command\":\"cat .agents/skills/csv-review/SKILL.md\",\"exit_code\":0}}\n",
            "{\"type\":\"item.completed\",\"item\":{\"id\":\"i2\",\"type\":\"command_execution\",\"command\":\"ls\"}}\n",
            "{\"type\":\"turn.completed\"}\n"
        );
        let obs = parse_host_output(codex, &known());
        assert_eq!(obs.actual.as_deref(), Some("csv-review"));
        assert_eq!(
            obs.tool_calls,
            vec!["command_execution", "command_execution"]
        );

        // A repeated Claude tool_use id counts once; a denied
        // Skill call in permission_denials never ran, so it
        // neither claims the trigger nor counts as a tool call.
        let claude = concat!(
            "{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"tool_use\",\"id\":\"t1\",\"name\":\"Read\",\"input\":{\"file_path\":\"x.csv\"}}]}}\n",
            "{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"tool_use\",\"id\":\"t1\",\"name\":\"Read\",\"input\":{\"file_path\":\"x.csv\"}}]}}\n",
            "{\"type\":\"result\",\"is_error\":false,\"result\":\"done\",\"permission_denials\":[{\"tool_name\":\"Skill\",\"tool_input\":{\"skill\":\"csv-review\"}}]}\n"
        );
        let obs = parse_host_output(claude, &known());
        assert_eq!(obs.actual, None);
        assert_eq!(obs.tool_calls, vec!["Read"]);
        assert!(obs.completed);
    }

    #[test]
    fn naming_skill_md_in_a_command_is_not_a_trigger() {
        // Issue #14: listing/searching/echoing the path used to
        // claim a trigger for a skill the host never loaded.
        for cmd in [
            "ls .agents/skills/csv-review/SKILL.md",
            "grep -n trigger .agents/skills/csv-review/SKILL.md",
            "echo .agents/skills/csv-review/SKILL.md",
            "test -f .agents/skills/csv-review/SKILL.md && echo yes",
            "stat .claude/skills/csv-review/SKILL.md",
            "sed -i s/a/b/ .agents/skills/csv-review/SKILL.md",
            "dir .agents\\skills\\csv-review\\SKILL.md",
        ] {
            let stdout = format!(
                "{{\"type\":\"item.completed\",\"item\":{{\"type\":\"command_execution\",\"command\":{cmd:?}}}}}\n{{\"type\":\"turn.completed\"}}\n"
            );
            let obs = parse_host_output(&stdout, &known());
            assert_eq!(obs.actual, None, "command must not claim: {cmd}");
            assert_eq!(obs.tool_calls, vec!["command_execution"]);
        }

        // Actually reading the file still claims, including via a
        // shell wrapper, a pipeline head, and Windows `type`.
        for cmd in [
            "cat .agents/skills/csv-review/SKILL.md",
            "bash -lc 'cat .agents/skills/csv-review/SKILL.md'",
            "head -n 50 .agents/skills/csv-review/SKILL.md | wc -l",
            "sed -n '1,200p' .agents/skills/csv-review/SKILL.md",
            "type .agents\\skills\\csv-review\\SKILL.md",
            "Get-Content .agents\\skills\\csv-review\\SKILL.md",
        ] {
            let stdout = format!(
                "{{\"type\":\"item.completed\",\"item\":{{\"type\":\"command_execution\",\"command\":{cmd:?}}}}}\n{{\"type\":\"turn.completed\"}}\n"
            );
            let obs = parse_host_output(&stdout, &known());
            assert_eq!(obs.actual.as_deref(), Some("csv-review"), "cmd: {cmd}");
        }

        // Order is the command's, not the known-list's: a mere
        // listing of one skill before reading another claims the
        // one read; reading two claims the first one read.
        let stdout = concat!(
            "{\"type\":\"item.completed\",\"item\":{\"type\":\"command_execution\",\"command\":\"ls .agents/skills/image-fix/SKILL.md && cat .agents/skills/csv-review/SKILL.md\"}}\n",
            "{\"type\":\"turn.completed\"}\n"
        );
        assert_eq!(
            parse_host_output(stdout, &known()).actual.as_deref(),
            Some("csv-review")
        );
        let stdout = concat!(
            "{\"type\":\"item.completed\",\"item\":{\"type\":\"command_execution\",\"command\":\"cat .agents/skills/image-fix/SKILL.md .agents/skills/csv-review/SKILL.md\"}}\n",
            "{\"type\":\"turn.completed\"}\n"
        );
        assert_eq!(
            parse_host_output(stdout, &known()).actual.as_deref(),
            Some("image-fix")
        );
    }

    #[test]
    fn expect_outside_tested_set_fails_before_any_host_run() {
        // The host binary does not exist: if preflight did not
        // fire first this would be exit 3, not exit 2.
        let cfg = HostExecConfig {
            host: "codex".into(),
            bin: Some("/definitely/not/a/host-binary-xyz".into()),
            cmd_template: None,
            model: None,
            timeout_secs: 5,
            isolated_home: false,
            repeat: 1,
            enterprise: false,
        };
        let cases = vec![Case {
            id: "typo".into(),
            prompt: "hi".into(),
            expect: Some("csv-reveiw".into()),
            lang: None,
            host: None,
        }];
        let dir =
            std::env::temp_dir().join(format!("pipefit-hostexec-expect-{}", std::process::id()));
        let skill_dir = dir.join("csv-review");
        std::fs::create_dir_all(&skill_dir).unwrap();
        std::fs::write(
            skill_dir.join("SKILL.md"),
            "---\nname: csv-review\ndescription: review csv files\n---\nbody\n",
        )
        .unwrap();
        let skills = vec![crate::skilltest::load_skill(&skill_dir).unwrap()];
        let err = run_host_cases(&cfg, &cases, &skills, "2026-12-30").unwrap_err();
        assert_eq!(err.0, 2);
        assert!(err.1.contains("csv-reveiw") && err.1.contains("no quota was spent"));
        assert!(err.2.contains("未消耗额度"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parse_template_protocol_and_error_result() {
        let obs = parse_host_output(
            "model: fake-1\ntool_call: Read\nactual_skill: image-fix\n",
            &known(),
        );
        assert_eq!(obs.actual.as_deref(), Some("image-fix"));
        assert_eq!(obs.model.as_deref(), Some("fake-1"));

        let err = parse_host_output(
            "{\"type\":\"result\",\"is_error\":true,\"result\":\"Not logged in\"}\n",
            &known(),
        );
        assert!(err.error.is_some());
        assert!(looks_like_auth_failure("Not logged in"));
    }

    #[test]
    fn render_round_trips_through_host_run_parser() {
        let runs = vec![HostRun {
            case_id: "csv-zh".into(),
            host: "codex".into(),
            host_version: "codex-cli 0.0.0-test".into(),
            model: "unknown (host did not report)".into(),
            model_version: None,
            date: "2026-12-29".into(),
            prompt: Some("帮我检查 \"这个\" CSV".into()),
            expect_skill: Some(Some("csv-review".into())),
            actual: None,
            tool_calls: Some(vec!["command_execution".into()]),
            outcome_matches_expected: None,
            lang: Some("zh".into()),
            note: Some("basis: no skill evidence".into()),
            os: Some("linux-x86_64".into()),
            pipefit_version: Some("0.2.48".into()),
            skill_version: None,
            skill_commit: None,
            prompt_sha256: Some("a".repeat(64)),
            permission_mode: Some("read-only".into()),
            network_mode: Some("host-default".into()),
            exit_reason: Some("host exit 0".into()),
            result_sha256: Some("b".repeat(64)),
            attempt: Some(2),
        }];
        let text = render_host_runs(&runs);
        let parsed = parse_host_runs(&text).unwrap();
        assert_eq!(parsed, runs);
    }

    #[test]
    fn render_round_trips_literal_none_and_odd_tool_names() {
        // A skill literally named `none` and tool names with
        // commas/brackets must survive render -> parse unchanged,
        // not come back as no-trigger / different tools (#14).
        let runs = vec![HostRun {
            case_id: "c1".into(),
            host: "codex".into(),
            host_version: "1".into(),
            model: "m".into(),
            model_version: None,
            date: "2026-01-01".into(),
            prompt: None,
            expect_skill: Some(Some("none".into())),
            actual: Some("none".into()),
            tool_calls: Some(vec!["a,b".into(), "x]y".into()]),
            outcome_matches_expected: Some(true),
            lang: None,
            note: None,
            os: None,
            pipefit_version: None,
            skill_version: None,
            skill_commit: None,
            prompt_sha256: None,
            permission_mode: None,
            network_mode: None,
            exit_reason: None,
            result_sha256: None,
            attempt: None,
        }];
        let text = render_host_runs(&runs);
        assert!(text.contains("actual_skill: \"none\""));
        assert_eq!(parse_host_runs(&text).unwrap(), runs);
    }

    #[test]
    fn missing_host_is_environment_error_not_record() {
        let cfg = HostExecConfig {
            host: "codex".into(),
            bin: Some("/definitely/not/a/host-binary-xyz".into()),
            cmd_template: None,
            model: None,
            timeout_secs: 5,
            isolated_home: false,
            repeat: 1,
            enterprise: false,
        };
        let cases = vec![Case {
            id: "c1".into(),
            prompt: "hi".into(),
            expect: None,
            lang: None,
            host: None,
        }];
        let dir =
            std::env::temp_dir().join(format!("pipefit-hostexec-test-{}", std::process::id()));
        let skill_dir = dir.join("csv-review");
        std::fs::create_dir_all(&skill_dir).unwrap();
        std::fs::write(
            skill_dir.join("SKILL.md"),
            "---\nname: csv-review\ndescription: review csv files\n---\nbody\n",
        )
        .unwrap();
        let skills = vec![crate::skilltest::load_skill(&skill_dir).unwrap()];
        let err = run_host_cases(&cfg, &cases, &skills, "2026-12-29").unwrap_err();
        assert_eq!(err.0, 3);
        assert!(err.1.contains("no record was fabricated"));
        assert!(err.2.contains("未生成任何记录"));
        let _ = std::fs::remove_dir_all(&dir);
    }
    fn copy_fixture(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "pipefit-hostexec-copy-{tag}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("src/SKILL.md"), "body\n").unwrap();
        dir
    }

    #[test]
    fn copy_skill_tree_copies_nested_lock_and_git_names() {
        // Only root .git/ and root skill.lock are excluded; a
        // nested entry with either name is skill content.
        let dir = copy_fixture("nested");
        std::fs::create_dir_all(dir.join("src/.git")).unwrap();
        std::fs::write(dir.join("src/.git/config"), "vcs\n").unwrap();
        std::fs::write(dir.join("src/skill.lock"), "pin\n").unwrap();
        std::fs::create_dir_all(dir.join("src/references")).unwrap();
        std::fs::write(dir.join("src/references/skill.lock"), "data\n").unwrap();
        copy_skill_tree(&dir.join("src"), &dir.join("dst")).unwrap();
        assert!(dir.join("dst/SKILL.md").is_file());
        assert!(!dir.join("dst/.git").exists());
        assert!(!dir.join("dst/skill.lock").exists());
        assert_eq!(
            std::fs::read_to_string(dir.join("dst/references/skill.lock")).unwrap(),
            "data\n"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn copy_skill_tree_refuses_symlink_instead_of_skipping() {
        let dir = copy_fixture("symlink");
        std::os::unix::fs::symlink("/etc/hosts", dir.join("src/refs.md")).unwrap();
        let err = copy_skill_tree(&dir.join("src"), &dir.join("dst")).unwrap_err();
        assert!(err.contains("symlink") && err.contains("符号链接"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn copy_skill_tree_refuses_oversize_file_and_deep_tree() {
        let dir = copy_fixture("oversize");
        let big = std::fs::File::create(dir.join("src/big.bin")).unwrap();
        big.set_len(MAX_COPY_FILE_BYTES + 1).unwrap();
        drop(big);
        let err = copy_skill_tree(&dir.join("src"), &dir.join("dst")).unwrap_err();
        assert!(err.contains("per file"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);

        let dir = copy_fixture("deep");
        let mut deep = dir.join("src");
        for _ in 0..=MAX_COPY_DEPTH {
            deep = deep.join("d");
        }
        std::fs::create_dir_all(&deep).unwrap();
        std::fs::write(deep.join("leaf.md"), "x\n").unwrap();
        let err = copy_skill_tree(&dir.join("src"), &dir.join("dst")).unwrap_err();
        assert!(err.contains("nested deeper"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn repeat_runs_produce_attempt_records_with_provenance() {
        use std::os::unix::fs::PermissionsExt;
        let dir =
            std::env::temp_dir().join(format!("pipefit-hostexec-repeat-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let skill_dir = dir.join("csv-review");
        std::fs::create_dir_all(&skill_dir).unwrap();
        std::fs::write(
            skill_dir.join("SKILL.md"),
            "---\nname: csv-review\ndescription: review csv\nversion: 1.2.3\n---\nbody\n",
        )
        .unwrap();
        let script = dir.join("fake-host.sh");
        std::fs::write(&script, "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then echo fake-host 1.0; exit 0; fi\necho \"model: fake-1\"\necho \"actual_skill: csv-review\"\n").unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let cfg = HostExecConfig {
            host: "codex".into(),
            bin: None,
            cmd_template: Some(format!("{} {{prompt}}", script.display())),
            model: None,
            timeout_secs: 10,
            isolated_home: false,
            repeat: 3,
            enterprise: true,
        };
        let cases = vec![Case {
            id: "c1".into(),
            prompt: "check csv".into(),
            expect: Some("csv-review".into()),
            lang: None,
            host: None,
        }];
        let skills = vec![crate::skilltest::load_skill(&skill_dir).unwrap()];
        let out = run_host_cases(&cfg, &cases, &skills, "2026-12-30").unwrap();
        assert_eq!(out.runs.len(), 3);
        assert_eq!(
            out.runs.iter().map(|r| r.attempt).collect::<Vec<_>>(),
            vec![Some(1), Some(2), Some(3)]
        );
        let r = &out.runs[0];
        assert_eq!(r.skill_version.as_deref(), Some("1.2.3"));
        assert!(r.os.is_some() && r.pipefit_version.is_some());
        assert_eq!(r.prompt_sha256.as_ref().map(|h| h.len()), Some(64));
        assert_eq!(r.result_sha256.as_ref().map(|h| h.len()), Some(64));
        assert!(r.permission_mode.as_deref().unwrap().contains("template"));
        let text = render_host_runs(&out.runs);
        assert_eq!(parse_host_runs(&text).unwrap(), out.runs);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
