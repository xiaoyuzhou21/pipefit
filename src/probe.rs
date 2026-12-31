//! Safe probing of an arbitrary CLI for agent-friendliness.
//!
//! Safety contract: we only ever run `--help`, `-h`, `--version`, `-V` and
//! one deliberately invalid flag. We never run bare invocations or real
//! subcommands, stdin is closed, output is capped, and every probe has a
//! hard timeout after which the child is killed.

use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

pub const PROBE_TIMEOUT: Duration = Duration::from_secs(3);
pub const OUTPUT_CAP: usize = 256 * 1024;

#[derive(Debug, Clone)]
pub struct ProbeRun {
    pub args: Vec<String>,
    pub exit_code: Option<i32>,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub stdout_truncated: bool,
    pub stderr_truncated: bool,
    pub timed_out: bool,
    pub spawn_error: Option<String>,
    pub elapsed_ms: u128,
}

impl ProbeRun {
    pub fn combined_text(&self) -> String {
        let mut s = String::from_utf8_lossy(&self.stdout).into_owned();
        s.push_str(&String::from_utf8_lossy(&self.stderr));
        s
    }
    pub fn succeeded(&self) -> bool {
        self.exit_code == Some(0) && !self.timed_out
    }
}

/// RAII temp directory: created exclusively (never following a
/// pre-planted symlink or reusing an existing directory) and
/// removed on drop, so early `?` returns cannot leak it. Removal
/// is best-effort but retries after restoring write permission on
/// read-only entries a probed tool / host may have left behind;
/// symlinks inside are never followed while doing so.
pub(crate) struct TempDirGuard {
    path: std::path::PathBuf,
}

impl TempDirGuard {
    pub(crate) fn path(&self) -> &std::path::Path {
        &self.path
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        remove_temp_tree(&self.path);
    }
}

pub(crate) fn create_exclusive_temp_dir(prefix: &str) -> std::io::Result<TempDirGuard> {
    create_exclusive_temp_dir_in(&std::env::temp_dir(), prefix)
}

fn create_exclusive_temp_dir_in(
    base: &std::path::Path,
    prefix: &str,
) -> std::io::Result<TempDirGuard> {
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    for _ in 0..100 {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let seq = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = base.join(format!("{prefix}-{}-{nanos}-{seq}", std::process::id()));
        // create_dir (not create_dir_all) fails if anything —
        // directory, file or symlink — already sits at the path,
        // so a pre-planted entry is never followed or reused.
        match std::fs::create_dir(&path) {
            Ok(()) => {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    if let Err(e) =
                        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700))
                    {
                        let _ = std::fs::remove_dir(&path);
                        return Err(e);
                    }
                }
                return Ok(TempDirGuard { path });
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::AlreadyExists,
        "could not create a fresh exclusive temp directory",
    ))
}

fn remove_temp_tree(path: &std::path::Path) {
    if std::fs::remove_dir_all(path).is_ok() {
        return;
    }
    // Something inside is read-only (or otherwise blocks removal):
    // restore owner write access without following symlinks, then
    // retry once. Iterative with an entry cap so a hostile tree
    // cannot blow the stack or loop forever.
    let mut stack = vec![path.to_path_buf()];
    let mut seen = 0usize;
    while let Some(dir) = stack.pop() {
        seen += 1;
        if seen > 100_000 {
            break;
        }
        make_writable(&dir, true);
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                match entry.file_type() {
                    Ok(t) if t.is_dir() => stack.push(p),
                    Ok(t) if t.is_file() => make_writable(&p, false),
                    _ => {} // symlink / special: remove_dir_all unlinks it, never follow
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(path);
}

fn make_writable(path: &std::path::Path, is_dir: bool) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = std::fs::symlink_metadata(path) {
            let mode = meta.permissions().mode();
            let want = if is_dir { 0o700 } else { 0o600 };
            if mode & want != want {
                let _ =
                    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode | want));
            }
        }
    }
    #[cfg(not(unix))]
    {
        let _ = is_dir;
        if let Ok(meta) = std::fs::symlink_metadata(path) {
            let mut perms = meta.permissions();
            if perms.readonly() {
                perms.set_readonly(false);
                let _ = std::fs::set_permissions(path, perms);
            }
        }
    }
}

type SharedBuf = std::sync::Arc<std::sync::Mutex<(Vec<u8>, bool, bool)>>; // data, truncated, done

