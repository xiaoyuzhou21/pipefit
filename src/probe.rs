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

/// Kill the child's whole process group (Unix) so grandchildren that
/// inherited our pipes cannot keep pipefit hanging. std has no signal
/// API and we forbid unsafe, so we invoke /bin/kill with an argv array
/// (never a shell). Falls back to killing just the child.
fn kill_tree(child: &mut Child) {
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
    let _ = child.kill();
}

pub fn run_probe_timeout(program: &str, args: &[&str], timeout: Duration) -> ProbeRun {
    let start = Instant::now();
    // Isolated scratch cwd: a probed tool must not read/write the caller's
    // working directory just because we asked for --help. The name mixes
    // pid + time so it is not trivially pre-plantable, and we remove it.
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let scratch =
        std::env::temp_dir().join(format!("pipefit-probe-{}-{}", std::process::id(), nanos));
    let _ = std::fs::create_dir_all(&scratch);
    let mut cmd = Command::new(program);
    cmd.args(args)
        .current_dir(&scratch)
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
            let _ = std::fs::remove_dir_all(&scratch);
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
    let _ = std::fs::remove_dir_all(&scratch);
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
    pub fn as_str(&self) -> &'static str {
        match self {
            Status::Pass => "pass",
            Status::Partial => "partial",
            Status::Fail => "fail",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Check {
    pub id: &'static str,
    pub name: &'static str,
    pub max: u32,
    pub score: u32,
    pub status: Status,
    pub detail: String,
    pub fix: &'static str,
}

#[derive(Debug, Clone)]
pub struct Report {
    pub target: String,
    pub spawn_error: Option<String>,
    pub score: u32,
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
    bytes.windows(2).any(|w| w[0] == 0x1b && w[1] == b'[')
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
            // Skip CSI sequence: ESC [ ... final byte 0x40..=0x7e
            let mut peek = chars.clone();
            if peek.next() == Some('[') {
                chars = peek;
                for c2 in chars.by_ref() {
                    if ('\u{40}'..='\u{7e}').contains(&c2) {
                        break;
                    }
                }
                continue;
            }
            continue;
        }
        if c == '\n' || c == '\t' || !c.is_control() {
            out.push(c);
        }
    }
    out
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
    let invalid = run(&["--pipefit-invalid-flag-xyz"], &mut all_probes);
    let probes = all_probes;
    let spawn_failed = help.spawn_error.is_some();

    let help_text = help.combined_text();
    let help_lower = help_text.to_lowercase();
    let version_text = version.combined_text();
    let invalid_text = invalid.combined_text();
    let invalid_lower = invalid_text.to_lowercase();

    let mut checks: Vec<Check> = Vec::new();
    let mut push = |id, name, max, score, detail: String, fix| {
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
            max,
            score,
            status,
            detail,
            fix,
        });
    };

    // 1. help availability (15)
    let help_ok = help.succeeded() && help_text.trim().len() >= 40;
    let help_partial = help_text.trim().len() >= 40;
    push(
        "help",
        "Help is available (--help exits 0 with real content)",
        15,
        if help_ok {
            15
        } else if help_partial {
            7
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
        "Support --help/-h, print usage to stdout, exit 0.",
    );

    // 2. help quality (5)
    let has_usage = help_lower.contains("usage");
    let has_options =
        help_lower.contains("option") || help_lower.contains("flag") || help_lower.contains("--");
    let has_examples = help_lower.contains("example");
    let quality = (has_usage as u32) * 2 + (has_options as u32) * 2 + (has_examples as u32);
    push(
        "help-quality",
        "Help documents usage, options and examples",
        5,
        quality.min(5),
        format!(
            "usage section: {}, options listed: {}, examples: {}",
            has_usage, has_options, has_examples
        ),
        "Include a Usage line, an options list and at least one example in --help.",
    );

    // 3. version (10)
    let version_ok = version.succeeded() && contains_digit(&version_text);
    push(
        "version",
        "Version is machine-checkable (--version exits 0 with a number)",
        10,
        if version_ok {
            10
        } else if contains_digit(&version_text) {
            4
        } else {
            0
        },
        format!(
            "`{} {}` exit={:?}, output: {}",
            target,
            version.args.join(" "),
            version.exit_code,
            sanitize(version_text.trim())
                .chars()
                .take(80)
                .collect::<String>()
        ),
        "Support --version/-V printing e.g. `name 1.2.3` to stdout, exit 0.",
    );

    // 4. structured output (15) — judged from help advertising, we never
    //    execute a bare --json against an unknown tool.
    let advertises_json = help_lower.contains("--json");
    let mentions_structured = help_lower.contains("json") || help_lower.contains("--output");
    push(
        "structured-output",
        "Structured output is offered (--json or equivalent, per --help)",
        15,
        if advertises_json {
            15
        } else if mentions_structured {
            7
        } else {
            0
        },
        if advertises_json {
            "--help advertises --json".to_string()
        } else if mentions_structured {
            "--help mentions structured output but no --json flag".to_string()
        } else {
            "no --json / structured output mentioned in --help".to_string()
        },
        "Add --json (or --output json) so agents parse data, not prose. Keep stdout pure JSON in that mode.",
    );

    // 5. exit-code semantics (15)
    let invalid_rejected = !invalid.timed_out
        && invalid.spawn_error.is_none()
        && matches!(invalid.exit_code, Some(c) if c != 0);
    push(
        "exit-codes",
        "Invalid usage fails loudly (non-zero exit, no silent success)",
        15,
        if invalid_rejected { 15 } else { 0 },
        format!(
            "`{} --pipefit-invalid-flag-xyz` exit={:?}{}",
            target,
            invalid.exit_code,
            if invalid.timed_out {
                " (timed out)"
            } else if invalid.exit_code == Some(0) {
                " — silent success: agents cannot detect failure"
            } else {
                ""
            }
        ),
        "Exit non-zero (2 for usage errors) on unknown flags; never exit 0 after an error.",
    );

    // 6. actionable errors (10)
    let actionable = invalid_lower.contains("unknown")
        || invalid_lower.contains("invalid")
        || invalid_lower.contains("unrecognized")
        || invalid_lower.contains("unexpected")
        || invalid_lower.contains("usage")
        || invalid_lower.contains("try")
        || invalid_lower.contains("--help");
    push(
        "actionable-errors",
        "Error messages tell the caller what to do next",
        10,
        if actionable && invalid_rejected {
            10
        } else if !invalid_text.trim().is_empty() {
            4
        } else {
            0
        },
        format!(
            "invalid-flag output: {}",
            sanitize(invalid_text.trim())
                .chars()
                .take(120)
                .collect::<String>()
        ),
        "On error, name the problem and point to --help, e.g. `error: unknown flag --x. Try --help.`",
    );

    // 7. ANSI pollution (10)
    let ansi = has_ansi(&help.stdout)
        || has_ansi(&help.stderr)
        || has_ansi(&version.stdout)
        || has_ansi(&invalid.stdout)
        || has_ansi(&invalid.stderr);
    push(
        "no-ansi",
        "No ANSI color/escape codes when stdout is not a TTY",
        10,
        if ansi || spawn_failed { 0 } else { 10 },
        if ansi {
            "escape sequences found in piped output".to_string()
        } else {
            "piped output is clean plain text".to_string()
        },
        "Disable colors when not a TTY; honor NO_COLOR and --no-color.",
    );

    // 8. headless / no interactive trap (10)
    let any_timeout = probes.iter().any(|p| p.timed_out);
    let prompt_like = ["[y/n]", "(y/n)", "press enter", "are you sure"]
        .iter()
        .any(|p| help_lower.contains(p) || invalid_lower.contains(p));
    push(
        "headless",
        "Headless-safe: probes finish with stdin closed, no prompts",
        10,
        if any_timeout || spawn_failed {
            0
        } else if prompt_like {
            5
        } else {
            10
        },
        if any_timeout {
            "a probe hung past the timeout with stdin closed".to_string()
        } else if prompt_like {
            "prompt-like text detected in probe output".to_string()
        } else {
            "all probes completed headlessly".to_string()
        },
        "Never prompt when stdin/stdout is not a TTY; provide --yes/--force flags instead.",
    );

    // 9. stdout/stderr hygiene (5)
    let help_on_stdout = !help.stdout.is_empty();
    let error_on_stderr = !invalid.stderr.is_empty();
    push(
        "stream-hygiene",
        "Help goes to stdout, errors go to stderr",
        5,
        (help_on_stdout as u32) * 3 + (error_on_stderr as u32) * 2,
        format!(
            "help on stdout: {}, error on stderr: {}",
            help_on_stdout, error_on_stderr
        ),
        "Print --help/--version/results to stdout; diagnostics and errors to stderr.",
    );

    // 10. speed (5)
    let help_ms = help.elapsed_ms;
    push(
        "speed",
        "Starts fast (--help under 1s)",
        5,
        if spawn_failed {
            0
        } else if help_ms < 1000 {
            5
        } else if help_ms < 3000 {
            2
        } else {
            0
        },
        format!("--help took {} ms", help_ms),
        "Keep startup lean; agents call CLIs in loops.",
    );

    let score: u32 = checks.iter().map(|c| c.score).sum();
    Report {
        target: target.to_string(),
        spawn_error: help.spawn_error.clone(),
        score,
        grade: grade(score),
        checks,
        probes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sanitize_strips_ansi_and_controls() {
        assert_eq!(sanitize("\u{1b}[31mred\u{1b}[0m\x07"), "red");
        assert_eq!(sanitize("a\tb\nc"), "a\tb\nc");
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
    fn weights_sum_to_100() {
        // Probe a command that certainly exists in the test environment.
        let report = probe_cli("ls");
        let max: u32 = report.checks.iter().map(|c| c.max).sum();
        assert_eq!(max, 100);
        assert!(report.score <= 100);
    }
}
