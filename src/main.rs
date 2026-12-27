//! pipefit — Is your CLI agent-friendly? Find out in 10 seconds.
//!
//! Exit codes: 0 = ok / gate passed, 1 = check failed / gate not met,
//! 2 = usage error. Errors go to stderr; results go to stdout.

#![forbid(unsafe_code)]

mod json;
mod mcp;
mod probe;
mod sha256;
mod skill;
mod zipstore;

use probe::{grade, probe_cli, sanitize, Report, Status, RULESET};
use skill::{pack_skill, validate_skill, verify_pack, Severity};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// outln! that treats a closed pipe as a clean exit instead of a
/// panic — `pipefit probe git | head` must not crash (agents pipe
/// output constantly).
macro_rules! outln {
    () => { outln!("") };
    ($($arg:tt)*) => {{
        use std::io::Write as _;
        let mut stdout = std::io::stdout().lock();
        if writeln!(stdout, $($arg)*).is_err() {
            std::process::exit(0);
        }
    }};
}
macro_rules! out {
    ($($arg:tt)*) => {{
        use std::io::Write as _;
        let mut stdout = std::io::stdout().lock();
        if write!(stdout, $($arg)*).is_err() {
            std::process::exit(0);
        }
    }};
}

const HELP: &str = "pipefit — Is your CLI agent-friendly? Find out in 10 seconds.
Read-only probing: never prompts for input, never phones home.

Usage: pipefit <command> [OPTIONS] [args]

Commands:
  probe <cli>...      Score one or more CLIs 0-100 (leaderboard if many)
  badge <cli>         Emit an SVG score badge (or shields endpoint JSON)
  mcp                 Serve probe/skill tools over MCP (stdio JSON-RPC)
  skill validate <dir>  Lint a skill folder (SKILL.md + references)
  skill pack <dir>      Pack a skill deterministically (SHA-256 manifest)
  skill verify <zip>    Verify a packed skill against its manifest