fn read_capped(mut pipe: impl Read + Send + 'static) -> SharedBuf {
    let shared: SharedBuf = std::sync::Arc::new(std::sync::Mutex::new((Vec::new(), false, false)));
    let writer = shared.clone();
    std::thread::spawn(move || {
        let mut chunk = [0u8; 8192];
        loop {
            match pipe.read(&mut chunk) {
                Ok(0) => break,
                Ok(n) => {
                    if let Ok(mut guard) = writer.lock() {
                        if guard.0.len() < OUTPUT_CAP {
                            let take = (OUTPUT_CAP - guard.0.len()).min(n);
                            guard.0.extend_from_slice(&chunk[..take]);
                            if take < n {
                                guard.1 = true;
                            }
                        } else {
                            guard.1 = true;
                            // Keep draining so the child never blocks on a full pipe.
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

/// Arguments for the Windows tree kill: `/T` takes the child's whole
/// descendant tree with it, `/F` forces it. Kept as a pure function
/// so the `/T` (the part that used to be missing) is pinned by a
/// test on every platform, not only on Windows CI.
#[cfg(any(windows, test))]
fn taskkill_args(pid: u32) -> [String; 4] {
    ["/PID".into(), pid.to_string(), "/T".into(), "/F".into()]
}

/// Resolve a bare program name the way a Windows shell would
/// (issue #14). std only lets `.exe` be omitted: a bare `claude`,
/// `codex`, or `npx` installed by npm as `claude.cmd` on PATH is
/// "not found" to `Command::new`, so the default host and MCP
/// `npx` servers could never start on Windows. Search PATH in
/// order, trying PATHEXT extensions in order, and hand std the
/// full path — for `.cmd`/`.bat` std itself wraps `cmd.exe` and
/// escapes arguments (the BatBadBut fix), so no shell string is
/// ever built here. Only extensions std can launch are tried
/// (`.com`/`.exe`/`.bat`/`.cmd`); a `.ps1`-only install stays
/// not-found rather than resolving to something unlaunchable.
/// The current directory is never searched and relative/empty
/// PATH entries are skipped: a `claude.cmd` planted in the
/// probed workspace must not run in place of the real host.
/// Names with a path separator or an extension are left alone.
/// Pure (filesystem injected) so the rules are pinned by tests
/// on every platform, not only Windows CI.
#[cfg(any(windows, test))]
fn resolve_windows_program(
    program: &str,
    path_var: Option<&str>,
    pathext: Option<&str>,
    is_file: &dyn Fn(&str) -> bool,
) -> Option<String> {
    if program.is_empty() || program.contains(['/', '\\']) || program.contains('.') {
        return None;
    }
    let extensions: Vec<String> = pathext
        .unwrap_or(".COM;.EXE;.BAT;.CMD")
        .split(';')
        .map(|e| e.trim().to_ascii_lowercase())
        .filter(|e| matches!(e.as_str(), ".com" | ".exe" | ".bat" | ".cmd"))
        .collect();
    for dir in path_var?.split(';') {
        let dir = dir.trim().trim_matches('"');
        let bytes = dir.as_bytes();
        let absolute = dir.starts_with("\\\\")
            || (bytes.len() >= 3
                && bytes[0].is_ascii_alphabetic()
                && bytes[1] == b':'
                && (bytes[2] == b'\\' || bytes[2] == b'/'));
        if !absolute {
            continue;
        }
        let sep = if dir.ends_with(['\\', '/']) { "" } else { "\\" };
        for ext in &extensions {
            let candidate = format!("{dir}{sep}{program}{ext}");
            if is_file(&candidate) {
                return Some(candidate);
            }
        }
    }
    None
}

/// Program to hand `Command::new`: on Windows a bare name is
/// resolved through PATH+PATHEXT first (see
/// `resolve_windows_program`); elsewhere, and when nothing
/// matches, the name passes through unchanged so std's own
/// search and error reporting stay exactly as before.
pub(crate) fn resolve_program(program: &str) -> String {
    #[cfg(windows)]
    {
        let path_var = std::env::var("PATH").ok();
        let pathext = std::env::var("PATHEXT").ok();
        if let Some(found) = resolve_windows_program(
            program,
            path_var.as_deref(),
            pathext.as_deref(),
            &|candidate| std::path::Path::new(candidate).is_file(),
        ) {
            return found;
        }
    }
    program.to_string()
}

/// Kill the child's whole process tree so grandchildren that
/// inherited our pipes cannot keep pipefit hanging or running after
/// a timeout. std has no signal/tree-kill API and we forbid unsafe,
/// so we invoke the platform tool with an argv array (never a
/// shell): `/bin/kill` on the process group on Unix, `taskkill /T`
/// on Windows. Falls back to killing just the child. Note the
/// Windows form needs the leader alive to enumerate descendants;
/// grandchildren orphaned by an already-exited leader can escape
/// it (documented in docs/security.md).
pub(crate) fn kill_tree(child: &mut Child) {
    #[cfg(unix)]
    {
        let pgid = child.id();
        let killed = Command::new("/bin/kill")
            .args(["-KILL", "--", &format!("-{}", pgid)])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if killed {
            return;
        }
    }
    #[cfg(windows)]
    {
        let killed = Command::new("taskkill")
            .args(taskkill_args(child.id()))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if killed {
            return;
        }
    }
    let _ = child.kill();
}

pub fn run_probe_timeout(program: &str, args: &[&str], timeout: Duration) -> ProbeRun {
    let start = Instant::now();
    // Isolated scratch cwd: a probed tool must not read/write the caller's
    // working directory just because we asked for --help. Created
    // exclusively (a pre-planted symlink/dir is never followed) and
    // removed by the guard on every exit path.
    let scratch_guard = match create_exclusive_temp_dir("pipefit-probe") {
        Ok(g) => g,
        Err(e) => {
            return ProbeRun {
                args: args.iter().map(|s| s.to_string()).collect(),
                exit_code: None,
                stdout: Vec::new(),
                stderr: Vec::new(),
                stdout_truncated: false,
                stderr_truncated: false,
                timed_out: false,
                spawn_error: Some(format!("cannot create isolated probe directory: {e}")),
                elapsed_ms: start.elapsed().as_millis(),
            };
        }
    };
    let scratch = scratch_guard.path();
    let mut cmd = Command::new(resolve_program(program));
    cmd.args(args)
        .current_dir(scratch)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        // Pagers/editors would hang or mangle probe output; agents face the
        // same trap, but for measurement we neutralize pagers/editors only.
        // Color settings are deliberately untouched: ANSI-in-pipe is measured.
        .env("PAGER", "cat")
        .env("GIT_PAGER", "cat")
        .env("MANPAGER", "cat")
        .env("EDITOR", "false")
        .env("VISUAL", "false");
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // Own process group: terminal signals don't leak in, and on
        // timeout we can kill the whole tree (see kill_tree).
        cmd.process_group(0);
    }
    let mut child: Child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            drop(scratch_guard);
            return ProbeRun {
                args: args.iter().map(|s| s.to_string()).collect(),
                exit_code: None,
                stdout: Vec::new(),
                stderr: Vec::new(),
                stdout_truncated: false,
                stderr_truncated: false,
                timed_out: false,
                spawn_error: Some(e.to_string()),
                elapsed_ms: start.elapsed().as_millis(),
            };
        }
    };
    let out_buf = child.stdout.take().map(read_capped);
    let err_buf = child.stderr.take().map(read_capped);
    let mut timed_out = false;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {
                if start.elapsed() > timeout {
                    timed_out = true;
                    kill_tree(&mut child);
                    break child.wait().ok();
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(_) => break None,
        }
    };
    // Even after the child exits, a grandchild may hold the pipes open.
    // Wait briefly (shared deadline for both streams) for EOF, then kill
    // the tree and keep whatever partial output already arrived.
    let collect_deadline = Instant::now() + Duration::from_millis(400);
    let done = |b: &Option<SharedBuf>| -> bool {
        b.as_ref()
            .map(|s| s.lock().map(|g| g.2).unwrap_or(true))
            .unwrap_or(true)
    };
    while Instant::now() < collect_deadline && !(done(&out_buf) && done(&err_buf)) {
        std::thread::sleep(Duration::from_millis(10));
    }
    if !(done(&out_buf) && done(&err_buf)) {
        kill_tree(&mut child);
        let grace = Instant::now() + Duration::from_millis(200);
        while Instant::now() < grace && !(done(&out_buf) && done(&err_buf)) {
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    let take = |b: Option<SharedBuf>| -> (Vec<u8>, bool) {
        match b {
            None => (Vec::new(), false),
            Some(s) => match s.lock() {
                Ok(g) => (g.0.clone(), g.1 || !g.2),
                Err(_) => (Vec::new(), true),
            },
        }
    };
    let (stdout, stdout_truncated) = take(out_buf);
    let (stderr, stderr_truncated) = take(err_buf);
    drop(scratch_guard);
    ProbeRun {
        args: args.iter().map(|s| s.to_string()).collect(),
        exit_code: status.and_then(|s| s.code()),
        stdout,
        stderr,
        stdout_truncated,
        stderr_truncated,
        timed_out,
        spawn_error: None,
        elapsed_ms: start.elapsed().as_millis(),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    Pass,
    Partial,
    Fail,
}

impl Status {
    /// Three-level diagnostic severity shared with skill lint:
    /// fail = error, partial = warning, pass = info.
    pub fn severity(&self) -> &'static str {
        match self {
            Status::Fail => "error",
            Status::Partial => "warning",
            Status::Pass => "info",
        }
    }
    pub fn as_str(&self) -> &'static str {
        match self {
            Status::Pass => "pass",
            Status::Partial => "partial",
            Status::Fail => "fail",
        }
    }
}

/// Scoring rubric version. Scores are only comparable within one
/// ruleset; v2 (pipefit 0.2.0) rebalanced the original ten checks to
/// 80 points and added six documentation-surface checks worth 20.
pub const RULESET: u32 = 2;

/// Documentation link for a probe check id (scoring rubric in the
/// README). Every check diagnostic carries fix text + this link.
pub fn check_docs(_id: &str) -> &'static str {
    "https://github.com/xiaoyuzhou21/pipefit#scoring-rubric"
}

#[derive(Debug, Clone)]
pub struct Check {
    pub id: &'static str,
    pub name: &'static str,
    pub name_zh: &'static str,
    pub max: u32,
    pub score: u32,
    pub status: Status,
    pub detail: String,
    pub detail_zh: String,
    pub fix: &'static str,
    pub fix_zh: &'static str,
    /// Copy-pasteable remediation snippet (generic, stack-neutral).
    pub snippet: &'static str,
}

#[derive(Debug, Clone)]
pub struct Report {
    pub target: String,
    pub spawn_error: Option<String>,
    pub score: u32,
    /// Score under ruleset v1 (0.1.0 weights), for transition compare.
    pub score_v1: u32,
    pub grade: &'static str,
    pub checks: Vec<Check>,
    pub probes: Vec<ProbeRun>,
}

pub fn grade(score: u32) -> &'static str {
    match score {
        90..=100 => "A",
        75..=89 => "B",
        60..=74 => "C",
        40..=59 => "D",
        _ => "F",
    }
}

fn has_ansi(bytes: &[u8]) -> bool {
    // Any escape sequence, not just CSI color codes: OSC hyperlinks
    // (ESC ] 8 ;; url BEL) and window-title sequences in piped output
    // pollute agent parsing just the same, and used to score a clean
    // 8/8 here. ESC followed by an intermediate/final byte
    // (0x20..=0x7e) starts a sequence; a lone trailing ESC is not one.
    bytes
        .windows(2)
        .any(|w| w[0] == 0x1b && (0x20..=0x7e).contains(&w[1]))
}

fn contains_digit(s: &str) -> bool {
    s.chars().any(|c| c.is_ascii_digit())
}

/// Strip ANSI escapes and control characters so a hostile or sloppy CLI
/// cannot inject terminal sequences into our own report.
pub fn sanitize(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            // Only an intermediate/final byte (0x20..=0x7e) makes this
            // an escape sequence; ESC before a newline drops just the
            // ESC and keeps the newline.
            let next = chars
                .clone()
                .next()
                .filter(|c2| ('\u{20}'..='\u{7e}').contains(c2));
            if next.is_some() {
                chars.next();
            }
            match next {
                // CSI: ESC [ params/intermediates, final 0x40..=0x7e.
                Some('[') => {
                    for c2 in chars.by_ref() {
                        if ('\u{40}'..='\u{7e}').contains(&c2) {
                            break;
                        }
                    }
                }
                // String sequences (OSC `]`, DCS `P`, SOS `X`, PM `^`,
                // APC `_`): run until BEL or ST (ESC \); an
                // unterminated one swallows the rest. Dropping only
                // the ESC used to leak `]8;;https://…` into reports.
                Some(']' | 'P' | 'X' | '^' | '_') => {
                    let mut prev_esc = false;
                    for c2 in chars.by_ref() {
                        if c2 == '\u{07}' || (prev_esc && c2 == '\\') {
                            break;
                        }
                        prev_esc = c2 == '\u{1b}';
                    }
                }
                // Other escapes: intermediates 0x20..=0x2f, then one
                // final byte 0x30..=0x7e (charset selects, ESC c, …).
                Some(c2) if ('\u{20}'..='\u{2f}').contains(&c2) => {
                    for c3 in chars.by_ref() {
                        if ('\u{30}'..='\u{7e}').contains(&c3) {
                            break;
                        }
                    }
                }
                // Single final byte (ESC c, ESC M, …) or lone ESC at
                // end of input: drop it and move on.
                _ => {}
            }
            continue;
        }
        if c == '\n' || c == '\t' || !c.is_control() {
            out.push(c);
        }
    }
    out
}

/// First `x.y.z` (digits.digits.digits) in the text, if any. The
/// match must be a whole dotted token: a four-part sequence such as
/// an IPv4 address (`192.168.1.1`) or a `1.2.3.4` build stamp is not
/// a semver, so a candidate preceded by a digit/dot or followed by
/// `.` + digit is rejected instead of returning its first three
/// parts. (A calver-shaped `2026.12.27` still counts — it is
/// indistinguishable from a real version, and tools do ship it.)
pub fn find_semver(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            let preceded =
                start > 0 && (bytes[start - 1].is_ascii_digit() || bytes[start - 1] == b'.');
            let mut parts = 0;
            let mut j = i;
            loop {
                let digit_start = j;
                while j < bytes.len() && bytes[j].is_ascii_digit() {
                    j += 1;
                }
                if j == digit_start {
                    break;
                }
                parts += 1;
                if parts == 3 {
                    let followed_by_part =
                        j + 1 < bytes.len() && bytes[j] == b'.' && bytes[j + 1].is_ascii_digit();
                    if !preceded && !followed_by_part {
                        return Some(text[start..j].to_string());
                    }
                    break;
                }
                if j < bytes.len() && bytes[j] == b'.' {
                    j += 1;
                } else {
                    break;
                }
            }
            i = start + 1;
        } else {
            i += 1;
        }
    }
    None
}

