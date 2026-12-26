//! pipefit — Is your CLI agent-friendly? Find out in 10 seconds.
//!
//! Exit codes: 0 = ok / gate passed, 1 = check failed / gate not met,
//! 2 = usage error. Errors go to stderr; results go to stdout.

#![forbid(unsafe_code)]

mod probe;
mod sha256;
mod skill;
mod zipstore;

use probe::{probe_cli, sanitize, Report, Status};
use skill::{pack_skill, validate_skill, verify_pack, Severity};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const VERSION: &str = env!("CARGO_PKG_VERSION");

const HELP: &str = "\
pipefit — Is your CLI agent-friendly? Find out in 10 seconds.

Usage:
  pipefit probe <command> [--json] [--fail-under <0-100>] [--badge <file.svg>]
  pipefit badge <command> [--out <file.svg>]
  pipefit skill validate <dir> [--json]
  pipefit skill pack <dir> [--out <file.zip>] [--json]
  pipefit skill verify <file.zip> [--json]
  pipefit --help | --version

Commands:
  probe           Probe a CLI for agent-friendliness and score it 0-100.
                  Only safe probes run (--help/-h, --version/-V, one invalid
                  flag), each with a 3s timeout, closed stdin, capped output.
  badge           Probe and emit an SVG badge (stdout unless --out is given).
  skill validate  Validate a skill folder (SKILL.md frontmatter, referenced
                  files, dangerous-instruction scan).
  skill pack      Validate, then pack deterministically (sorted entries,
                  fixed timestamps, embedded SHA-256 manifest).
  skill verify    Verify a pack: CRCs, manifest hashes, no traversal entries.

Options:
  --json            Machine-readable JSON report on stdout.
  --fail-under N    CI gate: exit 1 if the probe score is below N.
  --badge <file>    Also write an SVG badge to <file> (probe only).
  --out <file>      Output file for badge/pack.
  -h, --help        Show this help.
  -V, --version     Show version.

Examples:
  pipefit probe git
  pipefit probe ./my-cli --json --fail-under 80
  pipefit skill pack ./my-skill --out my-skill.zip
  pipefit skill verify my-skill.zip

Exit codes: 0 ok, 1 check/gate failed, 2 usage error.
";

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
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
    out
}

