//! pipefit — Is your CLI agent-friendly? Find out in 10 seconds.
//!
//! Exit codes: 0 = ok / gate passed, 1 = findings / gate not met,
//! 2 = usage error, 3 = internal or IO/environment failure (pipefit
//! itself could not complete; not a verdict on the target).
//! Errors go to stderr; results go to stdout.

#![forbid(unsafe_code)]
// No panicking shortcuts in production code: user input must yield
// a graceful error, never a panic/abort. Tests may unwrap fixtures.
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

#[allow(dead_code)] // merged descfit API surface; some helpers only used by tests
mod describe;
#[cfg(test)]
mod fuzz_tests;
mod i18n;
mod json;
mod mcp;
mod probe;
mod sha256;
mod skill;
mod zipstore;

use i18n::Lang;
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

const HELP_EN: &str = "pipefit — Is your CLI agent-friendly? Find out in 10 seconds.
Read-only probing: never prompts for input, never phones home.

Usage: pipefit <command> [OPTIONS] [args]

Commands:
  probe <cli>...      Score one or more CLIs 0-100 (leaderboard if many)
  badge <cli>         Emit an SVG score badge (or shields endpoint JSON)
  mcp                 Serve probe/skill tools over MCP (stdio JSON-RPC)
  skill validate <dir>...  Lint skill folder(s) (SKILL.md + references)
  skill fix <dir>       Preview frontmatter repairs as a diff (dry-run;
                        --apply writes). Body is never touched
  skill pack <dir>      Pack a skill deterministically (SHA-256 manifest)
  skill verify <zip>    Verify a packed skill against its manifest
  describe [check|scan|simulate|mcp|stress]  Skill/MCP listing visibility bill (merged descfit)

Options:
  --json              Machine-readable JSON report on stdout
  --fail-under <n>    CI gate: exit 1 if any score is below n
  --file <list>       Read targets from a file, one per line (# comments)
  --baseline <file>   Compare against a previous --json report (diff)
  --fail-on-regression  With --baseline: exit 1 if the score dropped
  --fix               Print copy-pasteable fix snippets for lost points
  --apply             skill fix only: write the previewed repairs
                        (without it, skill fix is a dry-run diff, exit 1
                        when repairs are pending)
  --strict            Skill validate/pack: warnings also fail (CI gate)
  --lang <en|zh>      Report language (default: follow locale)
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
  pipefit skill validate ./my-skill --json   # lint a Claude Code / Codex skill
  pipefit skill fix ./my-skill               # dry-run diff; add --apply to write
  pipefit skill pack ./my-skill --out my-skill.zip
  pipefit describe check --lang zh   # installed but never triggers?

Environment:
  LANG / LC_ALL / LC_MESSAGES
             Locale; containing zh means Chinese (unless --lang given)
  NO_COLOR   Accepted; output is always plain text, never colored

Exit codes:
  0  ok / gate passed (warnings/info may exist; --strict fails warnings)
  1  findings or gate failed (error diagnostics, score below
     --fail-under, regression, verify mismatch, ...)
  2  usage error, or probe target could not be started
  3  internal or IO failure (cannot read/write files, broken pipe
     on the MCP transport, unexpected internal error)

Docs: https://github.com/xiaoyuzhou21/pipefit
";

const HELP_ZH: &str = "pipefit — 你的 CLI 对 Agent 友好吗？10 秒见分晓。
只读探测：从不弹交互提示（never prompts），从不联网回传。

用法 Usage: pipefit <命令> [选项] [参数]

命令 Commands:
  probe <cli>...      给一个或多个 CLI 打 0-100 分（多个时出排行榜）
  badge <cli>         输出 SVG 分数徽章（或 shields endpoint JSON）
  mcp                 通过 MCP 提供 probe/skill 工具（stdio JSON-RPC）
  skill validate <目录>...  体检 skill 文件夹（可多个，SKILL.md + 引用文件）
  skill fix <目录>      预览 frontmatter 修复 diff（默认 dry-run 不落盘；
                        加 --apply 才写；正文永不触碰）
  skill pack <目录>      确定性打包 skill（SHA-256 清单）
  skill verify <zip>    按清单验证打包好的 skill
  describe [check|scan|simulate|mcp|stress]  技能/MCP 清单可见性账单（原 descfit 并入）

选项 Options:
  --json              在 stdout 输出机读 JSON 报告
  --fail-under <n>    CI 门禁：任一分数低于 n 时以 1 退出
  --file <清单>       从文件读目标，每行一个（# 为注释）
  --baseline <文件>   与之前的 --json 报告对比（diff）
  --fail-on-regression  配合 --baseline：分数下降时以 1 退出
  --fix               打印可直接复制的修复片段（补回丢的分）
  --apply             仅 skill fix：把预览的修复写盘（不加则只出 diff
                        预览，有待修复项时退出码 1）
  --strict            skill validate/pack：警告也算失败（CI 门禁）
  --lang <en|zh>      报告语言（默认跟随 locale 语言环境）
  --ruleset <v1|v2>   评分口径版本（默认 v2）
  --badge <文件.svg>  另写一份 SVG 徽章（probe，单目标）
  --endpoint <文件>   写 shields.io endpoint JSON（badge/probe）
  --out <文件>        badge/pack 的输出文件
  --quiet             只打印分数行
  --verbose           打印逐项检查详情（默认报告）
  --no-color          关闭彩色输出（输出本来就是纯文本）
  -h, --help          显示本帮助
  -V, --version       显示版本

只运行安全探测（--help/-h、--version/-V、一个无效参数），
每次 3 秒超时、stdin 关闭、输出有上限。

示例 Examples:
  pipefit probe git
  pipefit probe git curl ls --json
  pipefit probe ./my-cli --fail-under 80 --fix --lang zh
  pipefit probe ./my-cli --baseline last.json --fail-on-regression
  pipefit badge ./my-cli --out badge.svg
  pipefit skill validate ./my-skill --json   # 体检 Claude Code / Codex 技能包
  pipefit skill fix ./my-skill               # dry-run 预览 diff；加 --apply 落盘
  pipefit skill pack ./my-skill --out my-skill.zip
  pipefit describe check   # 装了技能/MCP 却不触发？

环境变量 Environment:
  LANG / LC_ALL / LC_MESSAGES
             语言环境；含 zh 即中文（给了 --lang 时以 --lang 为准）
  NO_COLOR   接受；输出始终是纯文本，从不上色

退出码 Exit codes:
  0  正常 / 门禁通过（可有警告/提示；--strict 下警告也失败）
  1  有问题或门禁未通过（错误级诊断、分数低于 --fail-under、
     出现回归、verify 不匹配等）
  2  用法错误，或 probe 目标无法启动
  3  内部或 IO 失败（文件读写失败、MCP 管道断裂、意外内部错误）

文档 Docs: https://github.com/xiaoyuzhou21/pipefit
";

fn help_text(lang: Lang) -> &'static str {
    lang.pick(HELP_EN, HELP_ZH)
}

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
             "    {{\"id\": \"{}\", \"name\": \"{}\", \"name_zh\": \"{}\", \"score\": {}, \"max\": {}, \"status\": \"{}\", \"severity\": \"{}\", \"detail\": \"{}\", \"detail_zh\": \"{}\", \"fix\": \"{}\", \"fix_en\": \"{}\", \"fix_zh\": \"{}\", \"docs\": \"{}\", \"snippet\": \"{}\"}}{}\n",
            c.id,
            json_escape(c.name),
            json_escape(c.name_zh),
            c.score,
            c.max,
            c.status.as_str(),
            c.status.severity(),
            json_escape(&sanitize(&c.detail)),
            json_escape(&sanitize(&c.detail_zh)),
            json_escape(c.fix),
            json_escape(c.fix),
            json_escape(c.fix_zh),
            probe::check_docs(c.id),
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
        let mark = match (lang, &c.status) {
            (Lang::Zh, Status::Pass) => "通过",
            (Lang::Zh, Status::Partial) => "部分",
            (Lang::Zh, Status::Fail) => "未通过",
            (_, Status::Pass) => "PASS",
            (_, Status::Partial) => "PART",
            (_, Status::Fail) => "FAIL",
        };
        outln!(
            "[{}] {:>3}/{:<3} {}",
            mark,
            c.score,
            c.max,
            lang.pick(c.name, c.name_zh)
        );
        outln!("       {}", sanitize(lang.pick(&c.detail, &c.detail_zh)));
        if c.status != Status::Pass {
            match lang {
                Lang::En => outln!("       fix: {}", c.fix),
                Lang::Zh => outln!("       修复建议: {}", c.fix_zh),
            }
            outln!("       docs: {}", probe::check_docs(c.id));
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
    apply: bool,
    strict: bool,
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
    lang: Lang,
) -> Result<String, String> {
    let needs = |flag: &str| match lang {
        Lang::Zh => format!("{} 需要一个值", flag),
        Lang::En => format!("{} needs a value", flag),
    };
    match inline {
        Some("") => Err(needs(flag)),
        Some(v) => Ok(v.to_string()),
        None => {
            *i += 1;
            let v = args.get(*i).ok_or_else(|| needs(flag))?;
            if v.len() > 1 && v.starts_with('-') {
                return Err(match lang {
                    Lang::Zh => format!(
                        "{} 需要一个值，拿到的是 `{}`（如果那真是值，请用 {}=<值>）",
                        flag, v, flag
                    ),
                    Lang::En => format!(
                        "{} needs a value, got `{}` (use {}=<value> if that is really the value)",
                        flag, v, flag
                    ),
                });
            }
            Ok(v.clone())
        }
    }
}