/// True when `text` ends with `phrase` as whole words, not as the
/// tail of a longer word (`casino` does not end with the word `no`).
fn ends_with_phrase(text: &str, phrase: &str) -> bool {
    text == phrase
        || text
            .strip_suffix(phrase)
            .is_some_and(|head| !head.ends_with(|c: char| c.is_ascii_alphanumeric()))
}

/// True when `text` starts with `phrase` as whole words.
fn starts_with_phrase(text: &str, phrase: &str) -> bool {
    text == phrase
        || text.strip_prefix(phrase).is_some_and(|tail| {
            !tail.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        })
}

/// True when the flag occurrence at `at` in `line` is denied rather
/// than advertised: "does not support --json", "no --json",
/// "--yes (unsupported on this platform)", "--json is not
/// available". The denial has to attach to this occurrence — a
/// blanket "line contains `does not`" test also rejected honest
/// descriptions of what a flag does ("--quiet  does not print
/// progress", "--no-color  does not emit ANSI colors"), costing
/// those tools their color-control and verbosity points.
fn occurrence_is_negated(line: &str, at: usize, flag: &str) -> bool {
    // Denial before the flag, allowing filler words in between
    // ("does not support the --json flag", "unsupported flags: --json").
    let mut before = line[..at].trim_end();
    loop {
        let stripped = before.trim_end_matches([':', ';', ',', '(', '[']);
        let word_start = stripped
            .char_indices()
            .rev()
            .find(|(_, c)| c.is_whitespace())
            .map(|(i, c)| i + c.len_utf8())
            .unwrap_or(0);
        if matches!(
            &stripped[word_start..],
            "the" | "a" | "an" | "flag" | "flags" | "option" | "options"
        ) {
            before = stripped[..word_start].trim_end();
        } else {
            before = stripped;
            break;
        }
    }
    const BEFORE: &[&str] = &[
        "does not support",
        "do not support",
        "doesn't support",
        "does not offer",
        "do not offer",
        "does not provide",
        "do not provide",
        "does not have",
        "do not have",
        "not support",
        "no support for",
        "does not honor",
        "do not honor",
        "does not read",
        "do not read",
        "does not use",
        "do not use",
        "does not accept",
        "do not accept",
        "ignores",
        "unsupported",
        "not supported",
        "not available",
        "without",
        "no",
    ];
    if BEFORE.iter().any(|p| ends_with_phrase(before, p)) {
        return true;
    }
    // Denial right after the flag ("--json unsupported",
    // "--json (not available on Windows)"), or after one filler
    // noun ("--json output is not supported"). A description that
    // merely mentions unsupported values later is not a denial.
    let after = line[at + flag.len()..]
        .trim_start()
        .trim_start_matches([':', ';', ',', '(', '[', '-'])
        .trim_start();
    const AFTER: &[&str] = &[
        "unsupported",
        "not supported",
        "not available",
        "is unsupported",
        "is not supported",
        "is not available",
        "no longer supported",
        "no longer available",
        "is no longer supported",
        "is no longer available",
        "ignored",
        "is ignored",
        "are ignored",
        "not honored",
        "is not honored",
        "are not honored",
        "is not read",
        "are not read",
        "not read",
        "is not used",
        "are not used",
        "not used",
        "is not accepted",
        "are not accepted",
        "is not provided",
        "are not provided",
        "not provided",
        "not documented",
        "is not documented",
        "are not documented",
        "undocumented",
        "is undocumented",
        "are undocumented",
        "is missing",
        "are missing",
    ];
    if AFTER.iter().any(|p| starts_with_phrase(after, p)) {
        return true;
    }
    let mut words = after.splitn(2, char::is_whitespace);
    if let (Some(filler), Some(rest)) = (words.next(), words.next()) {
        if matches!(
            filler,
            "flag"
                | "option"
                | "mode"
                | "output"
                | "format"
                | "documentation"
                | "variable"
                | "variables"
                | "vars"
                | "file"
                | "files"
                | "page"
                | "pages"
                | "information"
                | "info"
                | "section"
                | "sections"
        ) {
            let rest = rest.trim_start();
            return AFTER
                .iter()
                .filter(|p| p.starts_with("is ") || p.starts_with("are "))
                .any(|p| starts_with_phrase(rest, p));
        }
    }
    false
}

/// True when `flag` appears in `line` as a whole flag token that
/// is advertised, not denied (see `occurrence_is_negated`). Whole
/// token, not the prefix of a longer flag name: `--jsonpath` is
/// not `--json`, `--batch-size` is not `--batch`, and
/// `--yesterday` is not `--yes` — a substring check used to award
/// full structured-output and noninteractive points for exactly
/// those lookalikes. The character after the flag must not
/// continue a flag name (alphanumeric, `-`, `_`); `=`, whitespace,
/// brackets and punctuation all end the token, so `--json`,
/// `[--json]` and `--color=never` still count. The character
/// before must not be part of a longer name either (`---json` is
/// a different token).
fn flag_advertised_in_line(line: &str, flag: &str) -> bool {
    let name_char = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    line.match_indices(flag).any(|(at, _)| {
        let before_ok = line[..at].chars().next_back().is_none_or(|c| !name_char(c));
        let after_ok = line[at + flag.len()..]
            .chars()
            .next()
            .is_none_or(|c| !name_char(c));
        before_ok && after_ok && !occurrence_is_negated(line, at, flag)
    })
}

/// True when one of `flags` appears on an option line of the
/// (lowercased) help text — a line whose first non-space char is '-'
/// — as an advertised whole flag token. Prose mentions don't count
/// as advertising a switch.
pub fn option_line_has(help_lower: &str, flags: &[&str]) -> bool {
    help_lower.lines().any(|line| {
        let t = line.trim_start();
        t.starts_with('-') && flags.iter().any(|f| flag_advertised_in_line(t, f))
    })
}

/// The structured-output flag the (lowercased) help advertises, if
/// any: `--json`, or its streaming equivalents `--jsonl`/`--ndjson`
/// (which used to pass only by containing `--json` as a substring).
/// Unlike the option-line checks this scans every line, because
/// tools often advertise `--json` in usage/examples rather than an
/// options list — but denied mentions and lookalikes such as
/// `--jsonpath`/`--json-schema` do not count.
pub fn advertised_json_flag(help_lower: &str) -> Option<&'static str> {
    ["--json", "--jsonl", "--ndjson"].into_iter().find(|flag| {
        help_lower
            .lines()
            .any(|line| flag_advertised_in_line(line, flag))
    })
}

/// True when the (lowercased) help mentions structured output
/// without denying it — the partial-credit signal behind
/// `advertised_json_flag`. A bare substring scan used to award
/// those 6 points to a tool whose help says "does not support
/// --json" or "json output is not supported": the denial itself
/// was the only mention. A non-denied mention still counts even
/// when it is only a lookalike such as `--jsonpath` querying JSON
/// documents, and a denied mention does not cancel a real one
/// elsewhere in the help.
pub fn mentions_structured_output(help_lower: &str) -> bool {
    help_lower.lines().any(|line| {
        flag_advertised_in_line(line, "--output")
            || line.match_indices("json").any(|(at, _)| {
                // For `--json`/`--jsonpath` the denial attaches
                // before the dashes ("does not support --json"),
                // so anchor the occurrence there.
                let start = if line[..at].ends_with("--") {
                    at - 2
                } else {
                    at
                };
                !occurrence_is_negated(line, start, &line[start..at + 4])
            })
    })
}

/// True when one of `phrases` appears in the (lowercased) help
/// without being denied — the prose-signal counterpart of
/// `flag_advertised_in_line`. These signals used to be bare
/// substring scans, so a help that explicitly denies the capability
/// earned the points for the denial itself: "NO_COLOR is ignored"
/// scored full color-control, "exit codes are not documented"
/// scored the documented-exit-codes points, and "there is no
/// confirmation flag" scored full noninteractive-switch. A denied
/// mention does not cancel a real one elsewhere in the help.
pub fn prose_signal(help_lower: &str, phrases: &[&str]) -> bool {
    help_lower.lines().any(|line| {
        phrases.iter().any(|phrase| {
            line.match_indices(phrase).any(|(at, _)| {
                // "exit codes are not documented": the denial
                // attaches after the plural, so include a trailing
                // plural `s` in the occurrence.
                let mut end = at + phrase.len();
                if line[end..].starts_with('s')
                    && line[end + 1..]
                        .chars()
                        .next()
                        .is_none_or(|c| !c.is_ascii_alphanumeric())
                {
                    end += 1;
                }
                // "no confirmation flag/option" denies that the
                // switch exists; "no confirmation needed/prompt"
                // is the positive statement.
                if *phrase == "no confirmation" {
                    let next_word = line[end..]
                        .trim_start()
                        .split(|c: char| !c.is_ascii_alphanumeric())
                        .next()
                        .unwrap_or("");
                    if matches!(next_word, "flag" | "option" | "switch" | "setting") {
                        return false;
                    }
                }
                !occurrence_is_negated(line, at, &line[at..end])
            })
        })
    })
}