fn report_json(report: &Report) -> String {
    let mut s = String::new();
    s.push_str("{\n");
    s.push_str(&format!(
        "  \"tool\": \"pipefit\",\n  \"version\": \"{}\",\n  \"target\": \"{}\",\n  \"spawn_error\": {},\n  \"score\": {},\n  \"grade\": \"{}\",\n  \"checks\": [\n",
        VERSION,
        json_escape(&report.target),
        report
            .spawn_error
            .as_ref()
            .map(|e| format!("\"{}\"", json_escape(e)))
            .unwrap_or_else(|| "null".to_string()),
        report.score,
        report.grade
    ));
    for (i, c) in report.checks.iter().enumerate() {
        s.push_str(&format!(
            "    {{\"id\": \"{}\", \"name\": \"{}\", \"score\": {}, \"max\": {}, \"status\": \"{}\", \"detail\": \"{}\", \"fix\": \"{}\"}}{}\n",
            c.id,
            json_escape(c.name),
            c.score,
            c.max,
            c.status.as_str(),
            json_escape(&sanitize(&c.detail)),
            json_escape(c.fix),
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
    s.push_str("  ]\n}\n");
    s
}

fn print_report(report: &Report) {
    println!(
        "pipefit probe: {}  ->  {}/100  (grade {})",
        report.target, report.score, report.grade
    );
    println!();
    for c in &report.checks {
        let mark = match c.status {
            Status::Pass => "PASS",
            Status::Partial => "PART",
            Status::Fail => "FAIL",
        };
        println!("[{}] {:>3}/{:<3} {}", mark, c.score, c.max, c.name);
        println!("       {}", sanitize(&c.detail));
        if c.status != Status::Pass {
            println!("       fix: {}", c.fix);
        }
    }
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn badge_svg(report: &Report) -> String {
    let color = match report.score {
        90..=100 => "#4c1",
        75..=89 => "#97ca00",
        60..=74 => "#dfb317",
        40..=59 => "#fe7d37",
        _ => "#e05d44",
    };
    let label = "agent-friendly";
    let value = format!("{}/100 {}", report.score, report.grade);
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
    json: bool,
    fail_under: Option<u32>,
    badge: Option<PathBuf>,
    out: Option<PathBuf>,
}

fn parse_opts(args: &[String]) -> Result<Opts, String> {
    let mut opts = Opts {
        positional: Vec::new(),
        json: false,
        fail_under: None,
        badge: None,
        out: None,
    };
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => opts.json = true,
            "--fail-under" => {
                i += 1;
                let v = args.get(i).ok_or("--fail-under needs a value")?;
                opts.fail_under = Some(
                    v.parse::<u32>()
                        .map_err(|_| format!("--fail-under must be 0-100, got `{}`", v))?,
                );
                if opts.fail_under.unwrap() > 100 {
                    return Err("--fail-under must be 0-100".to_string());
                }
            }
            "--badge" => {
                i += 1;
                opts.badge = Some(PathBuf::from(args.get(i).ok_or("--badge needs a file")?));
            }
            "--out" | "-o" => {
                i += 1;
                opts.out = Some(PathBuf::from(args.get(i).ok_or("--out needs a file")?));
            }
            other if other.starts_with("--") => {
                return Err(format!("unknown flag `{}`. Try --help.", other));
            }
            other => opts.positional.push(other.to_string()),
        }
        i += 1;
    }
    Ok(opts)
}

fn usage_error(msg: &str) -> ExitCode {
    eprintln!("error: {}", msg);
    eprintln!("Try `pipefit --help`.");
    ExitCode::from(2)
}

fn cmd_probe(args: &[String], badge_only: bool) -> ExitCode {
    let opts = match parse_opts(args) {
        Ok(o) => o,
        Err(e) => return usage_error(&e),
    };
    let Some(target) = opts.positional.first() else {
        return usage_error("probe needs a command, e.g. `pipefit probe git`");
    };
    if opts.positional.len() > 1 {
        return usage_error("probe takes exactly one command");
    }
    let report = probe_cli(target);
    if badge_only {
        if let Some(err) = &report.spawn_error {
            eprintln!("error: cannot run `{}`: {}", target, err);
            return ExitCode::from(2);
        }
        let svg = badge_svg(&report);
        match &opts.out {
            Some(path) => {
                if let Err(e) = std::fs::write(path, &svg) {
                    eprintln!("error: cannot write {}: {}", path.display(), e);
                    return ExitCode::from(1);
                }
                println!(
                    "badge for {} ({}/100 {}) written to {}",
                    target,
                    report.score,
                    report.grade,
                    path.display()
                );
            }
            None => print!("{}", svg),
        }
        return ExitCode::SUCCESS;
    }
    if opts.json {
        print!("{}", report_json(&report));
    } else {
        print_report(&report);
    }
    if let Some(err) = &report.spawn_error {
        eprintln!("error: cannot run `{}`: {}", target, err);
        return ExitCode::from(2);
    }
    if let Some(path) = &opts.badge {
        if let Err(e) = std::fs::write(path, badge_svg(&report)) {
            eprintln!("error: cannot write badge {}: {}", path.display(), e);
            return ExitCode::from(1);
        }
    }
    if let Some(threshold) = opts.fail_under {
        if report.score < threshold {
            eprintln!(
                "pipefit gate: score {} is below --fail-under {}",
                report.score, threshold
            );
            return ExitCode::from(1);
        }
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
        print!("{}", s);
        return;
    }
    println!(
        "pipefit skill validate: {} (name: {})",
        dir.display(),
        v.name.as_deref().unwrap_or("<missing>")
    );
    if let Some(d) = &v.description {
        println!("description: {}", sanitize(d));
    }
    for f in &v.findings {
        println!(
            "[{}] {}: {}",
            match f.severity {
                Severity::Error => "ERROR",
                Severity::Warning => "WARN ",
            },
            f.file,
            f.message
        );
    }
    println!(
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
    let opts = match parse_opts(&args[1..]) {
        Ok(o) => o,
        Err(e) => return usage_error(&e),
    };
    let Some(target) = opts.positional.first() else {
        return usage_error(&format!("skill {} needs a path", sub));
    };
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
                println!(
                    "{{\"tool\": \"pipefit\", \"packed\": \"{}\", \"bytes\": {}, \"sha256\": \"{}\", \"files\": {}, \"warnings\": {}}}",
                    json_escape(&out.display().to_string()),
                    zip.len(),
                    hash,
                    v.files.len(),
                    v.warnings()
                );
            } else {
                println!(
                    "packed {} files ({} warnings) -> {} ({} bytes)",
                    v.files.len(),
                    v.warnings(),
                    out.display(),
                    zip.len()
                );
                println!("sha256: {}", hash);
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
                println!(
                    "{{\"tool\": \"pipefit\", \"pack\": \"{}\", \"ok\": {}, \"files_checked\": {}, \"problems\": [{}]}}",
                    json_escape(target),
                    ok,
                    report.files_checked,
                    problems.join(", ")
                );
            } else if ok {
                println!(
                    "verify OK: {} ({} files, all hashes match)",
                    target, report.files_checked
                );
            } else {
                for p in &report.problems {
                    println!("[ERROR] {}", p);
                }
                println!("verify FAILED: {} problem(s)", report.problems.len());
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
        Some("--help") | Some("-h") | Some("help") => {
            print!("{}", HELP);
            ExitCode::SUCCESS
        }
        Some("--version") | Some("-V") | Some("version") => {
            println!("pipefit {}", VERSION);
            ExitCode::SUCCESS
        }
        Some("probe") => cmd_probe(&args[1..], false),
        Some("badge") => cmd_probe(&args[1..], true),
        Some("skill") => cmd_skill(&args[1..]),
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
        let svg = badge_svg(&report);
        assert!(svg.contains("<svg"));
        assert!(svg.contains(&format!("{}/100", report.score)));
    }
    #[test]
    fn own_help_advertises_json() {
        assert!(HELP.contains("--json"));
        assert!(HELP.contains("Usage:"));
        assert!(HELP.contains("Examples:"));
    }
}