fn parse_opts(args: &[String], initial_lang: Lang) -> Result<Opts, String> {
    // Explicit --lang anywhere wins (even for errors before it);
    // otherwise the caller's language (leading --lang / locale).
    let lang = Lang::scan_args(args).unwrap_or(initial_lang);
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
        apply: false,
        strict: false,
        lang,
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
                Some(_) => Err(match lang {
                    Lang::Zh => format!("{} 不接受值", flag),
                    Lang::En => format!("{} does not take a value", flag),
                }),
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
            "--apply" => Some("--apply"),
            "--strict" => Some("--strict"),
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
                let v = take_value(args, &mut i, inline, "--file", lang)?;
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
            "--apply" => {
                no_value("--apply")?;
                opts.apply = true;
            }
            "--strict" => {
                no_value("--strict")?;
                opts.strict = true;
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
                let v = take_value(args, &mut i, inline, "--fail-under", lang)?;
                let n = v.parse::<u32>().map_err(|_| match lang {
                    Lang::Zh => format!("--fail-under 必须是 0-100，拿到的是 `{}`", v),
                    Lang::En => format!("--fail-under must be 0-100, got `{}`", v),
                })?;
                opts.fail_under = Some(n);
                if n > 100 {
                    return Err(lang
                        .pick("--fail-under must be 0-100", "--fail-under 必须是 0-100")
                        .to_string());
                }
            }
            "--badge" => {
                let v = take_value(args, &mut i, inline, "--badge", lang)?;
                opts.badge = Some(PathBuf::from(v));
            }
            "--endpoint" => {
                let v = take_value(args, &mut i, inline, "--endpoint", lang)?;
                opts.endpoint = Some(PathBuf::from(v));
            }
            "--baseline" => {
                let v = take_value(args, &mut i, inline, "--baseline", lang)?;
                opts.baseline = Some(PathBuf::from(v));
            }
            "--lang" => {
                let v = take_value(args, &mut i, inline, "--lang", lang)?;
                match Lang::parse(&v) {
                    Some(parsed) => opts.lang = parsed,
                    None => {
                        return Err(lang
                            .pick("--lang must be en or zh", "--lang 只能是 en 或 zh")
                            .to_string())
                    }
                }
            }
            "--ruleset" => {
                let v = take_value(args, &mut i, inline, "--ruleset", lang)?;
                match v.as_str() {
                    "v2" | "2" => opts.ruleset_v1 = false,
                    "v1" | "1" => opts.ruleset_v1 = true,
                    _ => {
                        return Err(lang
                            .pick("--ruleset must be v1 or v2", "--ruleset 只能是 v1 或 v2")
                            .to_string())
                    }
                }
            }
            "--out" | "-o" => {
                let v = take_value(args, &mut i, inline, "--out", lang)?;
                opts.out = Some(PathBuf::from(v));
            }
            other if other.starts_with("--") => {
                return Err(match lang {
                    Lang::Zh => format!("未知参数 `{}`。请试 --help（Try --help）。", other),
                    Lang::En => format!("unknown flag `{}`. Try --help.", other),
                });
            }
            // An unknown short flag is a usage error too, not a
            // probe target: `probe -x` used to score a nonexistent
            // command named `-x` instead of naming the typo. A
            // target that really starts with `-` goes after `--`.
            other if other.len() > 1 && other.starts_with('-') => {
                return Err(match lang {
                    Lang::Zh => format!(
                        "未知参数 `{}`。请试 --help（目标以 `-` 开头时请放在 `--` 之后）。",
                        other
                    ),
                    Lang::En => format!(
                        "unknown flag `{}`. Try --help (use `--` before a target that starts with `-`).",
                        other
                    ),
                });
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

fn usage_error(msg: &str, lang: Lang) -> ExitCode {
    eprintln!("{}: {}", lang.pick("error", "错误"), msg);
    eprintln!(
        "{}",
        lang.pick(
            "Try `pipefit --help`.",
            "请试 `pipefit --help`（Try --help）。"
        )
    );
    ExitCode::from(2)
}

/// Internal / IO-environment failure (exit 3): pipefit itself
/// could not complete — unreadable input files, unwritable
/// outputs. Distinct from 1 (findings about the target) and 2
/// (the invocation itself was wrong), so CI can route alerts.
fn internal_error(msg: &str, lang: Lang) -> ExitCode {
    eprintln!("{}: {}", lang.pick("error", "错误"), msg);
    ExitCode::from(3)
}

/// An option the command does not implement must be a usage error,
/// never silently ignored — an agent that passed `--fail-under` to
/// `badge` must not believe a gate ran.
fn reject_unsupported(opts: &Opts, cmd: &str, allowed: &[&str], lang: Lang) -> Result<(), String> {
    for flag in &opts.seen {
        if !allowed.contains(flag) {
            return Err(match lang {
                Lang::Zh => format!("{} 不支持 {}", cmd, flag),
                Lang::En => format!("{} does not support {}", cmd, flag),
            });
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
    lang: Lang,
) -> Result<BaselineDiff, String> {
    let text = std::fs::read_to_string(baseline_path).map_err(|e| {
        // "\u{1}io:" marks an IO failure (exit 3) vs invalid
        // baseline content (usage error, exit 2); stripped by caller.
        format!(
            "\u{1}io:{}",
            match lang {
                Lang::Zh => format!("无法读取基线 {}：{}", baseline_path.display(), e),
                Lang::En => format!("cannot read baseline {}: {}", baseline_path.display(), e),
            }
        )
    })?;
    let base = json::parse(strip_bom(&text)).map_err(|e| match lang {
        Lang::Zh => format!(
            "基线 {} 不是有效的 JSON：{}",
            baseline_path.display(),
            json::localize_error(&e)
        ),
        Lang::En => format!(
            "baseline {} is not valid JSON: {}",
            baseline_path.display(),
            e
        ),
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
            .ok_or_else(|| {
                lang.pick("baseline results[] is empty", "基线 results[] 为空")
                    .to_string()
            })?
    } else {
        return Err(lang
            .pick(
                "baseline JSON has no numeric \"score\"",
                "基线 JSON 没有数值型 \"score\"",
            )
            .to_string());
    };
    // Compare like with like: a v1 run diffs against the baseline's
    // score_v1 when present, not its v2 score.
    let base_score = base
        .get(if ruleset_v1 { "score_v1" } else { "score" })
        .or_else(|| base.get("score"))
        .and_then(json::Json::as_f64)
        .ok_or_else(|| {
            lang.pick(
                "baseline JSON has no numeric \"score\"",
                "基线 JSON 没有数值型 \"score\"",
            )
            .to_string()
        })?;
    // A hand-edited or foreign baseline must not silently diff
    // against 9999 or 76.5: scores are integers in 0..=100.
    if base_score.fract() != 0.0 || !(0.0..=100.0).contains(&base_score) {
        return Err(match lang {
            Lang::Zh => format!("基线分数 {} 不是 0-100 的整数", base_score),
            Lang::En => format!("baseline score {} is not an integer in 0-100", base_score),
        });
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

fn cmd_probe(args: &[String], badge_only: bool, initial_lang: Lang) -> ExitCode {
    let lang = Lang::scan_args(args).unwrap_or(initial_lang);
    let opts = match parse_opts(args, initial_lang) {
        Ok(o) => o,
        Err(e) => return usage_error(&e, lang),
    };
    let lang = opts.lang;
    if opts.help {
        out!("{}", help_text(lang));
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
    if let Err(e) = reject_unsupported(&opts, cmd, allowed, lang) {
        return usage_error(&e, lang);
    }
    if opts.fail_on_regression && opts.baseline.is_none() {
        return usage_error(
            lang.pick(
                "--fail-on-regression needs --baseline <file>",
                "--fail-on-regression 需要 --baseline <文件>",
            ),
            lang,
        );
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
                return internal_error(
                    lang.pick(
                        "cannot read target list from stdin",
                        "无法从 stdin 读取目标清单",
                    ),
                    lang,
                );
            }
            buf
        } else {
            match std::fs::read_to_string(file) {
                Ok(t) => t,
                Err(e) => {
                    return internal_error(
                        &match lang {
                            Lang::Zh => format!("无法读取 --file {}：{}", file.display(), e),
                            Lang::En => {
                                format!("cannot read --file {}: {}", file.display(), e)
                            }
                        },
                        lang,
                    )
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
        return usage_error(
            lang.pick(
                "probe needs a command, e.g. `pipefit probe git`",
                "probe 需要一个命令，如 `pipefit probe git`",
            ),
            lang,
        );
    }
    if badge_only && targets.len() > 1 {
        return usage_error(
            lang.pick("badge takes exactly one command", "badge 只接受一个命令"),
            lang,
        );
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
                return usage_error(
                    &match lang {
                        Lang::Zh => format!("{} 需要恰好一个目标", flag),
                        Lang::En => format!("{} needs exactly one target", flag),
                    },
                    lang,
                );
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
            eprintln!(
                "{}: {}",
                lang.pick("error", "错误"),
                match lang {
                    Lang::Zh => format!("无法运行 `{}`：{}", target, err),
                    Lang::En => format!("cannot run `{}`: {}", target, err),
                }
            );
            return ExitCode::from(2);
        }
        let score = effective_score(report, opts.ruleset_v1);
        // --endpoint and --out are independent outputs; honor both
        // instead of letting one silently swallow the other.
        if let Some(path) = &opts.endpoint {
            if let Err(e) = std::fs::write(path, badge_endpoint_json(report, score)) {
                eprintln!(
                    "{}: {}",
                    lang.pick("error", "错误"),
                    match lang {
                        Lang::Zh => format!("无法写入 {}：{}", path.display(), e),
                        Lang::En => format!("cannot write {}: {}", path.display(), e),
                    }
                );
                return ExitCode::from(3); // IO failure, not a verdict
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
                    eprintln!(
                        "{}: {}",
                        lang.pick("error", "错误"),
                        match lang {
                            Lang::Zh => format!("无法写入 {}：{}", path.display(), e),
                            Lang::En => format!("cannot write {}: {}", path.display(), e),
                        }
                    );
                    return ExitCode::from(3); // IO failure, not a verdict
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
        (Some(path), false) => {
            match compute_baseline_diff(&reports[0], path, opts.ruleset_v1, lang) {
                Ok(diff) => Some(diff),
                Err(e) => {
                    return match e.strip_prefix("\u{1}io:") {
                        Some(msg) => internal_error(msg, lang),
                        None => usage_error(&e, lang),
                    }
                }
            }
        }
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
                Some(err) => outln!(
                    "{:>2}. {:<24}  {}  {}",
                    i + 1,
                    r.target,
                    lang.pick("ERROR", "错误"),
                    err
                ),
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
            eprintln!(
                "{}: {}",
                lang.pick("error", "错误"),
                match lang {
                    Lang::Zh => format!("无法运行 `{}`：{}", r.target, err),
                    Lang::En => format!("cannot run `{}`: {}", r.target, err),
                }
            );
        }
    }
    if any_spawn_error {
        return ExitCode::from(2);
    }

    if let Some(path) = &opts.badge {
        let svg = badge_svg(effective_score(&reports[0], opts.ruleset_v1));
        if let Err(e) = std::fs::write(path, svg) {
            eprintln!(
                "{}: {}",
                lang.pick("error", "错误"),
                match lang {
                    Lang::Zh => format!("无法写入徽章 {}：{}", path.display(), e),
                    Lang::En => format!("cannot write badge {}: {}", path.display(), e),
                }
            );
            return ExitCode::from(3); // IO failure, not a verdict
        }
    }
    if let Some(path) = &opts.endpoint {
        let endpoint =
            badge_endpoint_json(&reports[0], effective_score(&reports[0], opts.ruleset_v1));
        if let Err(e) = std::fs::write(path, endpoint) {
            eprintln!(
                "{}: {}",
                lang.pick("error", "错误"),
                match lang {
                    Lang::Zh => format!("无法写入 endpoint {}：{}", path.display(), e),
                    Lang::En => format!("cannot write endpoint {}: {}", path.display(), e),
                }
            );
            return ExitCode::from(3); // IO failure, not a verdict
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
                match lang {
                    Lang::Zh => eprintln!(
                        "pipefit 门禁：{} 分数 {} 低于 --fail-under {}",
                        r.target,
                        effective_score(r, opts.ruleset_v1),
                        threshold
                    ),
                    Lang::En => eprintln!(
                        "pipefit gate: {} score {} is below --fail-under {}",
                        r.target,
                        effective_score(r, opts.ruleset_v1),
                        threshold
                    ),
                }
            }
            return ExitCode::from(1);
        }
    }
    if regression && opts.fail_on_regression {
        eprintln!(
            "{}",
            lang.pick(
                "pipefit gate: score regressed against baseline",
                "pipefit 门禁：分数较基线下降"
            )
        );
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}

fn validation_json(dir: &Path, v: &skill::Validation, strict: bool) -> String {
    let mut s = String::new();
    s.push_str("{\n");
    s.push_str(&format!(
            "  \"tool\": \"pipefit\",\n  \"skill_dir\": \"{}\",\n  \"name\": {},\n  \"ok\": {},\n  \"strict\": {},\n  \"errors\": {},\n  \"warnings\": {},\n  \"infos\": {},\n  \"files\": {},\n  \"findings\": [\n",
            json_escape(&dir.display().to_string()),
            v.name
                .as_ref()
                .map(|n| format!("\"{}\"", json_escape(n)))
                .unwrap_or_else(|| "null".to_string()),
            // Under --strict, ok is the gate result: warnings fail.
            v.ok() && (!strict || v.warnings() == 0),
            strict,
            v.errors(),
            v.warnings(),
            v.infos(),
            v.files.len()
        ));
    for (i, f) in v.findings.iter().enumerate() {
        s.push_str(&format!(
                "    {{\"severity\": \"{}\", \"code\": \"{}\", \"file\": \"{}\", \"message\": \"{}\", \"message_zh\": \"{}\", \"fix\": \"{}\", \"fix_zh\": \"{}\", \"docs\": \"{}\"}}{}\n",
                f.severity.as_str(),
                f.code,
                json_escape(&f.file),
                json_escape(&f.message),
                json_escape(&f.message_zh),
                json_escape(f.fix),
                json_escape(f.fix_zh),
                f.docs,
                if i + 1 == v.findings.len() { "" } else { "," }
            ));
    }
    s.push_str("  ]\n}");
    s
}

fn print_validation(dir: &Path, v: &skill::Validation, json: bool, lang: Lang, strict: bool) {
    if json {
        outln!("{}", validation_json(dir, v, strict));
        return;
    }
    match lang {
        Lang::Zh => outln!(
            "pipefit skill 体检: {} (name: {})",
            dir.display(),
            v.name.as_deref().unwrap_or("<缺失>")
        ),
        Lang::En => outln!(
            "pipefit skill validate: {} (name: {})",
            dir.display(),
            v.name.as_deref().unwrap_or("<missing>")
        ),
    }
    if let Some(d) = &v.description {
        outln!("{}: {}", lang.pick("description", "描述"), sanitize(d));
    }
    for f in &v.findings {
        outln!(
            "[{} {}] {}: {}",
            match (lang, &f.severity) {
                (Lang::Zh, Severity::Error) => "严重",
                (Lang::Zh, Severity::Warning) => "警告",
                (Lang::Zh, Severity::Info) => "提示",
                (_, Severity::Error) => "ERROR",
                (_, Severity::Warning) => "WARN ",
                (_, Severity::Info) => "INFO ",
            },
            f.code,
            f.file,
            lang.pick(&f.message, &f.message_zh)
        );
        outln!(
            "  {}: {}",
            lang.pick("fix", "修复建议"),
            lang.pick(f.fix, f.fix_zh)
        );
        outln!("  docs: {}", f.docs);
    }
    match lang {
        Lang::Zh => outln!(
            "{} 个文件，{} 个严重，{} 个警告，{} 个提示 -> {}",
            v.files.len(),
            v.errors(),
            v.warnings(),
            v.infos(),
            if v.ok() && (!strict || v.warnings() == 0) {
                "通过"
            } else if strict && v.ok() {
                "未通过（--strict：警告也算失败）"
            } else {
                "未通过"
            }
        ),
        Lang::En => outln!(
            "{} files, {} errors, {} warnings, {} infos -> {}",
            v.files.len(),
            v.errors(),
            v.warnings(),
            v.infos(),
            if v.ok() && (!strict || v.warnings() == 0) {
                "OK"
            } else if strict && v.ok() {
                "FAILED (--strict: warnings fail)"
            } else {
                "FAILED"
            }
        ),
    }
}

fn cmd_skill(args: &[String], initial_lang: Lang) -> ExitCode {
    let lang = Lang::scan_args(args).unwrap_or(initial_lang);
    // `--lang` may sit before the subcommand too
    // (`skill --lang zh validate <dir>`); strip those pairs so the
    // subcommand is first again. Later ones go through parse_opts.
    let mut rest: Vec<String> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        if rest.is_empty() && args[i] == "--lang" && i + 1 < args.len() {
            i += 2;
            continue;
        }
        if rest.is_empty() && args[i].starts_with("--lang=") {
            i += 1;
            continue;
        }
        rest.push(args[i].clone());
        i += 1;
    }
    let Some(sub) = rest.first().cloned() else {
        return usage_error(
            lang.pick(
                "skill needs a subcommand: validate | fix | pack | verify",
                "skill 需要子命令：validate | fix | pack | verify",
            ),
            lang,
        );
    };
    if matches!(sub.as_str(), "-h" | "--help" | "help") {
        out!("{}", help_text(lang));
        return ExitCode::SUCCESS;
    }
    if !matches!(sub.as_str(), "validate" | "fix" | "pack" | "verify") {
        return usage_error(
            &match lang {
                Lang::Zh => format!(
                    "未知 skill 子命令 `{}`（validate | fix | pack | verify）",
                    sub
                ),
                Lang::En => {
                    format!(
                        "unknown skill subcommand `{}` (validate | fix | pack | verify)",
                        sub
                    )
                }
            },
            lang,
        );
    }
    let opts = match parse_opts(&rest[1..], lang) {
        Ok(o) => o,
        Err(e) => return usage_error(&e, lang),
    };
    let lang = opts.lang;
    if opts.help {
        out!("{}", help_text(lang));
        return ExitCode::SUCCESS;
    }
    // --strict gates on warnings for validate/pack; verify has no
    // warning level, so it rejects the flag instead of ignoring it.
    let allowed: &[&str] = match sub.as_str() {
        "pack" => &[
            "--help",
            "--json",
            "--out",
            "--no-color",
            "--lang",
            "--strict",
        ],
        "validate" => &["--help", "--json", "--no-color", "--lang", "--strict"],
        "fix" => &["--help", "--json", "--no-color", "--lang", "--apply"],
        _ => &["--help", "--json", "--no-color", "--lang"],
    };
    if let Err(e) = reject_unsupported(&opts, &format!("skill {}", sub), allowed, lang) {
        return usage_error(&e, lang);
    }
    let Some(target) = opts.positional.first() else {
        return usage_error(
            &match lang {
                Lang::Zh => format!("skill {} 需要一个路径", sub),
                Lang::En => format!("skill {} needs a path", sub),
            },
            lang,
        );
    };
    // Never silently ignore an extra path: pack/verify take exactly
    // one path. Validate lints every directory given (a skills repo
    // in one CI step), so extra paths there are the point.
    if sub != "validate" {
        if let Some(extra) = opts.positional.get(1) {
            return usage_error(
                &match lang {
                    Lang::Zh => format!("skill {} 只接受一个路径，多了 `{}`", sub, extra),
                    Lang::En => {
                        format!(
                            "skill {} takes exactly one path, got extra `{}`",
                            sub, extra
                        )
                    }
                },
                lang,
            );
        }
    }
    match sub.as_str() {
        "validate" => {
            // One or many skill folders: `validate skills/*` lints a
            // whole skills repo in one CI step. Single-dir output is
            // unchanged; many dirs wrap the same per-dir objects in
            // a results[] envelope (JSON) or per-dir blocks plus a
            // summary line (human).
            let results: Vec<(PathBuf, skill::Validation)> = opts
                .positional
                .iter()
                .map(|t| {
                    let dir = PathBuf::from(t);
                    let v = validate_skill(&dir);
                    (dir, v)
                })
                .collect();
            let gate_ok = |v: &skill::Validation| v.ok() && (!opts.strict || v.warnings() == 0);
            let all_ok = results.iter().all(|(_, v)| gate_ok(v));
            if opts.json && results.len() > 1 {
                let inner: Vec<String> = results
                    .iter()
                    .map(|(dir, v)| validation_json(dir, v, opts.strict))
                    .collect();
                outln!(
                    "{{\n  \"tool\": \"pipefit\",\n  \"ok\": {},\n  \"strict\": {},\n  \"results\": [{}\n  ]\n}}",
                    all_ok,
                    opts.strict,
                    inner.join(",")
                );
            } else {
                for (i, (dir, v)) in results.iter().enumerate() {
                    if i > 0 {
                        outln!("");
                    }
                    print_validation(dir, v, opts.json, lang, opts.strict);
                }
                if results.len() > 1 {
                    let passed = results.iter().filter(|(_, v)| gate_ok(v)).count();
                    match lang {
                        Lang::Zh => outln!(
                            "汇总：{} 个 skill，{} 个通过，{} 个未通过",
                            results.len(),
                            passed,
                            results.len() - passed
                        ),
                        Lang::En => outln!(
                            "summary: {} skills, {} passed, {} failed",
                            results.len(),
                            passed,
                            results.len() - passed
                        ),
                    }
                }
            }
            if all_ok {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        "fix" => {
            // Dry-run by default: print the diff, write nothing.
            // --apply is the explicit confirmation that writes, via
            // a same-directory temp file + rename so a crash cannot
            // leave a half-written SKILL.md. Exit 1 while repairs
            // are pending (dry-run) or nothing safe can be done;
            // 0 when clean or applied; 3 on IO failure.
            let dir = Path::new(target);
            let plan = match skill::plan_skill_fix(dir) {
                Ok(plan) => plan,
                Err(skill::FixError::Io(en, zh)) => {
                    return internal_error(lang.pick(&en, &zh), lang);
                }
                Err(skill::FixError::Unfixable(en, zh)) => {
                    if opts.json {
                        outln!(
                            "{{\"tool\": \"pipefit\", \"command\": \"skill fix\", \"skill_dir\": \"{}\", \"ok\": false, \"applied\": false, \"dry_run\": {}, \"changes\": [], \"notes\": [{{\"detail\": \"{}\", \"detail_zh\": \"{}\"}}], \"diff\": \"\"}}",
                            json_escape(target),
                            !opts.apply,
                            json_escape(&en),
                            json_escape(&zh)
                        );
                    } else {
                        eprintln!("{}: {}", lang.pick("error", "错误"), lang.pick(&en, &zh));
                    }
                    return ExitCode::from(1);
                }
            };
            let mut applied = false;
            if opts.apply && plan.changed {
                let skill_md = dir.join("SKILL.md");
                let tmp = dir.join(format!(".SKILL.md.pipefit-tmp-{}", std::process::id()));
                let write_result = (|| -> std::io::Result<()> {
                    // create_new: never follow a pre-planted symlink
                    // or clobber an existing file at the temp path.
                    use std::io::Write as _;
                    let mut f = std::fs::OpenOptions::new()
                        .write(true)
                        .create_new(true)
                        .open(&tmp)?;
                    f.write_all(plan.new_text.as_bytes())?;
                    drop(f);
                    if let Ok(meta) = std::fs::metadata(&skill_md) {
                        let _ = std::fs::set_permissions(&tmp, meta.permissions());
                    }
                    std::fs::rename(&tmp, &skill_md)
                })();
                if let Err(e) = write_result {
                    let _ = std::fs::remove_file(&tmp);
                    return internal_error(
                        &match lang {
                            Lang::Zh => format!("无法写入 {}：{}", skill_md.display(), e),
                            Lang::En => format!("cannot write {}: {}", skill_md.display(), e),
                        },
                        lang,
                    );
                }
                applied = true;
            }
            if opts.json {
                let changes: Vec<String> = plan
                    .changes
                    .iter()
                    .map(|c| {
                        format!(
                            "{{\"kind\": \"{}\", \"code\": \"{}\", \"detail\": \"{}\", \"detail_zh\": \"{}\"}}",
                            c.kind,
                            c.code,
                            json_escape(&c.detail),
                            json_escape(&c.detail_zh)
                        )
                    })
                    .collect();
                let notes: Vec<String> = plan
                    .notes
                    .iter()
                    .map(|(en, zh)| {
                        format!(
                            "{{\"detail\": \"{}\", \"detail_zh\": \"{}\"}}",
                            json_escape(en),
                            json_escape(zh)
                        )
                    })
                    .collect();
                outln!(
                    "{{\"tool\": \"pipefit\", \"command\": \"skill fix\", \"skill_dir\": \"{}\", \"ok\": {}, \"applied\": {}, \"dry_run\": {}, \"changed\": {}, \"changes\": [{}], \"notes\": [{}], \"diff\": \"{}\"}}",
                    json_escape(target),
                    !plan.changed || applied,
                    applied,
                    !opts.apply,
                    plan.changed,
                    changes.join(", "),
                    notes.join(", "),
                    json_escape(&plan.diff)
                );
            } else {
                match lang {
                    Lang::Zh => outln!(
                        "pipefit skill fix{}: {}",
                        if opts.apply {
                            ""
                        } else {
                            "（dry-run 预览，未落盘）"
                        },
                        target
                    ),
                    Lang::En => outln!(
                        "pipefit skill fix{}: {}",
                        if opts.apply {
                            ""
                        } else {
                            " (dry-run preview, nothing written)"
                        },
                        target
                    ),
                }
                for c in &plan.changes {
                    outln!(
                        "  [{} {}] {}",
                        c.code,
                        c.kind,
                        lang.pick(&c.detail, &c.detail_zh)
                    );
                }
                for (en, zh) in &plan.notes {
                    outln!("  {}: {}", lang.pick("note", "提示"), lang.pick(en, zh));
                }
                if plan.changed {
                    out!("{}", plan.diff);
                    outln!(
                        "{}",
                        lang.pick(
                            "(frontmatter only; body unchanged byte-for-byte)",
                            "（仅 frontmatter；正文逐字节不变）"
                        )
                    );
                }
                match (lang, plan.changed, applied) {
                    (Lang::Zh, false, _) => outln!("无需修复。"),
                    (Lang::En, false, _) => outln!("nothing to fix."),
                    (Lang::Zh, true, true) => {
                        outln!(
                            "已落盘 {} 项修复。建议再跑 skill validate 复核。",
                            plan.changes.len()
                        )
                    }
                    (Lang::En, true, true) => outln!(
                        "applied {} repair(s). Re-run skill validate to confirm.",
                        plan.changes.len()
                    ),
                    (Lang::Zh, true, false) => {
                        outln!(
                            "{} 项修复待确认：看过 diff 后加 --apply 落盘。",
                            plan.changes.len()
                        )
                    }
                    (Lang::En, true, false) => outln!(
                        "{} repair(s) pending: review the diff, then re-run with --apply to write.",
                        plan.changes.len()
                    ),
                }
            }
            if !plan.changed || applied {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        "pack" => {
            let dir = Path::new(target);
            let v = validate_skill(dir);
            if !v.ok() || (opts.strict && v.warnings() > 0) {
                print_validation(dir, &v, opts.json, lang, opts.strict);
                eprintln!(
                    "{}: {}",
                    lang.pick("error", "错误"),
                    if v.ok() {
                        lang.pick(
                            "refusing to pack a skill with warnings (--strict)",
                            "拒绝打包带警告的 skill（--strict）",
                        )
                    } else {
                        lang.pick(
                            "refusing to pack a skill with validation errors",
                            "拒绝打包有严重问题的 skill",
                        )
                    }
                );
                return ExitCode::from(1);
            }
            let (zip, _manifest) = match pack_skill(dir, &v) {
                Ok(z) => z,
                Err(e) => {
                    eprintln!(
                        "{}: {}",
                        lang.pick("error", "错误"),
                        if lang.is_zh() {
                            skill::localize_problem(&e)
                        } else {
                            e
                        }
                    );
                    return ExitCode::from(3); // IO failure, not a verdict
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
                eprintln!(
                    "{}: {}",
                    lang.pick("error", "错误"),
                    match lang {
                        Lang::Zh => format!("无法写入 {}：{}", out.display(), e),
                        Lang::En => format!("cannot write {}: {}", out.display(), e),
                    }
                );
                return ExitCode::from(3); // IO failure, not a verdict
            }
            let hash = sha256::sha256_hex(&zip);
            if opts.json {
                outln!(
                    "{{\"tool\": \"pipefit\", \"packed\": \"{}\", \"bytes\": {}, \"sha256\": \"{}\", \"files\": {}, \"warnings\": {}, \"infos\": {}}}",
                    json_escape(&out.display().to_string()),
                    zip.len(),
                    hash,
                    v.files.len(),
                    v.warnings(),
                    v.infos()
                );
            } else {
                match lang {
                    Lang::Zh => outln!(
                        "已打包 {} 个文件（{} 个警告）-> {}（{} 字节）",
                        v.files.len(),
                        v.warnings(),
                        out.display(),
                        zip.len()
                    ),
                    Lang::En => outln!(
                        "packed {} files ({} warnings) -> {} ({} bytes)",
                        v.files.len(),
                        v.warnings(),
                        out.display(),
                        zip.len()
                    ),
                }
                outln!("sha256: {}", hash);
            }
            ExitCode::SUCCESS
        }
        "verify" => {
            if let Ok(meta) = std::fs::metadata(target) {
                if meta.len() > 64 * 1024 * 1024 {
                    eprintln!(
                        "{}: {}",
                        lang.pick("error", "错误"),
                        match lang {
                            Lang::Zh => {
                                format!("包太大（{} 字节，最多 64 MiB）", meta.len())
                            }
                            Lang::En => {
                                format!("pack too large ({} bytes, max 64 MiB)", meta.len())
                            }
                        }
                    );
                    return ExitCode::from(1);
                }
            }
            let bytes = match std::fs::read(target) {
                Ok(b) => b,
                Err(e) => {
                    eprintln!(
                        "{}: {}",
                        lang.pick("error", "错误"),
                        match lang {
                            Lang::Zh => format!("无法读取 {}：{}", target, e),
                            Lang::En => format!("cannot read {}: {}", target, e),
                        }
                    );
                    return ExitCode::from(3); // IO failure, not a verdict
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
                let problems_zh: Vec<String> = report
                    .problems
                    .iter()
                    .map(|p| format!("\"{}\"", json_escape(&skill::localize_problem(p))))
                    .collect();
                outln!(
                    "{{\"tool\": \"pipefit\", \"pack\": \"{}\", \"ok\": {}, \"files_checked\": {}, \"problems\": [{}], \"problems_zh\": [{}]}}",
                    json_escape(target),
                    ok,
                    report.files_checked,
                    problems.join(", "),
                    problems_zh.join(", ")
                );
            } else if ok {
                match lang {
                    Lang::Zh => outln!(
                        "验证通过: {}（{} 个文件，哈希全部匹配）",
                        target,
                        report.files_checked
                    ),
                    Lang::En => outln!(
                        "verify OK: {} ({} files, all hashes match)",
                        target,
                        report.files_checked
                    ),
                }
            } else {
                for p in &report.problems {
                    outln!(
                        "[{}] {}",
                        lang.pick("ERROR", "严重"),
                        if lang.is_zh() {
                            skill::localize_problem(p)
                        } else {
                            p.clone()
                        }
                    );
                }
                match lang {
                    Lang::Zh => outln!("验证未通过: {} 个问题", report.problems.len()),
                    Lang::En => outln!("verify FAILED: {} problem(s)", report.problems.len()),
                }
            }
            if ok {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        other => usage_error(
            &match lang {
                Lang::Zh => format!("未知 skill 子命令 `{}`（validate | pack | verify）", other),
                Lang::En => {
                    format!(
                        "unknown skill subcommand `{}` (validate | fix | pack | verify)",
                        other
                    )
                }
            },
            lang,
        ),
    }
}

/// Strip leading `--lang <v>` / `--lang=<v>` pairs (explicit
/// language may precede the command: `pipefit --lang zh probe git`).
/// Returns (language, remaining args). An invalid leading value is
/// reported by the caller via the returned error string.
fn strip_leading_lang(args: &[String]) -> (Lang, Vec<String>, Option<String>) {
    let mut lang = Lang::detect();
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--lang" {
            match args.get(i + 1) {
                Some(v) => match Lang::parse(v) {
                    Some(parsed) => lang = parsed,
                    None => {
                        return (
                            lang,
                            args[i..].to_vec(),
                            Some(
                                lang.pick("--lang must be en or zh", "--lang 只能是 en 或 zh")
                                    .to_string(),
                            ),
                        )
                    }
                },
                None => {
                    return (
                        lang,
                        args[i..].to_vec(),
                        Some(
                            lang.pick("--lang needs a value", "--lang 需要一个值")
                                .to_string(),
                        ),
                    )
                }
            }
            i += 2;
        } else if let Some(v) = args[i].strip_prefix("--lang=") {
            match Lang::parse(v) {
                Some(parsed) => lang = parsed,
                None => {
                    return (
                        lang,
                        args[i..].to_vec(),
                        Some(
                            lang.pick("--lang must be en or zh", "--lang 只能是 en 或 zh")
                                .to_string(),
                        ),
                    )
                }
            }
            i += 1;
        } else {
            break;
        }
    }
    (lang, args[i..].to_vec(), None)
}

/// True when every remaining arg is a `--lang` pair (so
/// `--help --lang zh` is help, not a usage error).
fn only_lang_args(args: &[String]) -> bool {
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--lang" && i + 1 < args.len() && Lang::parse(&args[i + 1]).is_some() {
            i += 2;
        } else if args[i]
            .strip_prefix("--lang=")
            .map(|v| Lang::parse(v).is_some())
            .unwrap_or(false)
        {
            i += 1;
        } else {
            return false;
        }
    }
    true
}

fn main() -> ExitCode {
    // Last-resort guard: an unexpected panic is an internal error
    // (exit 3) with a graceful message, never an abort or a raw
    // backtrace dump. Production code is unwrap/expect/panic-free
    // by lint; this covers indexing/arithmetic surprises on
    // hostile input. (panic = "unwind", not "abort".)
    std::panic::set_hook(Box::new(|_| {
        eprintln!(
            "pipefit: internal error (unexpected panic); please report it at https://github.com/xiaoyuzhou21/pipefit/issues"
        );
    }));
    match std::panic::catch_unwind(run) {
        Ok(code) => code,
        Err(_) => ExitCode::from(3),
    }
}

fn run() -> ExitCode {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let (lang, args, lang_error) = strip_leading_lang(&raw);
    if let Some(e) = lang_error {
        return usage_error(&e, lang);
    }
    // Explicit --lang anywhere after the command also counts for
    // top-level help/errors (`pipefit --help --lang zh`).
    let lang = Lang::scan_args(&args).unwrap_or(lang);
    match args.first().map(|s| s.as_str()) {
        None => usage_error(lang.pick("no command given", "没有给出命令"), lang),
        // Extra arguments are never silently ignored, including
        // after --help/--version (`pipefit --version extra` used
        // to exit 0 as if `extra` had been understood). `--lang`
        // pairs are the one exception: they only pick the language.
        Some(flag @ ("--help" | "-h" | "help" | "--version" | "-V" | "version"))
            if args.len() > 1 && !only_lang_args(&args[1..]) =>
        {
            usage_error(
                &match lang {
                    Lang::Zh => format!("`{}` 不接受额外参数", flag),
                    Lang::En => format!("`{}` takes no extra arguments", flag),
                },
                lang,
            )
        }
        Some("--help") | Some("-h") | Some("help") => {
            out!("{}", help_text(lang));
            ExitCode::SUCCESS
        }
        Some("--version") | Some("-V") | Some("version") => {
            outln!("pipefit {}", VERSION);
            ExitCode::SUCCESS
        }
        Some("probe") => cmd_probe(&args[1..], false, lang),
        Some("badge") => cmd_probe(&args[1..], true, lang),
        Some("skill") => cmd_skill(&args[1..], lang),
        Some("describe") => {
            // Re-inject the resolved language: leading --lang was
            // stripped above, describe parses its own flags.
            let mut rest: Vec<String> = vec!["--lang".into(), lang.code().into()];
            rest.extend(args[1..].iter().cloned());
            describe::cli::run_cli(&rest)
        }
        Some("mcp") => {
            let rest = &args[1..];
            if rest.is_empty() || only_lang_args(rest) {
                ExitCode::from(mcp::serve(lang) as u8)
            } else if matches!(
                rest.first().map(|s| s.as_str()),
                Some("-h" | "--help" | "help")
            ) && only_lang_args(&rest[1..])
            {
                out!("{}", help_text(lang));
                ExitCode::SUCCESS
            } else {
                usage_error(
                    &match lang {
                        Lang::Zh => format!("mcp 不接受参数，拿到的是 `{}`", rest[0]),
                        Lang::En => format!("mcp takes no arguments, got `{}`", rest[0]),
                    },
                    lang,
                )
            }
        }
        Some(other) => usage_error(
            &match lang {
                Lang::Zh => format!("未知命令 `{}`", other),
                Lang::En => format!("unknown command `{}`", other),
            },
            lang,
        ),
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
            HELP_EN.chars().count() <= 4500,
            "help is {} chars",
            HELP_EN.chars().count()
        );
        assert!(HELP_EN.lines().count() <= 100);
        assert!(HELP_ZH.chars().count() <= 4500);
        assert!(HELP_ZH.lines().count() <= 100);
    }
    #[test]
    fn own_help_advertises_json() {
        assert!(HELP_EN.contains("--json"));
        assert!(HELP_ZH.contains("--json"));
        assert!(HELP_EN.contains("Usage:"));
        assert!(HELP_ZH.contains("用法"));
        assert!(HELP_EN.contains("Examples:"));
        assert!(HELP_ZH.contains("示例"));
    }
}