/// True when the (lowercased) text shows prompt-like wording that
/// is actually presented to the user, not denied: a help that says
/// "never asks are you sure" or "no [y/n] prompt" used to lose
/// headless points for documenting the absence of a prompt. A
/// denied mention does not cancel a real prompt elsewhere.
pub fn prompt_like(lower: &str) -> bool {
    const PROMPTS: &[&str] = &["[y/n]", "(y/n)", "press enter", "are you sure"];
    const DENIALS: &[&str] = &[
        "never",
        "no prompt",
        "no confirmation",
        "no interactive",
        "not prompt",
        "n't prompt",
        "not ask",
        "n't ask",
        "without prompt",
        "without asking",
        "without confirmation",
        "won't ask",
        "will not ask",
        "non-interactive",
        "noninteractive",
    ];
    lower.lines().any(|line| {
        PROMPTS.iter().any(|prompt| {
            line.match_indices(prompt).any(|(at, _)| {
                // Denial in the clause before the prompt wording
                // ("never asks 'are you sure'", "no [y/n] prompt"),
                // or a trailing "prompt" denied right after it
                // ("[y/n] prompts are never shown").
                let before = &line[..at];
                let clause_start = before.rfind(['.', ';', ',']).map(|i| i + 1).unwrap_or(0);
                let clause = &before[clause_start..];
                // Only a denial near the prompt wording attaches
                // to it ("answer no to continue [y/n]" is a real
                // prompt, not a denied one).
                let window_start = clause
                    .char_indices()
                    .rev()
                    .nth(39)
                    .map(|(i, _)| i)
                    .unwrap_or(0);
                let clause = &clause[window_start..];
                if DENIALS.iter().any(|d| clause.contains(d))
                    || clause.trim_end().ends_with(" no")
                    || clause.trim() == "no"
                {
                    return false;
                }
                let after = &line[at + prompt.len()..];
                let after_clause = after.split(['.', ';']).next().unwrap_or("");
                !(after_clause.contains("never")
                    || after_clause.contains("not shown")
                    || after_clause.contains("not displayed")
                    || after_clause.contains("is disabled")
                    || after_clause.contains("are disabled"))
            })
        })
    })
}

/// True when a help line lists at least one advertised (not
/// denied) long option: "--json is not supported" used to count
/// as "options listed" for help-quality merely for starting with
/// '-' and containing '--'.
fn line_lists_advertised_option(line: &str) -> bool {
    let t = line.trim_start();
    if !t.starts_with('-') {
        return false;
    }
    let mut rest = t;
    while let Some(at) = rest.find("--") {
        let tail = &rest[at + 2..];
        let name_len = tail
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
            .unwrap_or(tail.len());
        if name_len > 0 {
            let flag = &rest[at..at + 2 + name_len];
            if flag_advertised_in_line(t, flag) {
                return true;
            }
        }
        rest = &rest[at + 2..];
    }
    false
}

/// The deliberately invalid flag used to probe error handling.
pub const INVALID_FLAG: &str = "--pipefit-invalid-flag-xyz";

/// True when the invalid-flag output actually tells the caller what
/// went wrong or what to do next. The probe flag itself is stripped
/// first: its name contains "invalid", so a tool that merely echoes
/// the flag back (`echoer: --pipefit-invalid-flag-xyz`) used to earn
/// the full actionable-errors points without saying anything.
/// Keywords must be whole words, so "try" no longer matches inside
/// "entry" and "invalid" does not match inside other flag names.
pub fn error_is_actionable(invalid_lower: &str) -> bool {
    let cleaned = invalid_lower.replace(INVALID_FLAG, " ");
    if cleaned.contains("--help") {
        return true;
    }
    cleaned
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|word| {
            matches!(
                word,
                "unknown"
                    | "invalid"
                    | "unrecognized"
                    | "unrecognised"
                    | "unexpected"
                    | "usage"
                    | "try"
            )
        })
}

fn yn(b: bool) -> &'static str {
    if b {
        "是"
    } else {
        "否"
    }
}