Options:
  --json              Machine-readable JSON report on stdout
  --fail-under <n>    CI gate: exit 1 if any score is below n
  --file <list>       Read targets from a file, one per line (# comments)
  --baseline <file>   Compare against a previous --json report (diff)
  --fail-on-regression  With --baseline: exit 1 if the score dropped
  --fix               Print copy-pasteable fix snippets for lost points
  --lang <en|zh>      Report language (default en)
  --ruleset <v1|v2>   Scoring rubric version (default v2)
  --badge <file.svg>  Also write an SVG badge (probe, single target)
  --endpoint <file>   Write shields.io endpoint JSON (badge/probe)
  --out <file>        Output file for badge/pack
  --quiet             Only print the score line
  --verbose           Print per-check detail (default report)
  --no-color          Disable colored output (output is always plain)
  -h, --help          Show this help
  -V, --version       Show version

Only safe probes run (--help/-h, --version/-V, one invalid flag),
each with a 3s timeout, closed stdin, capped output.

Examples:
  pipefit probe git
  pipefit probe git curl ls --json
  pipefit probe ./my-cli --fail-under 80 --fix --lang zh
  pipefit probe ./my-cli --baseline last.json --fail-on-regression
  pipefit badge ./my-cli --out badge.svg
  pipefit skill pack ./my-skill --out my-skill.zip

Environment:
  NO_COLOR   Accepted; output is always plain text, never colored

Exit codes:
  0  ok / gate passed
  1  check or gate failed (score below --fail-under, regression, ...)
  2  usage error, or target could not be started

Docs: https://github.com/xiaoyuzhou21/pipefit
";

fn json_escape(s: &str) -> String {
    json::escape(s)
}

/// Score diff against a previous `--json` report (`--baseline`).
/// Computed before anything is printed so `--json --baseline`
/// stdout stays one parseable JSON document: the diff is embedded
/// as a `baseline` object instead of trailing plain text.
struct BaselineDiff {
    base_score: i64,
    score: u32,
    delta: i64,
    /// (check id, baseline score, current score), changed checks only.
    check_changes: Vec<(&'static str, i64, u32)>,
}

impl BaselineDiff {
    fn regressed(&self) -> bool {
        self.delta < 0
    }
    fn to_json(&self) -> String {
        let changes: Vec<String> = self
            .check_changes
            .iter()
            .map(|(id, old, new)| {
                format!(
                    "{{\"id\": \"{}\", \"baseline\": {}, \"score\": {}, \"delta\": {}}}",
                    id,
                    old,
                    new,
                    *new as i64 - old
                )
            })
            .collect();
        format!(
            "{{\"score\": {}, \"delta\": {}, \"regressed\": {}, \"check_changes\": [{}]}}",
            self.base_score,
            self.delta,
            self.regressed(),
            changes.join(", ")
        )
    }
}

fn report_json(report: &Report) -> String {
    report_json_with_baseline(report, None)
}

fn report_json_with_baseline(report: &Report, baseline: Option<&BaselineDiff>) -> String {
    let mut s = String::new();
    s.push_str("{\n");
    s.push_str(&format!(
        "  \"tool\": \"pipefit\",\n  \"version\": \"{}\",\n  \"ruleset\": {},\n  \"target\": \"{}\",\n  \"spawn_error\": {},\n  \"score\": {},\n  \"score_v1\": {},\n  \"grade\": \"{}\",\n  \"checks\": [\n",
        VERSION,
        RULESET,
        json_escape(&report.target),
        report
            .spawn_error
            .as_ref()
            .map(|e| format!("\"{}\"", json_escape(e)))
            .unwrap_or_else(|| "null".to_string()),
        report.score,
        report.score_v1,
        report.grade
    ));
    for (i, c) in report.checks.iter().enumerate() {
        s.push_str(&format!(
            "    {{\"id\": \"{}\", \"name\": \"{}\", \"score\": {}, \"max\": {}, \"status\": \"{}\", \"detail\": \"{}\", \"fix\": \"{}\", \"fix_en\": \"{}\", \"fix_zh\": \"{}\", \"snippet\": \"{}\"}}{}\n",
            c.id,
            json_escape(c.name),
            c.score,
            c.max,
            c.status.as_str(),
            json_escape(&sanitize(&c.detail)),
            json_escape(c.fix),
            json_escape(c.fix),
            json_escape(c.fix_zh),
            json_escape(c.snippet),
            if i + 1 == report.checks.len() { "" } else { "," }
        ));
    }
    s.push_str("  ],\n  \"probes\": [\n");
    for (i, p) in report.probes.iter().enumerate() {
        s.push_str(&format!(
            "    {{\"args\": [{}], \"exit_code\": {}, \"elapsed_ms\": {}, \"timed_out\": {}, \"stdout_truncated\": {}, \"stderr_truncated\": {}}}{}\n",
            p.args
                .iter()
                .map(|a| format!("\"{}\"", json_escape(a)))
                .collect::<Vec<_>>()
                .join(", "),
            p.exit_code
                .map(|c| c.to_string())
                .unwrap_or_else(|| "null".to_string()),
            p.elapsed_ms,
            p.timed_out,
            p.stdout_truncated,
            p.stderr_truncated,
            if i + 1 == report.probes.len() { "" } else { "," }
        ));
    }
    s.push_str("  ]");
    if let Some(baseline) = baseline {
        s.push_str(&format!(",\n  \"baseline\": {}", baseline.to_json()));
    }
    s.push_str("\n}\n");
    s
}

#[derive(Clone, Copy, PartialEq)]
enum Lang {
    En,
    Zh,
}

fn print_report(report: &Report, lang: Lang, show_fix: bool, quiet: bool, ruleset_v1: bool) {
    let (score, ruleset) = if ruleset_v1 {
        (report.score_v1, 1)
    } else {
        (report.score, RULESET)
    };
    match lang {
        Lang::En => outln!(
            "pipefit probe: {}  ->  {}/100  (grade {}, ruleset v{}; v1 score {})",
            report.target,
            score,
            grade(score),
            ruleset,
            report.score_v1
        ),
        Lang::Zh => outln!(
            "pipefit 体检: {}  ->  {}/100  (等级 {}, 评分口径 v{}; v1 分数 {})",
            report.target,
            score,
            grade(score),
            ruleset,
            report.score_v1
        ),
    }
    if quiet {
        return;
    }
    outln!();
    for c in &report.checks {
        let mark = match c.status {
            Status::Pass => "PASS",
            Status::Partial => "PART",
            Status::Fail => "FAIL",
        };
        outln!("[{}] {:>3}/{:<3} {}", mark, c.score, c.max, c.name);
        outln!("       {}", sanitize(&c.detail));
        if c.status != Status::Pass {
            match lang {
                Lang::En => outln!("       fix: {}", c.fix),
                Lang::Zh => outln!("       修复: {}", c.fix_zh),
            }
            if show_fix {
                for line in c.snippet.lines() {
                    outln!("       | {}", line);
                }
            }
        }
    }
}

fn badge_endpoint_json(report: &Report, score: u32) -> String {
    // shields.io endpoint schema: https://shields.io/badges/endpoint-badge
    let color = match score {
        90..=100 => "brightgreen",
        75..=89 => "green",
        60..=74 => "yellow",
        40..=59 => "orange",
        _ => "red",
    };
    if report.spawn_error.is_some() {
        return "{\"schemaVersion\":1,\"label\":\"agent-friendly\",\"message\":\"error\",\"color\":\"red\",\"isError\":true,\"cacheSeconds\":300}\n".to_string();
    }
    format!(
        "{{\"schemaVersion\":1,\"label\":\"agent-friendly\",\"message\":\"{}/100 {}\",\"color\":\"{}\",\"cacheSeconds\":3600}}\n",
        score, grade(score), color
    )
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn badge_svg(score: u32) -> String {
    let color = match score {
        90..=100 => "#4c1",
        75..=89 => "#97ca00",
        60..=74 => "#dfb317",
        40..=59 => "#fe7d37",
        _ => "#e05d44",
    };
    let label = "agent-friendly";
    let value = format!("{}/100 {}", score, grade(score));
    // Rough text widths (Verdana 11px ≈ 6.5px/char) — good enough for a badge.
    let label_w = (label.len() as u32 * 7) + 12;
    let value_w = (value.len() as u32 * 7) + 12;
    let total = label_w + value_w;
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{total}\" height=\"20\" role=\"img\" aria-label=\"{label}: {value}\">\n\
         <title>{label}: {value}</title>\n\
         <rect width=\"{label_w}\" height=\"20\" fill=\"#555\"/>\n\
         <rect x=\"{label_w}\" width=\"{value_w}\" height=\"20\" fill=\"{color}\"/>\n\
         <g fill=\"#fff\" font-family=\"Verdana,Geneva,sans-serif\" font-size=\"11\">\n\
         <text x=\"{lx}\" y=\"14\" text-anchor=\"middle\">{label}</text>\n\
         <text x=\"{vx}\" y=\"14\" text-anchor=\"middle\">{value}</text>\n\
         </g>\n</svg>\n",
        total = total,
        label = xml_escape(label),
        value = xml_escape(&value),
        label_w = label_w,
        value_w = value_w,
        color = color,
        lx = label_w / 2,
        vx = label_w + value_w / 2,
    )
}

struct Opts {
    positional: Vec<String>,
    files: Vec<PathBuf>,
    json: bool,
    fail_under: Option<u32>,
    badge: Option<PathBuf>,
    endpoint: Option<PathBuf>,
    out: Option<PathBuf>,
    baseline: Option<PathBuf>,
    fail_on_regression: bool,
    fix: bool,
    lang: Lang,
    ruleset_v1: bool,
    quiet: bool,
    help: bool,
    seen: Vec<&'static str>,
}

/// Value for an option given either inline (`--lang=zh`) or as the
/// next argument (`--lang zh`). An empty inline value is a usage
/// error, not an empty filename. A flag-like next argument is never
/// swallowed as the value: `--badge --json` used to write the badge
/// to a file literally named `--json` and exit 0, so the caller
/// believed JSON mode had run. The `--flag=<value>` form remains
/// the escape hatch for a value that really starts with `-`
/// (a lone `-` still counts as a value, e.g. `--file -` for stdin).
fn take_value(
    args: &[String],
    i: &mut usize,
    inline: Option<&str>,
    flag: &str,
) -> Result<String, String> {
    match inline {
        Some("") => Err(format!("{} needs a value", flag)),
        Some(v) => Ok(v.to_string()),
        None => {
            *i += 1;
            let v = args
                .get(*i)
                .ok_or_else(|| format!("{} needs a value", flag))?;
            if v.len() > 1 && v.starts_with('-') {
                return Err(format!(
                    "{} needs a value, got `{}` (use {}=<value> if that is really the value)",
                    flag, v, flag
                ));
            }
            Ok(v.clone())
        }
    }
}

fn parse_opts(args: &[String]) -> Result<Opts, String> {
    let mut opts = Opts {
        positional: Vec::new(),
        files: Vec::new(),
        json: false,
        fail_under: None,
        badge: None,
        endpoint: None,
        out: None,
        baseline: None,
        fail_on_regression: false,
        fix: false,
        lang: Lang::En,
        ruleset_v1: false,
        quiet: false,
        help: false,
        seen: Vec::new(),
    };
    let mut i = 0;
    let mut positional_only = false;
    while i < args.len() {
        if positional_only {
            opts.positional.push(args[i].clone());
            i += 1;
            continue;
        }
        // Agents and CI scripts write both `--flag value` and
        // `--flag=value`; accept both for every value option.
        // The one short value option also takes the attached form
        // (`-oFILE`, `-o=FILE`) every other CLI accepts.
        let (name, inline) = if let Some(rest) = args[i].strip_prefix("-o") {
            if rest.is_empty() {
                ("-o", None)
            } else {
                ("-o", Some(rest.strip_prefix('=').unwrap_or(rest)))
            }
        } else {
            match args[i].split_once('=') {
                Some((n, v)) if n.starts_with("--") => (n, Some(v)),
                _ => (args[i].as_str(), None),
            }
        };
        // Boolean switches take no value: `--json=true` is a usage
        // error with a pointer, never silently ignored.
        let no_value = |flag: &str| -> Result<(), String> {
            match inline {
                Some(_) => Err(format!("{} does not take a value", flag)),
                None => Ok(()),
            }
        };
        // Remember every option actually given so each command can
        // reject options it would otherwise silently ignore.
        let canonical: Option<&'static str> = match name {
            "-h" | "--help" => Some("--help"),
            "--file" => Some("--file"),
            "--json" => Some("--json"),
            "--fix" => Some("--fix"),
            "--fail-on-regression" => Some("--fail-on-regression"),
            "--quiet" => Some("--quiet"),
            "--verbose" => Some("--verbose"),
            "--no-color" => Some("--no-color"),
            "--fail-under" => Some("--fail-under"),
            "--badge" => Some("--badge"),
            "--endpoint" => Some("--endpoint"),
            "--baseline" => Some("--baseline"),
            "--lang" => Some("--lang"),
            "--ruleset" => Some("--ruleset"),
            "--out" | "-o" => Some("--out"),
            _ => None,
        };
        if let Some(c) = canonical {
            if !opts.seen.contains(&c) {
                opts.seen.push(c);
            }
        }
        match name {
            "--" => positional_only = true,
            "-h" | "--help" => {
                no_value("--help")?;
                opts.help = true;
            }
            "--file" => {
                let v = take_value(args, &mut i, inline, "--file")?;
                opts.files.push(PathBuf::from(v));
            }
            "--json" => {
                no_value("--json")?;
                opts.json = true;
            }
            "--fix" => {
                no_value("--fix")?;
                opts.fix = true;
            }
            "--fail-on-regression" => {
                no_value("--fail-on-regression")?;
                opts.fail_on_regression = true;
            }
            "--quiet" => {
                no_value("--quiet")?;
                opts.quiet = true;
            }
            "--verbose" => {
                no_value("--verbose")?;
                opts.quiet = false;
            }
            "--no-color" => no_value("--no-color")?,
            "--fail-under" => {
                let v = take_value(args, &mut i, inline, "--fail-under")?;
                opts.fail_under = Some(
                    v.parse::<u32>()
                        .map_err(|_| format!("--fail-under must be 0-100, got `{}`", v))?,
                );
                if opts.fail_under.unwrap() > 100 {
                    return Err("--fail-under must be 0-100".to_string());
                }
            }
            "--badge" => {
                let v = take_value(args, &mut i, inline, "--badge")?;
                opts.badge = Some(PathBuf::from(v));
            }
            "--endpoint" => {
                let v = take_value(args, &mut i, inline, "--endpoint")?;
                opts.endpoint = Some(PathBuf::from(v));
            }
            "--baseline" => {
                let v = take_value(args, &mut i, inline, "--baseline")?;
                opts.baseline = Some(PathBuf::from(v));
            }
            "--lang" => {
                let v = take_value(args, &mut i, inline, "--lang")?;
                match v.as_str() {
                    "en" => opts.lang = Lang::En,
                    "zh" | "zh-CN" => opts.lang = Lang::Zh,
                    _ => return Err("--lang must be en or zh".to_string()),
                }
            }
            "--ruleset" => {
                let v = take_value(args, &mut i, inline, "--ruleset")?;
                match v.as_str() {
                    "v2" | "2" => opts.ruleset_v1 = false,
                    "v1" | "1" => opts.ruleset_v1 = true,
                    _ => return Err("--ruleset must be v1 or v2".to_string()),
                }
            }
            "--out" | "-o" => {
                let v = take_value(args, &mut i, inline, "--out")?;
                opts.out = Some(PathBuf::from(v));
            }
            other if other.starts_with("--") => {
                return Err(format!("unknown flag `{}`. Try --help.", other));
            }
            // An unknown short flag is a usage error too, not a
            // probe target: `probe -x` used to score a nonexistent
            // command named `-x` instead of naming the typo. A
            // target that really starts with `-` goes after `--`.
            other if other.len() > 1 && other.starts_with('-') => {
                return Err(format!(
                    "unknown flag `{}`. Try --help (use `--` before a target that starts with `-`).",
                    other
                ));
            }
            other => opts.positional.push(other.to_string()),
        }
        i += 1;
    }
    Ok(opts)
}

/// Files saved by Windows editors often start with a UTF-8 BOM;
/// it is not part of the content (`\u{feff}ls` is not a command,
/// `\u{feff}{...}` is not invalid JSON).
fn strip_bom(text: &str) -> &str {
    text.strip_prefix('\u{feff}').unwrap_or(text)
}

fn usage_error(msg: &str) -> ExitCode {
    eprintln!("error: {}", msg);
    eprintln!("Try `pipefit --help`.");
    ExitCode::from(2)
}

/// An option the command does not implement must be a usage error,
/// never silently ignored — an agent that passed `--fail-under` to
/// `badge` must not believe a gate ran.
fn reject_unsupported(opts: &Opts, cmd: &str, allowed: &[&str]) -> Result<(), String> {
    for flag in &opts.seen {
        if !allowed.contains(flag) {
            return Err(format!("{} does not support {}", cmd, flag));
        }
    }
    Ok(())
}

fn effective_score(report: &Report, ruleset_v1: bool) -> u32 {
    if ruleset_v1 {
        report.score_v1
    } else {
        report.score
    }
}

/// Compare against a previous --json report. Pure computation:
/// callers decide whether to embed the diff in JSON or print it.
fn compute_baseline_diff(
    report: &Report,
    baseline_path: &Path,
    ruleset_v1: bool,
) -> Result<BaselineDiff, String> {
    let text = std::fs::read_to_string(baseline_path)
        .map_err(|e| format!("cannot read baseline {}: {}", baseline_path.display(), e))?;
    let base = json::parse(strip_bom(&text)).map_err(|e| {
        format!(
            "baseline {} is not valid JSON: {}",
            baseline_path.display(),
            e
        )
    })?;
    // Accept a single report or a batch report (results[]); for the
    // latter pick the entry for this target (else the first).
    let base = if base.get("score").is_some() {
        base
    } else if let Some(results) = base.get("results").and_then(json::Json::as_arr) {
        results
            .iter()
            .find(|r| r.get("target").and_then(json::Json::as_str) == Some(report.target.as_str()))
            .or_else(|| results.first())
            .cloned()
            .ok_or("baseline results[] is empty")?
    } else {
        return Err("baseline JSON has no numeric \"score\"".to_string());
    };
    // Compare like with like: a v1 run diffs against the baseline's
    // score_v1 when present, not its v2 score.
    let base_score = base
        .get(if ruleset_v1 { "score_v1" } else { "score" })
        .or_else(|| base.get("score"))
        .and_then(json::Json::as_f64)
        .ok_or("baseline JSON has no numeric \"score\"")?;
    // A hand-edited or foreign baseline must not silently diff
    // against 9999 or 76.5: scores are integers in 0..=100.
    if base_score.fract() != 0.0 || !(0.0..=100.0).contains(&base_score) {
        return Err(format!(
            "baseline score {} is not an integer in 0-100",
            base_score
        ));
    }
    let base_score = base_score as i64;
    let now = effective_score(report, ruleset_v1);
    let mut check_changes = Vec::new();
    if let Some(base_checks) = base.get("checks").and_then(json::Json::as_arr) {
        for c in &report.checks {
            let old = base_checks
                .iter()
                .find(|b| b.get("id").and_then(json::Json::as_str) == Some(c.id))
                .and_then(|b| b.get("score"))
                .and_then(json::Json::as_f64);
            if let Some(old) = old {
                if old.fract() == 0.0 && (0.0..=100.0).contains(&old) {
                    let old = old as i64;
                    if old != c.score as i64 {
                        check_changes.push((c.id, old, c.score));
                    }
                }
            }
        }
    }
    Ok(BaselineDiff {
        base_score,
        score: now,
        delta: now as i64 - base_score,
        check_changes,
    })
}

fn print_baseline_diff(diff: &BaselineDiff, lang: Lang) {
    match lang {
        Lang::En => outln!(
            "baseline: {} -> {} ({:+})",
            diff.base_score,
            diff.score,
            diff.delta
        ),
        Lang::Zh => outln!(
            "与上次对比: {} -> {} ({:+})",
            diff.base_score,
            diff.score,
            diff.delta
        ),
    }
    for (id, old, new) in &diff.check_changes {
        outln!(
            "  {} {}: {} -> {} ({:+})",
            if *new as i64 > *old { "▲" } else { "▼" },
            id,
            old,
            new,
            *new as i64 - old
        );
    }
}

fn cmd_probe(args: &[String], badge_only: bool) -> ExitCode {
    let opts = match parse_opts(args) {
        Ok(o) => o,
        Err(e) => return usage_error(&e),
    };
    if opts.help {
        out!("{}", HELP);
        return ExitCode::SUCCESS;
    }
    let (cmd, allowed): (&str, &[&str]) = if badge_only {
        (
            "badge",
            &[
                "--help",
                "--file",
                "--endpoint",
                "--out",
                "--lang",
                "--ruleset",
                "--no-color",
            ],
        )
    } else {
        (
            "probe",
            &[
                "--help",
                "--file",
                "--json",
                "--fix",
                "--fail-on-regression",
                "--quiet",
                "--verbose",
                "--no-color",
                "--fail-under",
                "--badge",
                "--endpoint",
                "--baseline",
                "--lang",
                "--ruleset",
            ],
        )
    };
    if let Err(e) = reject_unsupported(&opts, cmd, allowed) {
        return usage_error(&e);
    }
    if opts.fail_on_regression && opts.baseline.is_none() {
        return usage_error("--fail-on-regression needs --baseline <file>");
    }
    // Resolve target list: positional + --file lines, deduped.
    let mut targets: Vec<String> = Vec::new();
    for t in &opts.positional {
        if !targets.contains(t) {
            targets.push(t.clone());
        }
    }
    for file in &opts.files {
        let text = if file.as_os_str() == "-" {
            use std::io::Read;
            let mut buf = String::new();
            if std::io::stdin().read_to_string(&mut buf).is_err() {
                return usage_error("cannot read target list from stdin");
            }
            buf
        } else {
            match std::fs::read_to_string(file) {
                Ok(t) => t,
                Err(e) => {
                    return usage_error(&format!("cannot read --file {}: {}", file.display(), e))
                }
            }
        };
        for line in strip_bom(&text).lines() {
            // Inline comments too: `curl  # the transfer tool`.
            // A `#` only starts a comment after whitespace, so a
            // path like `./my#cli` stays intact.
            let comment_at = line.char_indices().find_map(|(idx, c)| {
                (c == '#' && (idx == 0 || line[..idx].ends_with(char::is_whitespace)))
                    .then_some(idx)
            });
            let line = match comment_at {
                Some(idx) => &line[..idx],
                None => line,
            };
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            if !targets.iter().any(|t| t == line) {
                targets.push(line.to_string());
            }
        }
    }
    if targets.is_empty() {
        return usage_error("probe needs a command, e.g. `pipefit probe git`");
    }
    if badge_only && targets.len() > 1 {
        return usage_error("badge takes exactly one command");
    }
    // Single-target options are usage errors up front, not after a
    // leaderboard has already been printed.
    if targets.len() != 1 {
        for (flag, present) in [
            ("--badge", opts.badge.is_some()),
            ("--endpoint", opts.endpoint.is_some()),
            ("--baseline", opts.baseline.is_some()),
        ] {
            if present {
                return usage_error(&format!("{} needs exactly one target", flag));
            }
        }
    }
    let reports: Vec<Report> = targets.iter().map(|t| probe_cli(t)).collect();

    if badge_only {
        let report = &reports[0];
        let target = &targets[0];
        if let Some(err) = &report.spawn_error {
            if let Some(path) = &opts.endpoint {
                let _ = std::fs::write(
                    path,
                    badge_endpoint_json(report, effective_score(report, opts.ruleset_v1)),
                );
            }
            eprintln!("error: cannot run `{}`: {}", target, err);
            return ExitCode::from(2);
        }
        let score = effective_score(report, opts.ruleset_v1);
        // --endpoint and --out are independent outputs; honor both
        // instead of letting one silently swallow the other.
        if let Some(path) = &opts.endpoint {
            if let Err(e) = std::fs::write(path, badge_endpoint_json(report, score)) {
                eprintln!("error: cannot write {}: {}", path.display(), e);
                return ExitCode::from(1);
            }
            match opts.lang {
                Lang::En => outln!(
                    "shields endpoint for {} ({}/100 {}) written to {}",
                    target,
                    score,
                    grade(score),
                    path.display()
                ),
                Lang::Zh => outln!(
                    "{} 的 shields endpoint ({}/100 {}) 已写入 {}",
                    target,
                    score,
                    grade(score),
                    path.display()
                ),
            }
        }
        let svg = badge_svg(score);
        match &opts.out {
            Some(path) => {
                if let Err(e) = std::fs::write(path, &svg) {
                    eprintln!("error: cannot write {}: {}", path.display(), e);
                    return ExitCode::from(1);
                }
                match opts.lang {
                    Lang::En => outln!(
                        "badge for {} ({}/100 {}) written to {}",
                        target,
                        score,
                        grade(score),
                        path.display()
                    ),
                    Lang::Zh => outln!(
                        "{} 的徽章 ({}/100 {}) 已写入 {}",
                        target,
                        score,
                        grade(score),
                        path.display()
                    ),
                }
            }
            // With an endpoint written, stdout already carried the
            // confirmation; only stream the SVG when it is the output.
            None if opts.endpoint.is_none() => out!("{}", svg),
            None => {}
        }
        return ExitCode::SUCCESS;
    }

    let any_spawn_error = reports.iter().any(|r| r.spawn_error.is_some());
    // Baseline is computed before anything prints: an unreadable or
    // invalid baseline is a usage error with empty stdout, and in
    // --json mode the diff is embedded in the report (stdout must
    // stay one parseable JSON document for agents).
    let baseline_diff = match (&opts.baseline, any_spawn_error) {
        (Some(path), false) => match compute_baseline_diff(&reports[0], path, opts.ruleset_v1) {
            Ok(diff) => Some(diff),
            Err(e) => return usage_error(&e),
        },
        _ => None,
    };
    if opts.json {
        if reports.len() == 1 {
            out!(
                "{}",
                report_json_with_baseline(&reports[0], baseline_diff.as_ref())
            );
        } else {
            let mut sorted: Vec<&Report> = reports.iter().collect();
            sorted.sort_by_key(|r| std::cmp::Reverse(effective_score(r, opts.ruleset_v1)));
            outln!("{{");
            outln!(
                "  \"tool\": \"pipefit\", \"version\": \"{}\", \"ruleset\": {}, \"results\": [",
                VERSION,
                RULESET
            );
            for (i, r) in sorted.iter().enumerate() {
                let inner = report_json(r);
                let indented: Vec<String> = inner.lines().map(|l| format!("    {}", l)).collect();
                outln!(
                    "{}{}",
                    indented.join("\n"),
                    if i + 1 == sorted.len() { "" } else { "," }
                );
            }
            outln!("  ]\n}}");
        }
    } else if reports.len() == 1 {
        print_report(
            &reports[0],
            opts.lang,
            opts.fix,
            opts.quiet,
            opts.ruleset_v1,
        );
    } else {
        // Leaderboard, best first.
        let mut sorted: Vec<&Report> = reports.iter().collect();
        sorted.sort_by_key(|r| std::cmp::Reverse(effective_score(r, opts.ruleset_v1)));
        match opts.lang {
            Lang::En => outln!(
                "pipefit leaderboard (ruleset v{}):",
                if opts.ruleset_v1 { 1 } else { RULESET }
            ),
            Lang::Zh => outln!(
                "pipefit 排行榜 (评分口径 v{}):",
                if opts.ruleset_v1 { 1 } else { RULESET }
            ),
        }
        for (i, r) in sorted.iter().enumerate() {
            match &r.spawn_error {
                Some(err) => outln!("{:>2}. {:<24}  ERROR  {}", i + 1, r.target, err),
                None => outln!(
                    "{:>2}. {:<24}  {:>3}/100  {}",
                    i + 1,
                    r.target,
                    effective_score(r, opts.ruleset_v1),
                    grade(effective_score(r, opts.ruleset_v1))
                ),
            }
        }
        if opts.fix {
            for r in &sorted {
                if r.spawn_error.is_none() {
                    outln!();
                    print_report(r, opts.lang, true, false, opts.ruleset_v1);
                }
            }
        }
    }

    for r in &reports {
        if let Some(err) = &r.spawn_error {
            eprintln!("error: cannot run `{}`: {}", r.target, err);
        }
    }
    if any_spawn_error {
        return ExitCode::from(2);
    }

    if let Some(path) = &opts.badge {
        let svg = badge_svg(effective_score(&reports[0], opts.ruleset_v1));
        if let Err(e) = std::fs::write(path, svg) {
            eprintln!("error: cannot write badge {}: {}", path.display(), e);
            return ExitCode::from(1);
        }
    }
    if let Some(path) = &opts.endpoint {
        let endpoint =
            badge_endpoint_json(&reports[0], effective_score(&reports[0], opts.ruleset_v1));
        if let Err(e) = std::fs::write(path, endpoint) {
            eprintln!("error: cannot write endpoint {}: {}", path.display(), e);
            return ExitCode::from(1);
        }
    }

    let regression = baseline_diff
        .as_ref()
        .map(|d| d.regressed())
        .unwrap_or(false);
    if !opts.json {
        if let Some(diff) = &baseline_diff {
            print_baseline_diff(diff, opts.lang);
        }
    }

    if let Some(threshold) = opts.fail_under {
        let below: Vec<&Report> = reports
            .iter()
            .filter(|r| effective_score(r, opts.ruleset_v1) < threshold)
            .collect();
        if !below.is_empty() {
            for r in below {
                eprintln!(
                    "pipefit gate: {} score {} is below --fail-under {}",
                    r.target,
                    effective_score(r, opts.ruleset_v1),
                    threshold
                );
            }
            return ExitCode::from(1);
        }
    }
    if regression && opts.fail_on_regression {
        eprintln!("pipefit gate: score regressed against baseline");
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}

fn print_validation(dir: &Path, v: &skill::Validation, json: bool) {
    if json {
        let mut s = String::new();
        s.push_str("{\n");
        s.push_str(&format!(
            "  \"tool\": \"pipefit\",\n  \"skill_dir\": \"{}\",\n  \"name\": {},\n  \"ok\": {},\n  \"errors\": {},\n  \"warnings\": {},\n  \"files\": {},\n  \"findings\": [\n",
            json_escape(&dir.display().to_string()),
            v.name
                .as_ref()
                .map(|n| format!("\"{}\"", json_escape(n)))
                .unwrap_or_else(|| "null".to_string()),
            v.ok(),
            v.errors(),
            v.warnings(),
            v.files.len()
        ));
        for (i, f) in v.findings.iter().enumerate() {
            s.push_str(&format!(
                "    {{\"severity\": \"{}\", \"file\": \"{}\", \"message\": \"{}\"}}{}\n",
                match f.severity {
                    Severity::Error => "error",
                    Severity::Warning => "warning",
                },
                json_escape(&f.file),
                json_escape(&f.message),
                if i + 1 == v.findings.len() { "" } else { "," }
            ));
        }
        s.push_str("  ]\n}\n");
        out!("{}", s);
        return;
    }
    outln!(
        "pipefit skill validate: {} (name: {})",
        dir.display(),
        v.name.as_deref().unwrap_or("<missing>")
    );
    if let Some(d) = &v.description {
        outln!("description: {}", sanitize(d));
    }
    for f in &v.findings {
        outln!(
            "[{}] {}: {}",
            match f.severity {
                Severity::Error => "ERROR",
                Severity::Warning => "WARN ",
            },
            f.file,
            f.message
        );
    }
    outln!(
        "{} files, {} errors, {} warnings -> {}",
        v.files.len(),
        v.errors(),
        v.warnings(),
        if v.ok() { "OK" } else { "FAILED" }
    );
}

fn cmd_skill(args: &[String]) -> ExitCode {
    let Some(sub) = args.first() else {
        return usage_error("skill needs a subcommand: validate | pack | verify");
    };
    if matches!(sub.as_str(), "-h" | "--help" | "help") {
        out!("{}", HELP);
        return ExitCode::SUCCESS;
    }
    if !matches!(sub.as_str(), "validate" | "pack" | "verify") {
        return usage_error(&format!(
            "unknown skill subcommand `{}` (validate | pack | verify)",
            sub
        ));
    }
    let opts = match parse_opts(&args[1..]) {
        Ok(o) => o,
        Err(e) => return usage_error(&e),
    };
    if opts.help {
        out!("{}", HELP);
        return ExitCode::SUCCESS;
    }
    let allowed: &[&str] = if sub == "pack" {
        &["--help", "--json", "--out", "--no-color"]
    } else {
        &["--help", "--json", "--no-color"]
    };
    if let Err(e) = reject_unsupported(&opts, &format!("skill {}", sub), allowed) {
        return usage_error(&e);
    }
    let Some(target) = opts.positional.first() else {
        return usage_error(&format!("skill {} needs a path", sub));
    };
    // Never silently ignore an extra path: an agent that passed two
    // dirs must learn only one would have been checked.
    if let Some(extra) = opts.positional.get(1) {
        return usage_error(&format!(
            "skill {} takes exactly one path, got extra `{}`",
            sub, extra
        ));
    }
    match sub.as_str() {
        "validate" => {
            let dir = Path::new(target);
            let v = validate_skill(dir);
            print_validation(dir, &v, opts.json);
            if v.ok() {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        "pack" => {
            let dir = Path::new(target);
            let v = validate_skill(dir);
            if !v.ok() {
                print_validation(dir, &v, opts.json);
                eprintln!("error: refusing to pack a skill with validation errors");
                return ExitCode::from(1);
            }
            let (zip, _manifest) = match pack_skill(dir, &v) {
                Ok(z) => z,
                Err(e) => {
                    eprintln!("error: {}", e);
                    return ExitCode::from(1);
                }
            };
            let default_out = format!(
                "{}.zip",
                v.name.clone().unwrap_or_else(|| "skill".to_string())
            );
            let out = opts
                .out
                .clone()
                .unwrap_or_else(|| PathBuf::from(default_out));
            if let Err(e) = std::fs::write(&out, &zip) {
                eprintln!("error: cannot write {}: {}", out.display(), e);
                return ExitCode::from(1);
            }
            let hash = sha256::sha256_hex(&zip);
            if opts.json {
                outln!(
                    "{{\"tool\": \"pipefit\", \"packed\": \"{}\", \"bytes\": {}, \"sha256\": \"{}\", \"files\": {}, \"warnings\": {}}}",
                    json_escape(&out.display().to_string()),
                    zip.len(),
                    hash,
                    v.files.len(),
                    v.warnings()
                );
            } else {
                outln!(
                    "packed {} files ({} warnings) -> {} ({} bytes)",
                    v.files.len(),
                    v.warnings(),
                    out.display(),
                    zip.len()
                );
                outln!("sha256: {}", hash);
            }
            ExitCode::SUCCESS
        }
        "verify" => {
            if let Ok(meta) = std::fs::metadata(target) {
                if meta.len() > 64 * 1024 * 1024 {
                    eprintln!("error: pack too large ({} bytes, max 64 MiB)", meta.len());
                    return ExitCode::from(1);
                }
            }
            let bytes = match std::fs::read(target) {
                Ok(b) => b,
                Err(e) => {
                    eprintln!("error: cannot read {}: {}", target, e);
                    return ExitCode::from(1);
                }
            };
            let report = verify_pack(&bytes);
            let ok = report.problems.is_empty();
            if opts.json {
                let problems: Vec<String> = report
                    .problems
                    .iter()
                    .map(|p| format!("\"{}\"", json_escape(p)))
                    .collect();
                outln!(
                    "{{\"tool\": \"pipefit\", \"pack\": \"{}\", \"ok\": {}, \"files_checked\": {}, \"problems\": [{}]}}",
                    json_escape(target),
                    ok,
                    report.files_checked,
                    problems.join(", ")
                );
            } else if ok {
                outln!(
                    "verify OK: {} ({} files, all hashes match)",
                    target,
                    report.files_checked
                );
            } else {
                for p in &report.problems {
                    outln!("[ERROR] {}", p);
                }
                outln!("verify FAILED: {} problem(s)", report.problems.len());
            }
            if ok {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        other => usage_error(&format!(
            "unknown skill subcommand `{}` (validate | pack | verify)",
            other
        )),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(|s| s.as_str()) {
        None => usage_error("no command given"),
        // Extra arguments are never silently ignored, including
        // after --help/--version (`pipefit --version extra` used
        // to exit 0 as if `extra` had been understood).
        Some(flag @ ("--help" | "-h" | "help" | "--version" | "-V" | "version"))
            if args.len() > 1 =>
        {
            usage_error(&format!("`{}` takes no extra arguments", flag))
        }
        Some("--help") | Some("-h") | Some("help") => {
            out!("{}", HELP);
            ExitCode::SUCCESS
        }
        Some("--version") | Some("-V") | Some("version") => {
            outln!("pipefit {}", VERSION);
            ExitCode::SUCCESS
        }
        Some("probe") => cmd_probe(&args[1..], false),
        Some("badge") => cmd_probe(&args[1..], true),
        Some("skill") => cmd_skill(&args[1..]),
        Some("mcp") => match args.get(1).map(|s| s.as_str()) {
            None => ExitCode::from(mcp::serve() as u8),
            Some("-h") | Some("--help") | Some("help") if args.len() == 2 => {
                out!("{}", HELP);
                ExitCode::SUCCESS
            }
            Some(other) => usage_error(&format!("mcp takes no arguments, got `{}`", other)),
        },
        Some(other) => usage_error(&format!("unknown command `{}`", other)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn json_escaping() {
        assert_eq!(json_escape("a\"b\\c\nd"), "a\\\"b\\\\c\\nd");
        assert_eq!(json_escape("\u{1}"), "\\u0001");
    }
    #[test]
    fn badge_contains_score() {
        let report = probe_cli("ls");
        let svg = badge_svg(report.score);
        assert!(svg.contains("<svg"));
        assert!(svg.contains(&format!("{}/100", report.score)));
    }
    #[test]
    fn own_help_fits_economy_budget() {
        assert!(
            HELP.chars().count() <= 4500,
            "help is {} chars",
            HELP.chars().count()
        );
        assert!(HELP.lines().count() <= 100);
    }
    #[test]
    fn own_help_advertises_json() {
        assert!(HELP.contains("--json"));
        assert!(HELP.contains("Usage:"));
        assert!(HELP.contains("Examples:"));
    }
}