pub fn probe_cli(target: &str) -> Report {
    // Resolve relative paths before switching to the scratch cwd.
    let resolved;
    let program = if target.contains('/') {
        match std::fs::canonicalize(target) {
            Ok(p) => {
                resolved = p.to_string_lossy().into_owned();
                &resolved
            }
            Err(_) => target,
        }
    } else {
        target
    };
    // Total budget: the whole checkup stays under ~10s even when every
    // probe hangs and fallbacks fire.
    let budget = Instant::now() + Duration::from_millis(7500);
    let remaining = |budget: Instant| -> Duration {
        budget
            .saturating_duration_since(Instant::now())
            .min(PROBE_TIMEOUT)
    };
    let mut all_probes: Vec<ProbeRun> = Vec::new();
    let run = |args: &[&str], all: &mut Vec<ProbeRun>| -> ProbeRun {
        let r = run_probe_timeout(program, args, remaining(budget));
        all.push(r.clone());
        r
    };
    let help = run(&["--help"], &mut all_probes);
    let help = if help.spawn_error.is_none()
        && (!help.succeeded() || help.combined_text().trim().len() < 20)
    {
        let alt = run(&["-h"], &mut all_probes);
        if alt.combined_text().len() > help.combined_text().len() {
            alt
        } else {
            help
        }
    } else {
        help
    };
    let version = run(&["--version"], &mut all_probes);
    let version = if version.spawn_error.is_none()
        && (!version.succeeded() || !contains_digit(&version.combined_text()))
    {
        let alt = run(&["-V"], &mut all_probes);
        if alt.succeeded() && contains_digit(&alt.combined_text()) {
            alt
        } else {
            version
        }
    } else {
        version
    };
    let invalid = run(&[INVALID_FLAG], &mut all_probes);
    let probes = all_probes;
    let spawn_failed = help.spawn_error.is_some();

    let help_text = help.combined_text();
    let help_lower = help_text.to_lowercase();
    let version_text = version.combined_text();
    let invalid_text = invalid.combined_text();
    let invalid_lower = invalid_text.to_lowercase();

    let mut checks: Vec<Check> = Vec::new();
    let mut push =
        |id, name, name_zh, max, score, detail: String, detail_zh: String, fix, fix_zh, snippet| {
            let status = if score == max {
                Status::Pass
            } else if score == 0 {
                Status::Fail
            } else {
                Status::Partial
            };
            checks.push(Check {
                id,
                name,
                name_zh,
                max,
                score,
                status,
                detail,
                detail_zh,
                fix,
                fix_zh,
                snippet,
            });
        };

    // Evidence shared by v1/v2 scoring.
    let help_ok = help.succeeded() && help_text.trim().len() >= 40;
    let help_partial = help_text.trim().len() >= 40;
    // Denial-aware like the other prose signals: "no usage
    // information", "no options are supported" and "no examples
    // are provided" used to earn full help-quality points for the
    // denials themselves. Options also count when real option
    // lines (or a usage line listing [--flags]) are present, even
    // if the words "option"/"flag" never appear.
    let has_usage = prose_signal(&help_lower, &["usage"]);
    let has_options = prose_signal(&help_lower, &["option", "flag"])
        || help_lower.lines().any(|line| {
            let t = line.trim_start();
            line_lists_advertised_option(line) || (t.starts_with("usage") && t.contains("[--"))
        });
    let has_examples = prose_signal(&help_lower, &["example"]);
    let version_ok = version.succeeded() && contains_digit(&version_text);
    let semver = find_semver(&version_text);
    let json_flag = advertised_json_flag(&help_lower);
    let advertises_json = json_flag.is_some();
    let mentions_structured = mentions_structured_output(&help_lower);
    let invalid_rejected = !invalid.timed_out
        && invalid.spawn_error.is_none()
        && matches!(invalid.exit_code, Some(c) if c != 0);
    let documents_exit_codes =
        prose_signal(&help_lower, &["exit code", "exit status", "return code"]);
    let actionable = error_is_actionable(&invalid_lower);
    // Every probe, both streams: this used to enumerate streams by
    // hand and missed `version.stderr`, so a CLI printing a colored
    // warning next to its version scored a clean 8/8. Fallback
    // probes (-h/-V) count too — escape codes emitted into a pipe
    // pollute agent parsing whichever probe produced them.
    let ansi = probes
        .iter()
        .any(|p| has_ansi(&p.stdout) || has_ansi(&p.stderr));
    let any_timeout = probes.iter().any(|p| p.timed_out);
    let prompt_like = prompt_like(&help_lower) || prompt_like(&invalid_lower);
    let help_on_stdout = !help.stdout.is_empty();
    let error_on_stderr = !invalid.stderr.is_empty();
    let help_ms = help.elapsed_ms;

    // v1 score (ruleset v1, pipefit 0.1.0 weights) kept for one
    // transition cycle so users can compare against old badges.
    let score_v1: u32 =
        (if help_ok {
            15
        } else if help_partial {
            7
        } else {
            0
        }) + ((has_usage as u32) * 2 + (has_options as u32) * 2 + (has_examples as u32)).min(5)
            + (if version_ok {
                10
            } else if contains_digit(&version_text) {
                4
            } else {
                0
            })
            + (if advertises_json {
                15
            } else if mentions_structured {
                7
            } else {
                0
            })
            + (if invalid_rejected { 15 } else { 0 })
            + (if actionable && invalid_rejected {
                10
            } else if !invalid_text.trim().is_empty() {
                4
            } else {
                0
            })
            + (if ansi || spawn_failed { 0 } else { 10 })
            + (if any_timeout || spawn_failed {
                0
            } else if prompt_like {
                5
            } else {
                10
            })
            + (help_on_stdout as u32) * 3
            + (error_on_stderr as u32) * 2
            + (if spawn_failed {
                0
            } else if help_ms < 1000 {
                5
            } else if help_ms < 3000 {
                2
            } else {
                0
            });

    // ---- ruleset v2: original ten checks rebalanced to 80 points ----

    // 1. help availability (12)
    push(
        "help",
        "Help is available (--help exits 0 with real content)",
        "有帮助可用（--help 以 0 退出并输出真实内容）",
        12,
        if help_ok {
            12
        } else if help_partial {
            6
        } else {
            0
        },
        format!(
            "`{} {}` exit={:?}, {} bytes of output{}",
            target,
            help.args.join(" "),
            help.exit_code,
            help_text.len(),
            if help.timed_out {
                ", TIMED OUT".to_string()
            } else if let Some(e) = &help.spawn_error {
                format!(", spawn failed: {}", e)
            } else {
                String::new()
            }
        ),
        format!(
            "`{} {}` 退出码={:?}，输出 {} 字节{}",
            target,
            help.args.join(" "),
            help.exit_code,
            help_text.len(),
            if help.timed_out {
                "，超时".to_string()
            } else if let Some(e) = &help.spawn_error {
                format!("，启动失败：{}", e)
            } else {
                String::new()
            }
        ),
        "Support --help/-h, print usage to stdout, exit 0.",
        "支持 --help/-h，帮助打到 stdout 并以 0 退出。",
        r#"match args.first().map(String::as_str) {
    Some("--help") | Some("-h") => { print!("{HELP}"); exit(0) }
    _ => { /* run */ }
}"#,
    );

    // 2. help quality (4)
    let quality = (has_usage as u32) * 2 + (has_options as u32) + (has_examples as u32);
    push(
        "help-quality",
        "Help documents usage, options and examples",
        "帮助写清用法、选项与示例",
        4,
        quality.min(4),
        format!(
            "usage section: {}, options listed: {}, examples: {}",
            has_usage, has_options, has_examples
        ),
        format!(
            "用法段：{}，列出选项：{}，示例：{}",
            yn(has_usage),
            yn(has_options),
            yn(has_examples)
        ),
        "Include a Usage line, an options list and at least one example in --help.",
        "--help 里包含 Usage 行、选项清单和至少一个示例。",
        r#"Usage: my-tool [OPTIONS] <command>

Options:
  --json   Machine-readable output

Examples:
  my-tool status --json"#,
    );

    // 3. version (8): responds+exit 0 (4), parseable version (2),
    //    on stdout (2).
    let version_score = (if version_ok {
        4
    } else if contains_digit(&version_text) {
        2
    } else {
        0
    }) + (if semver.is_some() {
        2
    } else if contains_digit(&version_text) {
        1
    } else {
        0
    }) + (if version_ok && !version.stdout.is_empty() {
        2
    } else {
        0
    });
    push(
        "version",
        "Version is machine-checkable (--version, semver, stdout)",
        "版本可机读（--version、语义版本、stdout）",
        8,
        version_score,
        format!(
            "`{} {}` exit={:?}, semver: {}, output: {}",
            target,
            version.args.join(" "),
            version.exit_code,
            semver.as_deref().unwrap_or("none"),
            sanitize(version_text.trim())
                .chars()
                .take(80)
                .collect::<String>()
        ),
        format!(
            "`{} {}` 退出码={:?}，语义版本：{}，输出：{}",
            target,
            version.args.join(" "),
            version.exit_code,
            semver.as_deref().unwrap_or("无"),
            sanitize(version_text.trim())
                .chars()
                .take(80)
                .collect::<String>()
        ),
        "Support --version/-V printing e.g. `name 1.2.3` to stdout, exit 0.",
        "支持 --version/-V，向 stdout 打印如 `name 1.2.3` 并以 0 退出。",
        r#"Some("--version") | Some("-V") => println!("my-tool {}", env!("CARGO_PKG_VERSION"))"#,
    );

    // 4. structured output (12) — judged from help advertising; we
    //    never execute a bare --json against an unknown tool.
    push(
        "structured-output",
        "Structured output is offered (--json or equivalent, per --help)",
        "提供结构化输出（--json 或等价方式，见 --help）",
        12,
        if advertises_json { 12 } else if mentions_structured { 6 } else { 0 },
        if let Some(flag) = json_flag {
            format!("--help advertises {}", flag)
        } else if mentions_structured {
            "--help mentions structured output but no --json flag".to_string()
        } else {
            "no --json / structured output mentioned in --help".to_string()
        },
        if let Some(flag) = json_flag {
                    format!("--help 宣传了 {}", flag)
                } else if mentions_structured {
                    "--help 提到了结构化输出，但没有 --json 开关".to_string()
                } else {
                    "--help 未提及 --json / 结构化输出".to_string()
                },
        "Add --json (or --output json) so agents parse data, not prose. Keep stdout pure JSON in that mode.",
        "加 --json（或 --output json），让 agent 解析数据而不是散文；该模式下 stdout 保持纯 JSON。",
        r#"if json { println!("{{\"ok\":true,\"items\":[]}}") } else { println!("ok: 0 items") }"#,
    );

    // 5. exit-code semantics (12): behavior (9) + documented (3).
    push(
        "exit-codes",
        "Invalid usage fails loudly and exit codes are documented",
        "无效用法响亮失败且退出码有说明",
        12,
        (if invalid_rejected { 9 } else { 0 }) + (if documents_exit_codes { 3 } else { 0 }),
        format!(
            "`{} {}` exit={:?}{}; exit codes documented: {}",
            target,
            INVALID_FLAG,
            invalid.exit_code,
            if invalid.timed_out {
                " (timed out)"
            } else if invalid.exit_code == Some(0) {
                " — silent success: agents cannot detect failure"
            } else {
                ""
            },
            documents_exit_codes
        ),
        format!(
            "`{} {}` 退出码={:?}{}；退出码有说明：{}",
            target,
            INVALID_FLAG,
            invalid.exit_code,
            if invalid.timed_out {
                "（超时）"
            } else if invalid.exit_code == Some(0) {
                " —— 静默成功：agent 无法察觉失败"
            } else {
                ""
            },
            yn(documents_exit_codes)
        ),
        "Exit non-zero (2 for usage errors) on unknown flags, and document exit codes in --help.",
        "未知参数以非零退出（用法错误用 2），并在 --help 里写明退出码含义。",
        r#"other => { eprintln!("error: unknown flag `{other}`"); exit(2) }

Exit codes:
  0  ok
  1  check or gate failed
  2  usage error"#,
    );

    // 6. actionable errors (8)
    push(
        "actionable-errors",
        "Error messages tell the caller what to do next",
        "错误信息告诉调用方下一步怎么做",
        8,
        if actionable && invalid_rejected {
            8
        } else if !invalid_text.trim().is_empty() {
            3
        } else {
            0
        },
        format!(
            "invalid-flag output: {}",
            sanitize(invalid_text.trim()).chars().take(120).collect::<String>()
        ),
        format!(
                    "无效参数输出：{}",
                    sanitize(invalid_text.trim()).chars().take(120).collect::<String>()
                ),
        "On error, name the problem and point to --help, e.g. `error: unknown flag --x. Try --help.`",
        "出错时说清问题并指向 --help，如 `error: unknown flag --x. Try --help.`。",
        r#"eprintln!("error: unknown flag `{flag}`. Try `my-tool --help`.");
exit(2);"#,
    );

    // 7. ANSI pollution (8)
    push(
        "no-ansi",
        "No ANSI color/escape codes when stdout is not a TTY",
        "stdout 非 TTY 时无 ANSI 颜色/转义码",
        8,
        if ansi || spawn_failed { 0 } else { 8 },
        if ansi {
            "escape sequences found in piped output".to_string()
        } else {
            "piped output is clean plain text".to_string()
        },
        if ansi {
            "管道输出中发现转义序列".to_string()
        } else {
            "管道输出是干净的纯文本".to_string()
        },
        "Disable colors when not a TTY; honor NO_COLOR and --no-color.",
        "非 TTY 时关闭颜色；尊重 NO_COLOR 并提供 --no-color。",
        r#"let color = std::io::stdout().is_terminal()
    && std::env::var_os("NO_COLOR").is_none() && !no_color_flag;"#,
    );

    // 8. headless / no interactive trap (8)
    push(
        "headless",
        "Headless-safe: probes finish with stdin closed, no prompts",
        "无头安全：stdin 关闭时探测也能完成、不弹提示",
        8,
        if any_timeout || spawn_failed {
            0
        } else if prompt_like {
            4
        } else {
            8
        },
        if any_timeout {
            "a probe hung past the timeout with stdin closed".to_string()
        } else if prompt_like {
            "prompt-like text detected in probe output".to_string()
        } else {
            "all probes completed headlessly".to_string()
        },
        if any_timeout {
            "stdin 关闭时有探测超时挂起".to_string()
        } else if prompt_like {
            "探测输出中发现疑似交互提示的文字".to_string()
        } else {
            "全部探测均在无头模式下完成".to_string()
        },
        "Never prompt when stdin/stdout is not a TTY; provide --yes/--force flags instead.",
        "stdin/stdout 非 TTY 时绝不弹交互提示；改用 --yes/--force 开关。",
        r#"if !yes && !std::io::stdin().is_terminal() {
    eprintln!("error: confirmation required; pass --yes in scripts"); exit(2);
}"#,
    );

    // 9. stdout/stderr hygiene (4)
    push(
        "stream-hygiene",
        "Help goes to stdout, errors go to stderr",
        "帮助走 stdout、错误走 stderr",
        4,
        (help_on_stdout as u32) * 2 + (error_on_stderr as u32) * 2,
        format!(
            "help on stdout: {}, error on stderr: {}",
            help_on_stdout, error_on_stderr
        ),
        format!(
            "帮助在 stdout：{}，错误在 stderr：{}",
            yn(help_on_stdout),
            yn(error_on_stderr)
        ),
        "Print --help/--version/results to stdout; diagnostics and errors to stderr.",
        "--help/--version/结果打到 stdout；诊断与错误打到 stderr。",
        r#"println!("{result}");            // stdout: data
eprintln!("warning: {note}");  // stderr: diagnostics"#,
    );

    // 10. speed (4)
    push(
        "speed",
        "Starts fast (--help under 1s)",
        "启动快（--help 1 秒内）",
        4,
        if spawn_failed {
            0
        } else if help_ms < 1000 {
            4
        } else if help_ms < 3000 {
            2
        } else {
            0
        },
        format!("--help took {} ms", help_ms),
        format!("--help 用时 {} 毫秒", help_ms),
        "Keep startup lean; agents call CLIs in loops.",
        "保持启动轻量；agent 会在循环里反复调用 CLI。",
        r#"// Defer heavy init (config, network, indexing) until after
// --help/--version handling, so probes stay under 1s."#,
    );

    // ---- ruleset v2 additions (20 points) ----
    // Advertised-surface rules: judged from --help only, option
    // signals must appear on option lines, negated mentions don't
    // count. Same epistemics as structured-output.

    // 11. non-interactive switch (5)
    let noninteractive_full = option_line_has(
        &help_lower,
        &[
            "--yes",
            "--assume-yes",
            "--no-input",
            "--non-interactive",
            "--noninteractive",
            "--batch",
        ],
    ) || prose_signal(
        &help_lower,
        &["never prompts", "does not prompt", "no confirmation"],
    );
    let noninteractive_partial = option_line_has(&help_lower, &["--force", "--no-pager"]);
    push(
        "noninteractive-switch",
        "Unattended use is documented (--yes/--no-input or never prompts)",
        "无人值守用法有说明（--yes/--no-input 或从不弹提示）",
        5,
        if noninteractive_full {
            5
        } else if noninteractive_partial {
            2
        } else {
            0
        },
        if noninteractive_full {
            "--help documents unattended operation".to_string()
        } else if noninteractive_partial {
            "only --force/--no-pager documented".to_string()
        } else {
            "no --yes/--no-input/non-interactive story in --help".to_string()
        },
        if noninteractive_full {
                    "--help 说明了无人值守运行方式".to_string()
                } else if noninteractive_partial {
                    "只说明了 --force/--no-pager".to_string()
                } else {
                    "--help 没有 --yes/--no-input/非交互说明".to_string()
                },
        "Add --yes/--no-input (or state in --help that the tool never prompts) so agents cannot hang on a confirmation prompt.",
        "加 --yes/--no-input（或在 --help 声明从不弹提示），避免 agent 卡在确认提示上。",
        r#"Options:
  --yes   Skip confirmation prompts (for scripts and agents)"#,
    );

    // 12. color control (3)
    let color_full = option_line_has(
        &help_lower,
        &["--no-color", "--color=never", "--color never"],
    ) || prose_signal(&help_lower, &["no_color"]);
    let color_partial = option_line_has(&help_lower, &["--color", "--ansi"]);
    push(
        "color-control",
        "Color can be turned off (--no-color / NO_COLOR documented)",
        "颜色可关闭（--no-color / NO_COLOR 有说明）",
        3,
        if color_full {
            3
        } else if color_partial {
            1
        } else {
            0
        },
        if color_full {
            "--help documents a color opt-out".to_string()
        } else if color_partial {
            "color flag mentioned without a documented off switch".to_string()
        } else {
            "no --no-color / NO_COLOR documented".to_string()
        },
        if color_full {
            "--help 说明了关闭颜色的方法".to_string()
        } else if color_partial {
            "提到了颜色开关，但没说明怎么关".to_string()
        } else {
            "未说明 --no-color / NO_COLOR".to_string()
        },
        "Support --no-color / NO_COLOR and advertise it in --help so agents get parseable output.",
        "支持 --no-color / NO_COLOR 并在 --help 写明，让 agent 拿到可解析输出。",
        r#"Options:
  --no-color   Disable colored output (NO_COLOR env also honored)"#,
    );

    // 13. verbosity control (3)
    let quiet = option_line_has(&help_lower, &["--quiet", "--silent"]);
    let verbose = option_line_has(&help_lower, &["--verbose", "--debug"]);
    let verbosity_partial = option_line_has(&help_lower, &["--log-level", "--no-progress"]);
    push(
        "verbosity-control",
        "Output volume is controllable (--quiet and --verbose)",
        "输出量可控（--quiet 与 --verbose）",
        3,
        if quiet && verbose {
            3
        } else if quiet || verbose {
            2
        } else if verbosity_partial {
            1
        } else {
            0
        },
        format!("quiet switch: {}, verbose switch: {}", quiet, verbose),
        format!("安静开关：{}，详细开关：{}", yn(quiet), yn(verbose)),
        "Advertise --quiet/--silent and --verbose so agents can control output volume.",
        "提供 --quiet/--silent 与 --verbose，让 agent 控制输出量。",
        r#"Options:
  --quiet     Only print the result line
  --verbose   Print per-check detail"#,
    );

    // 14. command surface (3)
    let commands_section = prose_signal(&help_lower, &["commands:", "subcommands:"])
        && help_lower
            .lines()
            .filter(|l| {
                let t = l.trim_start();
                t.len() > 2 && !t.starts_with('-') && l.starts_with(char::is_whitespace)
            })
            .count()
            >= 2;
    let usage_operand = help_lower.lines().any(|l| {
        let t = l.trim_start();
        t.starts_with("usage") && (t.contains('<') || t.contains("[file") || t.contains("..."))
    });
    push(
        "command-surface",
        "Command surface is discoverable (subcommands or usage operand)",
        "命令面可发现（子命令或用法操作数）",
        3,
        if commands_section || (usage_operand && has_options) {
            3
        } else if has_usage {
            1
        } else {
            0
        },
        format!(
            "commands section: {}, usage operand: {}",
            commands_section, usage_operand
        ),
        format!(
                    "命令段：{}，用法操作数：{}",
                    yn(commands_section),
                    yn(usage_operand)
                ),
        "List subcommands with one-line descriptions in --help, or show the operand in the Usage line.",
        "在 --help 列出带一行说明的子命令，或在 Usage 行写清操作数。",
        r#"Commands:
  status   Show current status
  check    Run checks and report"#,
    );

    // 15. docs discoverability (3): count distinct signal classes.
    // Denial-aware: "no config file is read; environment
    // variables are ignored; there is no man page" used to score
    // full docs-discoverability for the denials themselves.
    let doc_classes = [
        has_examples,
        prose_signal(&help_lower, &["environment", "env var"]),
        prose_signal(&help_lower, &["config file", "~/.config"]),
        prose_signal(
            &help_lower,
            &[
                "http://",
                "https://",
                "man page",
                "--help-all",
                "completion",
            ],
        ),
    ];
    let doc_count = doc_classes.iter().filter(|c| **c).count();
    push(
        "docs-discoverability",
        "Docs are discoverable (examples, env/config, links)",
        "文档可发现（示例、环境/配置、链接）",
        3,
        if doc_count >= 2 {
            3
        } else if doc_count == 1 {
            1
        } else {
            0
        },
        format!(
            "examples: {}, environment: {}, config: {}, external docs: {}",
            doc_classes[0], doc_classes[1], doc_classes[2], doc_classes[3]
        ),
        format!(
            "示例：{}，环境变量：{}，配置：{}，外部文档：{}",
            yn(doc_classes[0]),
            yn(doc_classes[1]),
            yn(doc_classes[2]),
            yn(doc_classes[3])
        ),
        "Add Examples plus environment/config or documentation links to --help.",
        "在 --help 加示例，以及环境变量/配置或文档链接。",
        r#"Environment:
  NO_COLOR   Disable colored output
Docs: https://example.com/my-tool"#,
    );

    // 16. help economy (3): agents pay tokens for every help line.
    let help_chars = help_text.chars().count();
    let help_lines = help_text.lines().count();
    push(
        "help-economy",
        "Help is token-lean (summary, not a manual)",
        "帮助省 token（是摘要，不是手册）",
        3,
        if spawn_failed || help_chars == 0 {
            0
        } else if help_chars <= 4500 && help_lines <= 100 {
            3
        } else if help_chars <= 9000 && help_lines <= 180 {
            2
        } else if help_chars <= 18000 && help_lines <= 350 {
            1
        } else {
            0
        },
        format!(
            "--help is {} chars (~{} tokens), {} lines",
            help_chars,
            help_chars / 4,
            help_lines
        ),
        format!(
                    "--help 共 {} 字符（约 {} token），{} 行",
                    help_chars,
                    help_chars / 4,
                    help_lines
                ),
        "Trim default --help (move detail to subcommand help or --help-all); agents pay tokens for every line.",
        "精简默认 --help（细节下沉到子命令帮助或 --help-all）；每行都烧 agent 的 token。",
        r#"// --help: usage + options + one example (<= ~4.5k chars).
// Depth: `my-tool <command> --help` and the docs site."#,
    );

    let score: u32 = checks.iter().map(|c| c.score).sum();
    Report {
        target: target.to_string(),
        spawn_error: help.spawn_error.clone(),
        score,
        score_v1,
        grade: grade(score),
        checks,
        probes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exclusive_temp_dir_is_fresh_private_and_removed_on_drop() {
        let a = create_exclusive_temp_dir("pipefit-test-excl").unwrap();
        let b = create_exclusive_temp_dir("pipefit-test-excl").unwrap();
        assert_ne!(a.path(), b.path());
        assert!(a.path().is_dir());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(a.path()).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o700);
        }
        let a_path = a.path().to_path_buf();
        std::fs::write(a_path.join("leftover.txt"), "x").unwrap();
        drop(a);
        assert!(!a_path.exists(), "guard must remove the tree on drop");
    }
    #[test]
    fn temp_cleanup_removes_readonly_tree_without_following_symlinks() {
        let guard = create_exclusive_temp_dir("pipefit-test-ro").unwrap();
        let root = guard.path().to_path_buf();
        let sub = root.join("sub");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(sub.join("f.txt"), "x").unwrap();
        // A symlink inside must be unlinked, never followed: the
        // outside target survives cleanup untouched.
        let outside = create_exclusive_temp_dir("pipefit-test-outside").unwrap();
        let target = outside.path().join("keep.txt");
        std::fs::write(&target, "keep").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&target, root.join("link")).unwrap();
        // Read-only file + directory (a host may leave these).
        let mut perms = std::fs::metadata(sub.join("f.txt")).unwrap().permissions();
        perms.set_readonly(true);
        std::fs::set_permissions(sub.join("f.txt"), perms).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&sub, std::fs::Permissions::from_mode(0o500)).unwrap();
        }
        drop(guard);
        assert!(!root.exists(), "read-only tree must still be removed");
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "keep");
    }
    #[test]
    fn sanitize_strips_ansi_and_controls() {
        assert_eq!(sanitize("\u{1b}[31mred\u{1b}[0m\x07"), "red");
        assert_eq!(sanitize("a\tb\nc"), "a\tb\nc");
    }
    #[test]
    fn sanitize_strips_osc_and_other_escapes() {
        // OSC 8 hyperlink (BEL-terminated) and OSC title (ST-terminated)
        // used to leak `]8;;https://…` into the report.
        assert_eq!(
            sanitize("\u{1b}]8;;https://example.com\u{07}link\u{1b}]8;;\u{07}"),
            "link"
        );
        assert_eq!(sanitize("\u{1b}]0;title\u{1b}\\hi"), "hi");
        // Charset select and single-byte escapes; unterminated OSC.
        assert_eq!(sanitize("\u{1b}(B\u{1b}cok"), "ok");
        assert_eq!(sanitize("ok\u{1b}]8;;https://example.com"), "ok");
        // ESC before a newline drops only the ESC.
        assert_eq!(sanitize("a\u{1b}\nb"), "a\nb");
    }
    #[test]
    fn has_ansi_covers_osc_not_just_csi() {
        assert!(has_ansi(b"\x1b[31mred"));
        assert!(has_ansi(b"\x1b]8;;https://example.com\x07link"));
        assert!(has_ansi(b"\x1b]0;title\x07"));
        assert!(!has_ansi(b"plain text\n"));
        assert!(!has_ansi(b"trailing esc\x1b"));
    }
    #[test]
    fn flag_tokens_are_not_prefixes_of_longer_flags() {
        // Lookalikes that used to earn full points by substring.
        assert!(!flag_advertised_in_line("--jsonpath <expr>", "--json"));
        assert!(!flag_advertised_in_line("--batch-size <n>", "--batch"));
        assert!(!flag_advertised_in_line("--yesterday", "--yes"));
        assert!(!flag_advertised_in_line("--forceful", "--force"));
        assert!(!flag_advertised_in_line("---json", "--json"));
        assert!(!flag_advertised_in_line("--json_output", "--json"));
        // Real tokens in their usual help-text surroundings.
        assert!(flag_advertised_in_line("--json", "--json"));
        assert!(flag_advertised_in_line("  --json   json output", "--json"));
        assert!(flag_advertised_in_line("[--json]", "--json"));
        assert!(flag_advertised_in_line("`--json`", "--json"));
        assert!(flag_advertised_in_line("--color=never", "--color"));
        assert!(flag_advertised_in_line("--color=never", "--color=never"));
        assert!(!flag_advertised_in_line(
            "--color=nevermore",
            "--color=never"
        ));
    }

    #[test]
    fn advertised_json_needs_a_real_token_not_a_lookalike() {
        assert_eq!(
            advertised_json_flag("options:\n  --jsonpath <expr>  query json\n"),
            None
        );
        assert_eq!(
            advertised_json_flag("this tool does not support --json output\n"),
            None
        );
        assert_eq!(advertised_json_flag("no --json; plain text only\n"), None);
        assert_eq!(
            advertised_json_flag("usage: demo [--json] <file>\n"),
            Some("--json")
        );
        // Streaming equivalents keep full credit on their own merit.
        assert_eq!(
            advertised_json_flag("  --jsonl   one json object per line\n"),
            Some("--jsonl")
        );
        assert_eq!(
            advertised_json_flag("  --ndjson  newline-delimited json\n"),
            Some("--ndjson")
        );
        // A negated mention does not cancel a real advertisement.
        assert_eq!(
            advertised_json_flag("note: no --json for legacy mode\n  --json  json output\n"),
            Some("--json")
        );
    }

    #[test]
    fn option_lines_reject_lookalike_flags() {
        let help = "options:\n  --batch-size <n>  rows per batch\n  --yesterday  show yesterday\n";
        assert!(!option_line_has(help, &["--batch", "--yes"]));
        let help = "options:\n  --yes  skip confirmation prompts\n";
        assert!(option_line_has(help, &["--yes"]));
        let help = "options:\n  --yes  (unsupported on this platform)\n";
        assert!(!option_line_has(help, &["--yes"]));
    }

    #[test]
    fn does_not_descriptions_are_not_negations() {
        // Describing what a flag suppresses is advertising it, not
        // denying it: a blanket "line contains `does not`" test used
        // to strip these tools of their color/verbosity points.
        let help = "options:\n  --quiet  does not print progress output\n  \
                    --verbose  print extra detail\n  \
                    --no-color  does not emit ansi colors\n  \
                    --yes  does not prompt for confirmation\n  \
                    --force  does not ask before overwriting\n";
        assert!(option_line_has(help, &["--quiet"]));
        assert!(option_line_has(help, &["--no-color"]));
        assert!(option_line_has(help, &["--yes"]));
        assert!(option_line_has(help, &["--force"]));
        assert_eq!(
            advertised_json_flag("  --json  machine-readable output; does not include banners\n"),
            Some("--json")
        );
        // A denial of a different flag on the same line does not
        // cancel the flag the line actually advertises.
        assert!(option_line_has(
            "  --quiet  does not support --json banners\n",
            &["--quiet"]
        ));
        assert_eq!(
            advertised_json_flag("  --quiet  does not support --json banners\n"),
            None
        );
    }

    #[test]
    fn denied_flags_still_do_not_count() {
        for help in [
            "this tool does not support --json output\n",
            "this tool does not support the --json flag\n",
            "no --json; plain text only\n",
            "runs without --json\n",
            "unsupported flags: --json\n",
            "  --json  unsupported on this platform\n",
            "  --json  (not available in the lite build)\n",
            "  --json is not supported\n",
            "  --json output is not supported\n",
            "  --json  no longer supported; use --yaml\n",
        ] {
            assert_eq!(advertised_json_flag(help), None, "help: {:?}", help);
        }
        assert!(!option_line_has(
            "options:\n  --yes is not available on windows\n",
            &["--yes"]
        ));
        // But a later, unrelated "unsupported" is not a denial.
        assert_eq!(
            advertised_json_flag("  --json  output; unsupported values are rejected\n"),
            Some("--json")
        );
    }

    #[test]
    fn denied_json_mentions_earn_no_partial_credit() {
        // The partial-credit scan was a bare substring test, so the
        // denial itself earned the 6 structured-output points.
        for help in [
            "this tool does not support --json output\n",
            "no --json; plain text only\n",
            "json output is not supported\n",
            "no json output; plain text only\n",
            "  --output is not supported\n",
            "  --json  unsupported on this platform\n",
        ] {
            assert!(!mentions_structured_output(help), "help: {:?}", help);
        }
        // Non-denied mentions keep the partial credit, including a
        // lookalike flag and a real mention after a denied one.
        for help in [
            "  --jsonpath <expr>  query json documents\n",
            "output formats include json and yaml\n",
            "  --output <format>  text or yaml\n",
            "note: no --json for legacy mode\n  --json  json output\n",
        ] {
            assert!(mentions_structured_output(help), "help: {:?}", help);
        }
    }

    #[test]
    fn denied_prose_signals_earn_no_points() {
        // The prose signals were bare substring scans, so the
        // denial itself earned the points: full color-control for
        // "NO_COLOR is ignored", the documented-exit-codes points
        // for "exit codes are not documented", and full
        // noninteractive-switch for "no confirmation flag".
        for help in [
            "environment:\n  no_color is ignored; colors always on\n",
            "this tool ignores no_color\n",
            "no_color is not honored\n",
            "does not support no_color\n",
        ] {
            assert!(!prose_signal(help, &["no_color"]), "help: {:?}", help);
        }
        for help in [
            "exit codes are not documented anywhere\n",
            "exit codes: not documented\n",
            "exit code documentation is missing\n",
            "return codes undocumented\n",
        ] {
            assert!(
                !prose_signal(help, &["exit code", "exit status", "return code"]),
                "help: {:?}",
                help
            );
        }
        for help in [
            "there is no confirmation flag; answer prompts interactively\n",
            "no confirmation option is provided\n",
        ] {
            assert!(
                !prose_signal(
                    help,
                    &["never prompts", "does not prompt", "no confirmation"]
                ),
                "help: {:?}",
                help
            );
        }
        // Honest statements keep the points, and a denied mention
        // does not cancel a real one elsewhere in the help.
        assert!(prose_signal(
            "environment:\n  no_color   disable colored output\n",
            &["no_color"]
        ));
        assert!(prose_signal(
            "note: no_color is ignored in legacy mode\n  no_color   disable colors\n",
            &["no_color"]
        ));
        assert!(prose_signal(
            "exit codes:\n  0  ok\n  2  usage error\n",
            &["exit code", "exit status", "return code"]
        ));
        assert!(prose_signal(
            "read-only probing: never prompts for input\n",
            &["never prompts", "does not prompt", "no confirmation"]
        ));
        assert!(prose_signal(
            "runs unattended: no confirmation needed\n",
            &["never prompts", "does not prompt", "no confirmation"]
        ));
        assert!(prose_signal(
            "this tool does not prompt for confirmation\n",
            &["never prompts", "does not prompt", "no confirmation"]
        ));
    }

    #[test]
    fn denied_help_and_docs_signals_earn_no_points() {
        // help-quality and docs-discoverability were bare substring
        // scans: a help denying everything scored full marks on
        // both (4/4 + 3/3) for the denials themselves.
        for (help, phrases) in [
            ("no usage information is provided\n", &["usage"][..]),
            ("usage information is not provided\n", &["usage"][..]),
            ("no options are supported\n", &["option", "flag"][..]),
            ("no examples are provided\n", &["example"][..]),
            ("examples are not documented\n", &["example"][..]),
            (
                "environment variables are ignored\n",
                &["environment", "env var"][..],
            ),
            ("does not read a config file\n", &["config file"][..]),
            ("no config file is read\n", &["config file"][..]),
            ("there is no man page\n", &["man page", "completion"][..]),
            (
                "shell completion is not available\n",
                &["man page", "completion"][..],
            ),
            (
                "no commands: this tool takes no subcommands\n",
                &["commands:"][..],
            ),
        ] {
            assert!(!prose_signal(help, phrases), "help: {:?}", help);
        }
        // Honest statements keep the points.
        assert!(prose_signal("usage: demo [options] <file>\n", &["usage"]));
        assert!(prose_signal(
            "options:\n  --json  json output\n",
            &["option", "flag"]
        ));
        assert!(prose_signal("examples:\n  demo data.txt\n", &["example"]));
        assert!(prose_signal(
            "environment:\n  demo_home  data directory\n",
            &["environment", "env var"]
        ));
        assert!(prose_signal(
            "config file: ~/.config/demo.toml\n",
            &["config file", "~/.config"]
        ));
        assert!(prose_signal(
            "commands:\n  status  show status\n",
            &["commands:"]
        ));
    }

    #[test]
    fn echoing_the_probe_flag_is_not_an_actionable_error() {
        // The probe flag's own name contains "invalid", so a tool
        // that merely echoes it back used to earn full
        // actionable-errors points without saying anything.
        assert!(!error_is_actionable("echoer: --pipefit-invalid-flag-xyz"));
        assert!(!error_is_actionable(
            "error: bad entry in config\n--pipefit-invalid-flag-xyz rejected"
        ));
        // Real explanations still count, including ones that also
        // echo the flag.
        for msg in [
            "error: unknown flag --pipefit-invalid-flag-xyz",
            "unrecognized option '--pipefit-invalid-flag-xyz'",
            "invalid argument: --pipefit-invalid-flag-xyz",
            "unexpected argument '--pipefit-invalid-flag-xyz' found",
            "usage: echoer [options] <file>",
            "try 'echoer --help' for more information",
            "see --help",
        ] {
            assert!(error_is_actionable(msg), "msg: {:?}", msg);
        }
    }

    #[test]
    fn semver_must_be_a_whole_dotted_token() {
        assert_eq!(find_semver("my-tool 1.2.3").as_deref(), Some("1.2.3"));
        assert_eq!(find_semver("v0.2.10 (stable)").as_deref(), Some("0.2.10"));
        assert_eq!(find_semver("1.2.3-beta.1").as_deref(), Some("1.2.3"));
        // Four-part sequences used to return their first three parts,
        // so a --version printing only an IP / build stamp scored
        // the parseable-version points.
        assert_eq!(find_semver("listening on 192.168.1.1"), None);
        assert_eq!(find_semver("build 1.2.3.4"), None);
        assert_eq!(
            find_semver("host 10.0.0.1, version 2.0.1").as_deref(),
            Some("2.0.1")
        );
        assert_eq!(find_semver("no version here"), None);
    }
    #[test]
    fn taskkill_args_kill_the_whole_tree() {
        // /T is the point: without it Windows timeouts killed only
        // the leader and left grandchildren running (issue #14).
        assert_eq!(taskkill_args(1234), ["/PID", "1234", "/T", "/F"]);
    }
    #[test]
    fn windows_bare_name_resolves_npm_cmd_shim() {
        // npm installs claude.cmd, never claude.exe; std alone
        // reports the bare name not found (issue #14).
        let files = ["C:\\npm\\claude.cmd", "C:\\npm\\claude.ps1"];
        let is_file = |c: &str| files.contains(&c);
        assert_eq!(
            resolve_windows_program(
                "claude",
                Some("C:\\Windows;C:\\npm"),
                Some(".COM;.EXE;.BAT;.CMD;.PS1"),
                &is_file,
            )
            .as_deref(),
            Some("C:\\npm\\claude.cmd")
        );
        // PATHEXT order wins inside a directory; PATH order wins
        // across directories.
        let files = ["C:\\a\\tool.cmd", "C:\\b\\tool.exe", "C:\\a\\tool.exe"];
        let is_file = |c: &str| files.contains(&c);
        assert_eq!(
            resolve_windows_program("tool", Some("C:\\a;C:\\b"), Some(".EXE;.CMD"), &is_file,)
                .as_deref(),
            Some("C:\\a\\tool.exe")
        );
        // No PATHEXT in the environment: Windows default applies.
        let files = ["C:\\npm\\npx.cmd"];
        let is_file = |c: &str| files.contains(&c);
        assert_eq!(
            resolve_windows_program("npx", Some("C:\\npm\\"), None, &is_file).as_deref(),
            Some("C:\\npm\\npx.cmd")
        );
    }
    #[test]
    fn windows_resolution_never_searches_cwd_or_relative_path() {
        // A shim planted in the workspace (empty/relative PATH
        // entry, i.e. the current directory) must not run in
        // place of the real host.
        let is_file = |_: &str| true;
        for path in ["", ".", "relative\\bin", ";.\\bin"] {
            assert_eq!(
                resolve_windows_program("claude", Some(path), None, &is_file),
                None,
                "path {path:?} must not resolve"
            );
        }
        // Explicit paths and names already carrying an extension
        // pass through untouched; a .ps1-only install does not
        // resolve to something std cannot launch.
        for program in ["C:\\npm\\claude.cmd", "claude.cmd", "my.tool", ""] {
            assert_eq!(
                resolve_windows_program(program, Some("C:\\npm"), None, &is_file,),
                None,
                "program {program:?} must pass through"
            );
        }
        let ps1_only = |c: &str| c.ends_with(".ps1");
        assert_eq!(
            resolve_windows_program("claude", Some("C:\\npm"), Some(".PS1"), &ps1_only,),
            None
        );
        assert_eq!(
            resolve_windows_program("claude", None, None, &is_file),
            None
        );
    }
    #[test]
    fn grades() {
        assert_eq!(grade(100), "A");
        assert_eq!(grade(89), "B");
        assert_eq!(grade(60), "C");
        assert_eq!(grade(40), "D");
        assert_eq!(grade(39), "F");
    }
    /// Known limitation, pinned as bounded behavior: a grandchild that
    /// calls setsid escapes the child's process group, so kill_tree
    /// cannot reap it. What must hold is that pipefit itself never
    /// hangs on it — neither when the direct child exits leaving the
    /// setsid grandchild holding the pipes, nor when the child hangs
    /// past the timeout. The orphan is left to exit on its own (the
    /// reader threads stay blocked on its pipe until then, but process
    /// exit does not wait for them).
    #[cfg(unix)]
    #[test]
    fn setsid_grandchild_cannot_hang_probe() {
        if !std::path::Path::new("/usr/bin/setsid").exists()
            && !std::path::Path::new("/bin/setsid").exists()
        {
            return; // no setsid on this system; nothing to pin
        }
        // Child exits immediately; setsid grandchild (sleep 10) keeps
        // stdout/stderr open. Bounded by the collect deadline + grace
        // (~600ms), not by the grandchild's lifetime.
        let start = Instant::now();
        let run = run_probe_timeout(
            "sh",
            &["-c", "setsid sleep 10 & echo ready"],
            Duration::from_secs(2),
        );
        assert!(
            start.elapsed() < Duration::from_secs(4),
            "probe hung on setsid grandchild: {:?}",
            start.elapsed()
        );
        assert!(!run.timed_out);
        assert_eq!(run.exit_code, Some(0));
        assert!(run.combined_text().contains("ready"));
        // Child hangs past the timeout with a setsid grandchild alive:
        // timeout + kill + bounded collect, still far under sleep 10.
        let start = Instant::now();
        let run = run_probe_timeout(
            "sh",
            &["-c", "setsid sleep 10 & sleep 10"],
            Duration::from_millis(500),
        );
        assert!(
            start.elapsed() < Duration::from_secs(4),
            "timed-out probe hung on setsid grandchild: {:?}",
            start.elapsed()
        );
        assert!(run.timed_out);
    }

    #[test]
    fn denied_prompt_mentions_are_not_prompt_like() {
        // Documenting the absence of a prompt used to lose
        // headless points for the denial itself.
        assert!(!prompt_like("never asks are you sure; runs unattended"));
        assert!(!prompt_like("no [y/n] prompt is ever shown"));
        assert!(!prompt_like("does not prompt (y/n) in scripts"));
        assert!(!prompt_like("[y/n] prompts are never shown"));
        // Real prompts still count, including after a denial of
        // something else, and a denied mention does not cancel one.
        assert!(prompt_like("delete file? [y/n]"));
        assert!(prompt_like("are you sure you want to continue?"));
        assert!(prompt_like("press enter to continue"));
        assert!(prompt_like("answer no to continue [y/n]"));
        assert!(prompt_like("no color output.\ndelete? (y/n)"));
        assert!(prompt_like(
            "never prompts in ci; interactively it asks are you sure"
        ));
    }

    #[test]
    fn denied_option_line_is_not_an_options_list() {
        assert!(!line_lists_advertised_option("  --json is not supported"));
        assert!(!line_lists_advertised_option("  --yes (unsupported)"));
        assert!(line_lists_advertised_option(
            "  --json   machine-readable output"
        ));
        assert!(line_lists_advertised_option(
            "  --json is not supported, use --format instead"
        ));
        assert!(!line_lists_advertised_option("options are listed below"));
    }

    #[test]
    fn weights_sum_to_100() {
        // Probe a command that certainly exists in the test environment.
        let report = probe_cli("ls");
        let max: u32 = report.checks.iter().map(|c| c.max).sum();
        assert_eq!(max, 100);
        assert!(report.score <= 100);
    }
}
