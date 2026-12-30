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

mod config;
#[allow(dead_code)] // merged descfit API surface; some helpers only used by tests
mod describe;
#[cfg(test)]
mod fuzz_tests;
mod hostexec;
mod i18n;
mod init;
mod json;
mod mcp;
mod probe;
mod sha256;
mod skill;
mod skilltest;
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
  skill validate <dir>...  Lint skill folder(s)
  skill audit <dir>...     Pre-install audit (strict + lock pin)
  skill fix <dir>       Preview frontmatter repairs (dry-run diff;
                        --apply writes; body untouched)
  skill pack <dir>      Pack a skill deterministically (SHA-256 manifest)
  skill verify <zip>    Verify a packed skill against its manifest
  skill test <dir>... --cases <file.yaml>
                        Simulated trigger regression (offline sim;
                        not a measured host trigger rate)
  skill lock <dir>      Write skill.lock (file hashes, rules,
                        allowed tools); --check verifies drift
  describe [check|scan|simulate|mcp|stress]  Listing bill
  init [dir]          One-command setup (Action/cases/lock/pre-commit)

Options:
  --json              Machine JSON report
  --format <f>        validate: human|json|sarif|github
  --fail-under <n>    CI gate: exit 1 if score below n
  --file <list>       Targets from file, one per line
  --baseline <file>   Compare vs previous --json report
  --fail-on-regression  With --baseline: exit 1 on score drop
  --fix               Print fix snippets for lost points
  --apply             skill fix: write repairs (else dry-run)
  --strict            validate/pack: warnings also fail
  --config <file>     validate/pack: team config pipefit.toml
  --no-config         Skill validate/pack: ignore any pipefit.toml
  --cases <file.yaml> skill test/lock: trigger test cases file
  --host <h>          skill test: claude-code | codex | both (default both)
  --context <n>       skill test: host context window (200k, 1m, unknown)
  --host-run <file>     skill test: recorded host runs; deviation
  --fail-on-deviation Exit 1 on any sim-vs-host deviation
  --evidence-out <f>  skill test: evidence/1 JSON
  --record <file.yaml>  skill test: host-run template from --cases
  --host-exec <h>     skill test: AUTOMATIC host regression — run
                        local claude-code|codex per case, isolated
                        temp workspace (opt-in; may spend quota).
                        Plus --host-bin/--host-cmd <tmpl>/--host-model
                        /--host-timeout <s>/--host-out/--host-isolated-home
                        /--repeat <1-100>/--host-min-pass-rate <0-1>
                        /--host-enterprise (isolated HOME, scrubbed env,
                        read-only; still not a sandbox)
  --check             skill lock: verify against existing skill.lock
  --agent/--model <v> lock audit pin (+versions/permission/network/
                        --regression/--max-regression-age-days)
  --mode/--skill-dir/--force  init options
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

Default probes only: --help/-h, --version/-V, one invalid flag (3s
timeout, closed stdin, capped output). Sole exception: explicit
`skill test --host-exec` runs your local host per case, isolated.

Examples:
  pipefit probe git
  pipefit probe ./my-cli --fail-under 80 --fix --lang zh
  pipefit skill validate ./my-skill --json
  pipefit skill pack ./my-skill --out my-skill.zip
  pipefit skill test ./my-skill --cases skill-tests.yaml
  pipefit skill test ./my-skill --cases skill-tests.yaml --host-exec codex
  pipefit skill lock ./my-skill --check

Environment: LANG/LC_ALL (zh = Chinese unless --lang), NO_COLOR.

Exit codes:
  0  ok / gate passed   1  findings or gate failed
  2  usage error        3  internal/IO failure, or --host-exec host
     missing/not logged in/timed out (environment, not a verdict)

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
  skill audit <目录>...     安装前审计（严格 + lock 钉）
  skill fix <目录>      预览 frontmatter 修复 diff（默认 dry-run 不落盘；
                        加 --apply 才写；正文永不触碰）
  skill pack <目录>      确定性打包 skill（SHA-256 清单）
  skill verify <zip>    按清单验证打包好的 skill
  skill test <目录>... --cases <文件.yaml>
                        触发回归模拟测试（离线词法模拟，基于宿主
                        清单可见文本；不是实测宿主触发率）
  skill lock <目录>     写 skill.lock（文件哈希/规则/允许工具）；
                        --check 校验漂移
  describe [check|scan|simulate|mcp|stress]  技能/MCP 清单可见性账单（原 descfit 并入）
  init [目录]         一键接入：Action（static|sim|host）/用例/lock/pre-commit/SARIF

选项 Options:
  --json              机读 JSON 报告
  --format <格式>     validate：human|json|sarif|github
  --fail-under <n>    CI 门禁：任一分数低于 n 时以 1 退出
  --file <清单>       从文件读目标，每行一个（# 为注释）
  --baseline <文件>   与之前的 --json 报告对比（diff）
  --fail-on-regression  配合 --baseline：分数下降时以 1 退出
  --fix               打印可直接复制的修复片段（补回丢的分）
  --apply             仅 skill fix：把预览的修复写盘（不加则只出 diff
                        预览，有待修复项时退出码 1）
  --strict            skill validate/pack：警告也算失败（CI 门禁）
  --config <文件>     skill validate/pack：团队配置 pipefit.toml
                        （默认向上找最近的；见 docs/team-config.md）
  --no-config         skill validate/pack：忽略任何 pipefit.toml
  --cases <文件.yaml> skill test/lock：触发测试用例文件
  --host <h>          skill test：claude-code | codex | both（默认 both）
  --context <n>       skill test：宿主上下文窗口（200k、1m、unknown）
  --host-run <文件>     skill test：真实宿主实测记录
                        （pipefit-host-run/1，YAML/JSON）；偏差
                        报告，实测与模拟分开标注
  --fail-on-deviation/--evidence-out <文件> 偏差门禁/evidence 证据
                        偏差时以 1 退出
  --record <文件.yaml>  skill test：按 --cases 生成宿主记录骨架
                        （只是模板，不跑宿主）
  --host-exec <h>     skill test：自动宿主回归——pipefit 亲自调用本机
                        claude-code|codex，在隔离临时工作区逐条跑用例
                        （显式 opt-in；可能消耗宿主模型额度）。配套：
                        --host-bin <路径> --host-cmd <模板>
                        --host-model <id> --host-timeout <秒=180>
                        --host-out <文件> --host-isolated-home
                        --host-repeat/--repeat <1-100> --host-min-pass-rate <0-1>
                        --host-enterprise（隔离 HOME/环境清洗/只读；
                        仍不是安全沙箱）
  --check             skill lock：对照已有 skill.lock 校验
  --agent/--model <值> lock 审计钉（版本/权限/网络/--regression/过期查）
  --mode/--skill-dir/--force  init 选项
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

默认只运行安全探测（--help/-h、--version/-V、一个无效参数），
每次 3 秒超时、stdin 关闭、输出有上限。唯一例外是显式
`skill test --host-exec`：在隔离临时工作区调用本机宿主逐条跑用例。

示例 Examples:
  pipefit probe git curl ls --json
  pipefit probe ./my-cli --fail-under 80 --fix --lang zh
  pipefit probe ./my-cli --baseline last.json --fail-on-regression
  pipefit badge ./my-cli --out badge.svg
  pipefit skill validate ./my-skill --json   # 体检 Claude Code / Codex 技能包
  pipefit skill fix ./my-skill               # dry-run 预览 diff；加 --apply 落盘
  pipefit skill pack ./my-skill --out my-skill.zip
  pipefit skill test ./my-skill --cases skill-tests.yaml
  pipefit skill lock ./my-skill && pipefit skill lock --check ./my-skill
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
  3  内部或 IO 失败（文件读写失败、MCP 管道断裂、意外内部错误，
     或 --host-exec 宿主缺失/未登录/超时——环境失败，非判定）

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
    format: Option<String>,
    fail_under: Option<u32>,
    badge: Option<PathBuf>,
    endpoint: Option<PathBuf>,
    out: Option<PathBuf>,
    baseline: Option<PathBuf>,
    fail_on_regression: bool,
    fix: bool,
    apply: bool,
    strict: bool,
    cases: Option<PathBuf>,
    host_run: Option<PathBuf>,
    record: Option<PathBuf>,
    host_exec: Option<String>,
    host_bin: Option<String>,
    host_cmd: Option<String>,
    host_model: Option<String>,
    host_timeout: Option<u64>,
    host_out: Option<PathBuf>,
    host_isolated_home: bool,
    host_repeat: Option<u32>,
    host_min_pass_rate: Option<f64>,
    host_enterprise: bool,
    evidence_out: Option<PathBuf>,
    fail_on_deviation: bool,
    host: Option<String>,
    context: Option<String>,
    check: bool,
    agent: Option<String>,
    agent_version: Option<String>,
    model: Option<String>,
    model_version: Option<String>,
    permission_mode: Option<String>,
    network_mode: Option<String>,
    regression: Option<PathBuf>,
    max_regression_age_days: Option<u64>,
    mode: Option<String>,
    skill_dir: Option<PathBuf>,
    force: bool,
    config: Option<PathBuf>,
    no_config: bool,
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
        format: None,
        fail_under: None,
        badge: None,
        endpoint: None,
        out: None,
        baseline: None,
        fail_on_regression: false,
        fix: false,
        apply: false,
        strict: false,
        cases: None,
        host_run: None,
        record: None,
        host_exec: None,
        host_bin: None,
        host_cmd: None,
        host_model: None,
        host_timeout: None,
        host_out: None,
        host_isolated_home: false,
        host_repeat: None,
        host_min_pass_rate: None,
        host_enterprise: false,
        evidence_out: None,
        fail_on_deviation: false,
        host: None,
        context: None,
        check: false,
        agent: None,
        agent_version: None,
        model: None,
        model_version: None,
        permission_mode: None,
        network_mode: None,
        regression: None,
        max_regression_age_days: None,
        mode: None,
        skill_dir: None,
        force: false,
        config: None,
        no_config: false,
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
            "--format" => Some("--format"),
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
            "--cases" => Some("--cases"),
            "--host-run" => Some("--host-run"),
            "--host-exec" => Some("--host-exec"),
            "--host-bin" => Some("--host-bin"),
            "--host-cmd" => Some("--host-cmd"),
            "--host-model" => Some("--host-model"),
            "--host-timeout" => Some("--host-timeout"),
            "--host-out" => Some("--host-out"),
            "--host-isolated-home" => Some("--host-isolated-home"),
            "--host-repeat" | "--repeat" => Some("--host-repeat"),
            "--evidence-out" => Some("--evidence-out"),
            "--host-min-pass-rate" => Some("--host-min-pass-rate"),
            "--host-enterprise" => Some("--host-enterprise"),
            "--record" => Some("--record"),
            "--fail-on-deviation" => Some("--fail-on-deviation"),
            "--host" => Some("--host"),
            "--context" => Some("--context"),
            "--check" => Some("--check"),
            "--agent" => Some("--agent"),
            "--agent-version" => Some("--agent-version"),
            "--model" => Some("--model"),
            "--model-version" => Some("--model-version"),
            "--permission-mode" => Some("--permission-mode"),
            "--network-mode" => Some("--network-mode"),
            "--regression" => Some("--regression"),
            "--max-regression-age-days" => Some("--max-regression-age-days"),
            "--mode" => Some("--mode"),
            "--skill-dir" => Some("--skill-dir"),
            "--force" => Some("--force"),
            "--config" => Some("--config"),
            "--no-config" => Some("--no-config"),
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
            "--format" => {
                let v = take_value(args, &mut i, inline, "--format", lang)?;
                match v.as_str() {
                    "human" | "json" | "sarif" | "github" => opts.format = Some(v),
                    _ => {
                        return Err(lang
                            .pick(
                                "--format must be human, json, sarif or github",
                                "--format 只能是 human、json、sarif 或 github",
                            )
                            .to_string())
                    }
                }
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
            "--cases" => {
                let v = take_value(args, &mut i, inline, "--cases", lang)?;
                opts.cases = Some(PathBuf::from(v));
            }
            "--host-run" => {
                let v = take_value(args, &mut i, inline, "--host-run", lang)?;
                opts.host_run = Some(PathBuf::from(v));
            }
            "--record" => {
                let v = take_value(args, &mut i, inline, "--record", lang)?;
                opts.record = Some(PathBuf::from(v));
            }
            "--fail-on-deviation" => {
                no_value("--fail-on-deviation")?;
                opts.fail_on_deviation = true;
            }
            "--host" => {
                let v = take_value(args, &mut i, inline, "--host", lang)?;
                opts.host = Some(v);
            }
            "--host-exec" => {
                let v = take_value(args, &mut i, inline, "--host-exec", lang)?;
                opts.host_exec = Some(v);
            }
            "--host-bin" => {
                let v = take_value(args, &mut i, inline, "--host-bin", lang)?;
                opts.host_bin = Some(v);
            }
            "--host-cmd" => {
                let v = take_value(args, &mut i, inline, "--host-cmd", lang)?;
                opts.host_cmd = Some(v);
            }
            "--host-model" => {
                let v = take_value(args, &mut i, inline, "--host-model", lang)?;
                opts.host_model = Some(v);
            }
            "--host-timeout" => {
                let v = take_value(args, &mut i, inline, "--host-timeout", lang)?;
                let n = v.parse::<u64>().ok().filter(|n| (1..=3600).contains(n));
                match n {
                    Some(n) => opts.host_timeout = Some(n),
                    None => {
                        return Err(match lang {
                            Lang::Zh => format!("--host-timeout 必须是 1-3600 秒，拿到 `{v}`"),
                            Lang::En => {
                                format!("--host-timeout must be 1-3600 seconds, got `{v}`")
                            }
                        })
                    }
                }
            }
            "--host-out" => {
                let v = take_value(args, &mut i, inline, "--host-out", lang)?;
                opts.host_out = Some(PathBuf::from(v));
            }
            "--host-isolated-home" => {
                no_value("--host-isolated-home")?;
                opts.host_isolated_home = true;
            }
            "--host-repeat" | "--repeat" => {
                let v = take_value(args, &mut i, inline, "--host-repeat", lang)?;
                match v.parse::<u32>().ok().filter(|n| (1..=100).contains(n)) {
                    Some(n) => opts.host_repeat = Some(n),
                    None => {
                        return Err(match lang {
                            Lang::Zh => format!("--host-repeat/--repeat 必须是 1-100，拿到 `{v}`"),
                            Lang::En => format!("--host-repeat/--repeat must be 1-100, got `{v}`"),
                        })
                    }
                }
            }
            "--evidence-out" => {
                let v = take_value(args, &mut i, inline, "--evidence-out", lang)?;
                opts.evidence_out = Some(PathBuf::from(v));
            }
            "--host-min-pass-rate" => {
                let v = take_value(args, &mut i, inline, "--host-min-pass-rate", lang)?;
                match v.parse::<f64>().ok().filter(|n| (0.0..=1.0).contains(n)) {
                    Some(n) => opts.host_min_pass_rate = Some(n),
                    None => {
                        return Err(match lang {
                            Lang::Zh => {
                                format!("--host-min-pass-rate 必须是 0-1（如 0.8），拿到 `{v}`")
                            }
                            Lang::En => {
                                format!("--host-min-pass-rate must be 0-1 (e.g. 0.8), got `{v}`")
                            }
                        })
                    }
                }
            }
            "--host-enterprise" => {
                no_value("--host-enterprise")?;
                opts.host_enterprise = true;
            }
            "--context" => {
                let v = take_value(args, &mut i, inline, "--context", lang)?;
                opts.context = Some(v);
            }
            "--check" => {
                no_value("--check")?;
                opts.check = true;
            }
            "--agent" => opts.agent = Some(take_value(args, &mut i, inline, "--agent", lang)?),
            "--agent-version" => {
                opts.agent_version =
                    Some(take_value(args, &mut i, inline, "--agent-version", lang)?)
            }
            "--model" => opts.model = Some(take_value(args, &mut i, inline, "--model", lang)?),
            "--model-version" => {
                opts.model_version =
                    Some(take_value(args, &mut i, inline, "--model-version", lang)?)
            }
            "--permission-mode" => {
                opts.permission_mode =
                    Some(take_value(args, &mut i, inline, "--permission-mode", lang)?)
            }
            "--network-mode" => {
                opts.network_mode = Some(take_value(args, &mut i, inline, "--network-mode", lang)?)
            }
            "--regression" => {
                opts.regression = Some(PathBuf::from(take_value(
                    args,
                    &mut i,
                    inline,
                    "--regression",
                    lang,
                )?))
            }
            "--max-regression-age-days" => {
                let v = take_value(args, &mut i, inline, "--max-regression-age-days", lang)?;
                match v.parse::<u64>() {
                    Ok(n) => opts.max_regression_age_days = Some(n),
                    Err(_) => {
                        return Err(match lang {
                            Lang::Zh => {
                                format!("--max-regression-age-days 必须是非负整数，拿到 `{v}`")
                            }
                            Lang::En => {
                                format!("--max-regression-age-days must be a non-negative integer, got `{v}`")
                            }
                        })
                    }
                }
            }
            "--mode" => opts.mode = Some(take_value(args, &mut i, inline, "--mode", lang)?),
            "--skill-dir" => {
                opts.skill_dir = Some(PathBuf::from(take_value(
                    args,
                    &mut i,
                    inline,
                    "--skill-dir",
                    lang,
                )?))
            }
            "--force" => {
                no_value("--force")?;
                opts.force = true;
            }
            "--config" => {
                let v = take_value(args, &mut i, inline, "--config", lang)?;
                opts.config = Some(PathBuf::from(v));
            }
            "--no-config" => {
                no_value("--no-config")?;
                opts.no_config = true;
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

/// Write `text` to `path` atomically: a temp file in the same
/// directory, then rename over the target. A crash or a full
/// disk mid-write must not truncate the previous `--host-out`
/// evidence file into a half-record that later reads as data;
/// either the old file or the complete new one survives. The
/// temp name carries the pid so concurrent runs do not collide,
/// and it is removed on any failure.
fn write_atomically(path: &std::path::Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    let dir = path.parent().filter(|d| !d.as_os_str().is_empty());
    let file_name = path.file_name().ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::InvalidInput, "path has no file name")
    })?;
    let tmp_name = format!(
        ".{}.pipefit-tmp-{}",
        file_name.to_string_lossy(),
        std::process::id()
    );
    let tmp_path = match dir {
        Some(d) => d.join(tmp_name),
        None => std::path::PathBuf::from(tmp_name),
    };
    let result = (|| -> std::io::Result<()> {
        let mut f = std::fs::File::create(&tmp_path)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp_path, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp_path);
    }
    result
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

/// One skill folder after validation + team-config application.
/// `strict` is the effective gate (CLI flag or config), and
/// `config_path` names the pipefit.toml that applied, if any.
struct SkillRun {
    dir: PathBuf,
    validation: skill::Validation,
    strict: bool,
    config_path: Option<String>,
}

impl SkillRun {
    fn gate_ok(&self) -> bool {
        self.validation.ok() && (!self.strict || self.validation.warnings() == 0)
    }
}

fn notices_json(notices: &[config::ConfigNotice]) -> String {
    let items: Vec<String> = notices
        .iter()
        .map(|n| {
            format!(
                "{{\"kind\": \"{}\", \"code\": \"{}\", \"config\": \"{}\", \"message\": \"{}\", \"message_zh\": \"{}\"}}",
                n.kind,
                json_escape(&n.code),
                json_escape(&n.config_path),
                json_escape(&n.message),
                json_escape(&n.message_zh)
            )
        })
        .collect();
    format!("[{}]", items.join(", "))
}

fn validation_json(run: &SkillRun, notices: &[config::ConfigNotice]) -> String {
    let dir = &run.dir;
    let v = &run.validation;
    let strict = run.strict;
    let mut s = String::new();
    s.push_str("{\n");
    s.push_str(&format!(
            "  \"tool\": \"pipefit\",\n  \"skill_dir\": \"{}\",\n  \"name\": {},\n  \"ok\": {},\n  \"strict\": {},\n  \"errors\": {},\n  \"warnings\": {},\n  \"infos\": {},\n  \"suppressed\": {},\n  \"files\": {},\n  \"config\": {},\n  \"findings\": [\n",
            json_escape(&dir.display().to_string()),
            v.name
                .as_ref()
                .map(|n| format!("\"{}\"", json_escape(n)))
                .unwrap_or_else(|| "null".to_string()),
            // ok is the gate result: errors fail, and under
            // --strict (flag or team config) warnings fail too.
            // Suppressed findings never count.
            run.gate_ok(),
            strict,
            v.errors(),
            v.warnings(),
            v.infos(),
            v.suppressed(),
            v.files.len(),
            match &run.config_path {
                Some(path) => format!(
                    "{{\"path\": \"{}\", \"notices\": {}}}",
                    json_escape(path),
                    notices_json(notices)
                ),
                None => "null".to_string(),
            }
        ));
    for (i, f) in v.findings.iter().enumerate() {
        let (suppressed, reason, expires, original) = match &f.config {
            Some(mark) => (
                mark.suppressed,
                format!("\"{}\"", json_escape(&mark.reason)),
                mark.expires
                    .as_ref()
                    .map(|e| format!("\"{}\"", json_escape(e)))
                    .unwrap_or_else(|| "null".into()),
                mark.original_severity
                    .as_ref()
                    .map(|sev| format!("\"{}\"", sev.as_str()))
                    .unwrap_or_else(|| "null".into()),
            ),
            None => (false, "null".into(), "null".into(), "null".into()),
        };
        s.push_str(&format!(
                "    {{\"severity\": \"{}\", \"code\": \"{}\", \"file\": \"{}\", \"message\": \"{}\", \"message_zh\": \"{}\", \"fix\": \"{}\", \"fix_zh\": \"{}\", \"docs\": \"{}\", \"suppressed\": {}, \"config_reason\": {}, \"config_expires\": {}, \"original_severity\": {}, \"source\": {{\"kind\": \"{}\", \"url\": {}, \"host\": {}, \"checked\": \"{}\", \"affects_loading\": {}}}}}{}\n",
                f.severity.as_str(),
                f.code,
                json_escape(&f.file),
                json_escape(&f.message),
                json_escape(&f.message_zh),
                json_escape(f.fix),
                json_escape(f.fix_zh),
                f.docs,
                suppressed,
                reason,
                expires,
                original,
                f.source.kind,
                f.source
                    .url
                    .map(|u| format!("\"{}\"", json_escape(u)))
                    .unwrap_or_else(|| "null".into()),
                f.source
                    .host
                    .map(|h| format!("\"{}\"", json_escape(h)))
                    .unwrap_or_else(|| "null".into()),
                f.source.checked,
                f.source.affects_loading,
                if i + 1 == v.findings.len() { "" } else { "," }
            ));
    }
    s.push_str("  ]\n}");
    s
}

/// Repo-relative artifact path for SARIF / GitHub annotations:
/// the skill dir as given joined with the finding's file,
/// normalized to forward slashes without a leading `./`.
/// Absolute dirs under the current directory are relativized so
/// Code Scanning can match them to repository files.
fn artifact_path(dir: &Path, file: &str) -> String {
    let joined = if file.is_empty() || file == "." {
        dir.to_path_buf()
    } else {
        dir.join(file)
    };
    let rel = if joined.is_absolute() {
        match std::env::current_dir() {
            Ok(cwd) => joined
                .strip_prefix(&cwd)
                .map(|r| r.to_path_buf())
                .unwrap_or(joined),
            Err(_) => joined,
        }
    } else {
        joined
    };
    let mut out = rel.display().to_string().replace('\\', "/");
    while let Some(rest) = out.strip_prefix("./") {
        out = rest.to_string();
    }
    if out.is_empty() {
        out = "SKILL.md".to_string();
    }
    out
}

/// Best-effort 1-based line from a finding message (`line 12:`,
/// `frontmatter line 3`, Chinese `第 12 行`); 1 when the finding
/// is about the file as a whole.
fn finding_line(f: &skill::Finding) -> u64 {
    for text in [&f.message, &f.message_zh] {
        let bytes = text.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i].is_ascii_digit() {
                let start = i;
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
                let before = &text[..start];
                let after = &text[i..];
                if before.ends_with("line ")
                    || before.ends_with("第 ")
                    || before.ends_with('第')
                    || after.starts_with(" 行")
                    || after.starts_with('行')
                {
                    if let Ok(n) = text[start..i].parse::<u64>() {
                        if n > 0 {
                            return n;
                        }
                    }
                }
            } else {
                i += 1;
            }
        }
    }
    1
}

fn sarif_level(sev: &Severity) -> &'static str {
    match sev {
        Severity::Error => "error",
        Severity::Warning => "warning",
        Severity::Info => "note",
    }
}

/// SARIF 2.1.0 log for `skill validate --format sarif`, ready
/// for GitHub Code Scanning via upload-sarif. Rules are
/// deduplicated by diagnostic code; every result carries the
/// rule source provenance in properties. Team-config-suppressed
/// findings stay as results with a SARIF `suppressions` entry
/// (kind "external", justification = the team's reason), and
/// config-health notices ride in the run invocation's
/// toolExecutionNotifications, so SARIF tells the same story as
/// the human and JSON reports.
fn sarif_report(runs: &[SkillRun], notices: &[config::ConfigNotice], lang: Lang) -> String {
    let mut rules: Vec<&skill::Finding> = Vec::new();
    for run in runs {
        for f in &run.validation.findings {
            if !rules.iter().any(|r| r.code == f.code) {
                rules.push(f);
            }
        }
    }
    let mut s = String::new();
    s.push_str("{\n  \"$schema\": \"https://json.schemastore.org/sarif-2.1.0.json\",\n  \"version\": \"2.1.0\",\n  \"runs\": [{\n");
    s.push_str(&format!(
        "    \"tool\": {{\"driver\": {{\"name\": \"pipefit\", \"version\": \"{}\", \"informationUri\": \"https://github.com/xiaoyuzhou21/pipefit\", \"rules\": [",
        VERSION
    ));
    for (i, f) in rules.iter().enumerate() {
        s.push_str(&format!(
            "{{\"id\": \"{}\", \"name\": \"{}\", \"shortDescription\": {{\"text\": \"{}\"}}, \"fullDescription\": {{\"text\": \"{}\"}}, \"help\": {{\"text\": \"{}\"}}, \"helpUri\": \"{}\", \"defaultConfiguration\": {{\"level\": \"{}\"}}, \"properties\": {{\"source_kind\": \"{}\", \"source_url\": {}, \"source_host\": {}, \"source_checked\": \"{}\", \"affects_loading\": {}}}}}{}",
            f.code,
            f.code.replace('-', ""),
            json_escape(lang.pick(f.fix, f.fix_zh)),
            json_escape(lang.pick(f.fix, f.fix_zh)),
            json_escape(lang.pick(f.fix, f.fix_zh)),
            f.docs,
            sarif_level(&f.severity),
            f.source.kind,
            f.source
                .url
                .map(|u| format!("\"{}\"", json_escape(u)))
                .unwrap_or_else(|| "null".into()),
            f.source
                .host
                .map(|h| format!("\"{}\"", json_escape(h)))
                .unwrap_or_else(|| "null".into()),
            f.source.checked,
            f.source.affects_loading,
            if i + 1 == rules.len() { "" } else { "," }
        ));
    }
    s.push(']');
    if !notices.is_empty() {
        s.push_str(&format!(
            ", \"notifications\": [{{\"id\": \"PF-CONFIG\", \"name\": \"TeamConfigNotice\", \"shortDescription\": {{\"text\": \"{}\"}}}}]",
            json_escape(lang.pick(
                "Team config (pipefit.toml) health notice: expired, expiring or unused rule entry",
                "团队配置（pipefit.toml）健康提醒：条目已过期、即将过期或未被使用"
            ))
        ));
    }
    s.push_str("}},\n    \"results\": [");
    let mut first = true;
    for run in runs {
        for f in &run.validation.findings {
            if !first {
                s.push(',');
            }
            first = false;
            let path = artifact_path(&run.dir, &f.file);
            let fingerprint =
                sha256::sha256_hex(format!("{}|{}|{}", f.code, path, f.message).as_bytes());
            let (suppressions, config_props) = match &f.config {
                Some(mark) if mark.suppressed => (
                    format!(
                        ", \"suppressions\": [{{\"kind\": \"external\", \"justification\": \"{}\"}}]",
                        json_escape(&mark.reason)
                    ),
                    format!(
                        ", \"suppressed\": true, \"config_reason\": \"{}\", \"config_expires\": {}",
                        json_escape(&mark.reason),
                        mark.expires
                            .as_ref()
                            .map(|e| format!("\"{}\"", json_escape(e)))
                            .unwrap_or_else(|| "null".into())
                    ),
                ),
                Some(mark) => (
                    String::new(),
                    format!(
                        ", \"suppressed\": false, \"config_reason\": \"{}\", \"config_expires\": {}, \"original_severity\": {}",
                        json_escape(&mark.reason),
                        mark.expires
                            .as_ref()
                            .map(|e| format!("\"{}\"", json_escape(e)))
                            .unwrap_or_else(|| "null".into()),
                        mark.original_severity
                            .as_ref()
                            .map(|sev| format!("\"{}\"", sev.as_str()))
                            .unwrap_or_else(|| "null".into())
                    ),
                ),
                None => (String::new(), ", \"suppressed\": false".to_string()),
            };
            s.push_str(&format!(
                "{{\"ruleId\": \"{}\", \"level\": \"{}\", \"message\": {{\"text\": \"{}\"}}, \"locations\": [{{\"physicalLocation\": {{\"artifactLocation\": {{\"uri\": \"{}\"}}, \"region\": {{\"startLine\": {}}}}}}}], \"partialFingerprints\": {{\"pipefit/v1\": \"{}\"}}{}, \"properties\": {{\"fix\": \"{}\", \"fix_zh\": \"{}\", \"docs\": \"{}\"{}}}}}",
                f.code,
                sarif_level(&f.severity),
                json_escape(lang.pick(&f.message, &f.message_zh)),
                json_escape(&path),
                finding_line(f),
                fingerprint,
                suppressions,
                json_escape(f.fix),
                json_escape(f.fix_zh),
                f.docs,
                config_props
            ));
        }
    }
    s.push(']');
    if !notices.is_empty() {
        let items: Vec<String> = notices
            .iter()
            .map(|n| {
                format!(
                    "{{\"level\": \"warning\", \"message\": {{\"text\": \"{}\"}}, \"descriptor\": {{\"id\": \"PF-CONFIG\"}}, \"properties\": {{\"kind\": \"{}\", \"code\": \"{}\", \"config\": \"{}\", \"message_zh\": \"{}\"}}}}",
                    json_escape(lang.pick(&n.message, &n.message_zh)),
                    n.kind,
                    json_escape(&n.code),
                    json_escape(&n.config_path),
                    json_escape(&n.message_zh)
                )
            })
            .collect();
        s.push_str(&format!(
            ",\n    \"invocations\": [{{\"executionSuccessful\": true, \"toolExecutionNotifications\": [{}]}}]",
            items.join(", ")
        ));
    }
    s.push_str("\n  }]\n}");
    s
}

/// Escape a GitHub workflow-command property value.
fn gh_escape_prop(s: &str) -> String {
    s.replace('%', "%25")
        .replace('\r', "%0D")
        .replace('\n', "%0A")
        .replace(':', "%3A")
        .replace(',', "%2C")
}

/// Escape GitHub workflow-command message data.
fn gh_escape_data(s: &str) -> String {
    s.replace('%', "%25")
        .replace('\r', "%0D")
        .replace('\n', "%0A")
}

/// `skill validate --format github`: one workflow command per
/// finding, so GitHub renders PR inline annotations on the
/// changed files. Team-config-suppressed findings annotate as
/// notices carrying the reason; config-health notices annotate
/// as warnings. A clean run prints a single notice.
fn print_github_annotations(runs: &[SkillRun], notices: &[config::ConfigNotice], lang: Lang) {
    let mut any = false;
    for run in runs {
        for f in &run.validation.findings {
            any = true;
            let suppressed = f.config.as_ref().map(|c| c.suppressed).unwrap_or(false);
            let cmd = if suppressed {
                "notice"
            } else {
                match f.severity {
                    Severity::Error => "error",
                    Severity::Warning => "warning",
                    Severity::Info => "notice",
                }
            };
            let tail = match &f.config {
                Some(mark) if mark.suppressed => format!(
                    "({}: {})",
                    lang.pick("suppressed by team config", "团队配置已抑制"),
                    mark.reason
                ),
                Some(mark) => {
                    format!(
                        "({}: {} {})",
                        lang.pick("fix", "修复建议"),
                        lang.pick(f.fix, f.fix_zh),
                        f.docs
                    ) + &match &mark.original_severity {
                        Some(original) => format!(
                            " ({}: {} -> {}; {})",
                            lang.pick("team config", "团队配置"),
                            original.as_str(),
                            f.severity.as_str(),
                            mark.reason
                        ),
                        None => String::new(),
                    }
                }
                None => format!(
                    "({}: {} {})",
                    lang.pick("fix", "修复建议"),
                    lang.pick(f.fix, f.fix_zh),
                    f.docs
                ),
            };
            outln!(
                "::{} file={},line={},title={}::{} {}",
                cmd,
                gh_escape_prop(&artifact_path(&run.dir, &f.file)),
                finding_line(f),
                gh_escape_prop(f.code),
                gh_escape_data(lang.pick(&f.message, &f.message_zh)),
                gh_escape_data(&tail)
            );
        }
    }
    for n in notices {
        any = true;
        outln!(
            "::warning title={}::{}",
            gh_escape_prop(lang.pick("pipefit team config", "pipefit 团队配置")),
            gh_escape_data(lang.pick(&n.message, &n.message_zh))
        );
    }
    if !any {
        outln!(
            "::notice title=pipefit::{}",
            gh_escape_data(lang.pick("skill validate: no findings", "skill 体检：无发现问题"))
        );
    }
}

fn severity_label(lang: Lang, severity: &Severity) -> &'static str {
    match (lang, severity) {
        (Lang::Zh, Severity::Error) => "严重",
        (Lang::Zh, Severity::Warning) => "警告",
        (Lang::Zh, Severity::Info) => "提示",
        (_, Severity::Error) => "ERROR",
        (_, Severity::Warning) => "WARN ",
        (_, Severity::Info) => "INFO ",
    }
}

fn print_validation(run: &SkillRun, json: bool, lang: Lang, notices: &[config::ConfigNotice]) {
    if json {
        outln!("{}", validation_json(run, notices));
        return;
    }
    let dir = &run.dir;
    let v = &run.validation;
    let strict = run.strict;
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
    if let Some(path) = &run.config_path {
        outln!(
            "  {}: {}{}",
            lang.pick("team config", "团队配置"),
            path,
            if strict {
                lang.pick(" (strict gate on)", "（严格门禁已开）")
            } else {
                ""
            }
        );
    }
    if let Some(d) = &v.description {
        outln!("{}: {}", lang.pick("description", "描述"), sanitize(d));
    }
    for f in &v.findings {
        let suppressed = f.config.as_ref().map(|c| c.suppressed).unwrap_or(false);
        outln!(
            "[{} {}] {}: {}",
            if suppressed {
                lang.pick("SUPPRESSED", "已抑制")
            } else {
                severity_label(lang, &f.severity)
            },
            f.code,
            f.file,
            lang.pick(&f.message, &f.message_zh)
        );
        if let Some(mark) = &f.config {
            if mark.suppressed {
                outln!(
                    "  {}: {}{}",
                    lang.pick("suppressed by team config", "团队配置抑制"),
                    mark.reason,
                    match &mark.expires {
                        Some(expires) =>
                            format!(" ({} {})", lang.pick("expires", "过期日"), expires),
                        None => String::new(),
                    }
                );
                continue;
            }
            if let Some(original) = &mark.original_severity {
                outln!(
                    "  {}: {} -> {} ({})",
                    lang.pick("team config severity", "团队配置严重度"),
                    severity_label(lang, original).trim(),
                    severity_label(lang, &f.severity).trim(),
                    mark.reason
                );
            }
        }
        outln!(
            "  {}: {}",
            lang.pick("fix", "修复建议"),
            lang.pick(f.fix, f.fix_zh)
        );
        outln!("  docs: {}", f.docs);
        match (f.source.url, f.source.host) {
            (Some(url), Some(host)) => outln!(
                "  {}: {} ({}, {}, {})",
                lang.pick("source", "来源"),
                f.source.kind,
                host,
                url,
                f.source.checked
            ),
            (Some(url), None) => outln!(
                "  {}: {} ({}, {})",
                lang.pick("source", "来源"),
                f.source.kind,
                url,
                f.source.checked
            ),
            _ => outln!(
                "  {}: {} ({})",
                lang.pick("source", "来源"),
                f.source.kind,
                lang.pick(
                    "pipefit author guidance, not an official standard",
                    "pipefit 作者建议，非官方标准"
                )
            ),
        }
    }
    let suppressed_note = if v.suppressed() > 0 {
        match lang {
            Lang::Zh => format!("，{} 个已抑制", v.suppressed()),
            Lang::En => format!(", {} suppressed", v.suppressed()),
        }
    } else {
        String::new()
    };
    match lang {
        Lang::Zh => outln!(
            "{} 个文件，{} 个严重，{} 个警告，{} 个提示{} -> {}",
            v.files.len(),
            v.errors(),
            v.warnings(),
            v.infos(),
            suppressed_note,
            if run.gate_ok() {
                "通过"
            } else if strict && v.ok() {
                "未通过（--strict：警告也算失败）"
            } else {
                "未通过"
            }
        ),
        Lang::En => outln!(
            "{} files, {} errors, {} warnings, {} infos{} -> {}",
            v.files.len(),
            v.errors(),
            v.warnings(),
            v.infos(),
            suppressed_note,
            if run.gate_ok() {
                "OK"
            } else if strict && v.ok() {
                "FAILED (--strict: warnings fail)"
            } else {
                "FAILED"
            }
        ),
    }
}

/// Config-health notices as plain lines (human format and pack).
fn print_config_notices(notices: &[config::ConfigNotice], lang: Lang) {
    for n in notices {
        outln!(
            "[{}] {}",
            lang.pick("CONFIG", "配置提醒"),
            lang.pick(&n.message, &n.message_zh)
        );
    }
}

/// Resolve the team config for one skill folder: explicit
/// `--config` wins, `--no-config` disables, otherwise the
/// nearest `pipefit.toml` upward from the folder. Loaded configs
/// are cached by path so matched-entry tracking spans every
/// folder in the run. A config that cannot be read or parsed is
/// a usage error (exit 2) — never a silent fall-back to no
/// config, which would quietly un-suppress or un-gate findings.
fn load_config_for(
    opts: &Opts,
    dir: &Path,
    cache: &mut Vec<config::TeamConfig>,
    lang: Lang,
) -> Result<Option<usize>, String> {
    if opts.config.is_some() && opts.no_config {
        return Err(lang
            .pick(
                "--config and --no-config conflict (give one)",
                "--config 与 --no-config 冲突（只能给一个）",
            )
            .to_string());
    }
    if opts.no_config {
        return Ok(None);
    }
    let path = match &opts.config {
        Some(path) => Some(path.clone()),
        None => config::discover(dir),
    };
    let Some(path) = path else {
        return Ok(None);
    };
    if let Some(idx) = cache.iter().position(|c| c.path == path) {
        return Ok(Some(idx));
    }
    match config::load(&path) {
        Ok(cfg) => {
            cache.push(cfg);
            Ok(Some(cache.len() - 1))
        }
        Err(e) => Err(lang.pick(&e.en, &e.zh).to_string()),
    }
}

fn config_today(lang: Lang) -> Result<String, String> {
    config::today().map_err(|e| lang.pick(&e.en, &e.zh).to_string())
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
                "skill needs a subcommand: validate | audit | fix | pack | verify | test | lock",
                "skill 需要子命令：validate | audit | fix | pack | verify | test | lock",
            ),
            lang,
        );
    };
    if matches!(sub.as_str(), "-h" | "--help" | "help") {
        out!("{}", help_text(lang));
        return ExitCode::SUCCESS;
    }
    if !matches!(
        sub.as_str(),
        "validate" | "audit" | "fix" | "pack" | "verify" | "test" | "lock"
    ) {
        return usage_error(
            &match lang {
                Lang::Zh => format!(
                    "未知 skill 子命令 `{}`（validate | audit | fix | pack | verify | test | lock）",
                    sub
                ),
                Lang::En => {
                    format!(
                        "unknown skill subcommand `{}` (validate | audit | fix | pack | verify | test | lock)",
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
            "--config",
            "--no-config",
        ],
        "validate" | "audit" => &[
            "--help",
            "--json",
            "--format",
            "--no-color",
            "--lang",
            "--strict",
            "--config",
            "--no-config",
        ],
        "fix" => &["--help", "--json", "--no-color", "--lang", "--apply"],
        "test" => &[
            "--help",
            "--json",
            "--no-color",
            "--lang",
            "--cases",
            "--host",
            "--context",
            "--baseline",
            "--fail-on-regression",
            "--host-run",
            "--record",
            "--fail-on-deviation",
            "--host-exec",
            "--host-bin",
            "--host-cmd",
            "--host-model",
            "--host-timeout",
            "--host-out",
            "--host-isolated-home",
            "--host-repeat",
            "--host-min-pass-rate",
            "--host-enterprise",
            "--evidence-out",
        ],
        "lock" => &[
            "--help",
            "--json",
            "--no-color",
            "--lang",
            "--cases",
            "--check",
            "--out",
            "--agent",
            "--agent-version",
            "--model",
            "--model-version",
            "--permission-mode",
            "--network-mode",
            "--regression",
            "--max-regression-age-days",
        ],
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
    if sub != "validate" && sub != "audit" && sub != "test" {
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
        "validate" | "audit" => {
            // One or many skill folders: `validate skills/*` lints a
            // whole skills repo in one CI step. Single-dir output is
            // unchanged; many dirs wrap the same per-dir objects in
            // a results[] envelope (JSON) or per-dir blocks plus a
            // summary line (human). Team config (pipefit.toml) is
            // resolved per folder and applied before any rendering,
            // so human/JSON/SARIF/GitHub all report the same
            // effective severities and suppressions.
            let today = match config_today(lang) {
                Ok(t) => t,
                Err(e) => return usage_error(&e, lang),
            };
            let mut cache: Vec<config::TeamConfig> = Vec::new();
            let mut runs: Vec<SkillRun> = Vec::new();
            for t in &opts.positional {
                let dir = PathBuf::from(t);
                let cfg_idx = match load_config_for(&opts, &dir, &mut cache, lang) {
                    Ok(idx) => idx,
                    Err(e) => return usage_error(&e, lang),
                };
                let mut validation = validate_skill(&dir);
                if sub == "audit" {
                    // Pre-install audit: strict gate plus the
                    // skill.lock pin. A directory scan that passed
                    // yesterday proves nothing after a swap-in;
                    // drift from locked hashes/source is an error,
                    // a missing lock is a warning (strict fails).
                    let lock_path = dir.join(skilltest::LOCK_NAME);
                    match std::fs::read_to_string(&lock_path) {
                        Err(_) => validation.findings.push(skill::external_finding(
                            Severity::Warning,
                            "PF-SKILL-W049",
                            "skill.lock",
                            "no skill.lock: source/commit/file hashes are unpinned, so a swapped-in package would look identical",
                            "没有 skill.lock：来源/commit/文件哈希未钉住，换芯的包看起来会一模一样",
                        )),
                        Ok(text) => match skilltest::parse_lock(strip_bom(&text)) {
                            Err(e) => validation.findings.push(skill::external_finding(
                                Severity::Error,
                                "PF-SKILL-E048",
                                "skill.lock",
                                format!("skill.lock is malformed and cannot pin anything: {e}"),
                                format!("skill.lock 已损坏，钉不住任何东西：{e}"),
                            )),
                            Ok(lock) => {
                                if lock.source.repository.is_none() || lock.source.commit.is_none() {
                                    validation.findings.push(skill::external_finding(
                                        Severity::Warning,
                                        "PF-SKILL-W046",
                                        "skill.lock",
                                        "skill.lock pins files but no source repository/commit; verify where this came from",
                                        "skill.lock 钉了文件但没钉来源仓库/commit；请核实它从哪来",
                                    ));
                                }
                                let cur_version =
                                    skilltest::load_skill(&dir).ok().and_then(|i| i.version);
                                let cur_source =
                                    skilltest::detect_source(&dir, cur_version.as_deref());
                                let mut drift = skilltest::check_lock(
                                    &lock,
                                    &dir,
                                    Some(&cur_source),
                                )
                                .unwrap_or_else(|e| vec![format!("lock check failed: {e}")]);
                                if let Ok(info) = skilltest::load_skill(&dir) {
                                    if info.allowed_tools != lock.allowed_tools {
                                        drift.push(format!(
                                            "changed: allowed-tools [{}] -> [{}]",
                                            lock.allowed_tools.join(", "),
                                            info.allowed_tools.join(", ")
                                        ));
                                    }
                                }
                                let today = config_today(lang).unwrap_or_default();
                                drift.extend(skilltest::check_audit_drift(
                                    &lock, VERSION, &today, None, None, None, None,
                                ));
                                drift.sort();
                                drift.dedup();
                                for d in drift.iter().filter(|d| !d.starts_with("note: ")) {
                                    validation.findings.push(skill::external_finding(
                                        Severity::Error,
                                        "PF-SKILL-E048",
                                        "skill.lock",
                                        format!("drift from locked pin: {d}"),
                                        format!("偏离锁定钉：{d}"),
                                    ));
                                }
                            }
                        },
                    }
                }
                let (strict, config_path) = match cfg_idx {
                    Some(idx) => {
                        cache[idx].apply(&dir, &mut validation, &today);
                        (
                            opts.strict || sub == "audit" || cache[idx].strict,
                            Some(cache[idx].path.display().to_string()),
                        )
                    }
                    None => (opts.strict || sub == "audit", None),
                };
                runs.push(SkillRun {
                    dir,
                    validation,
                    strict,
                    config_path,
                });
            }
            let notices: Vec<config::ConfigNotice> =
                cache.iter().flat_map(|c| c.notices(&today)).collect();
            let all_ok = runs.iter().all(|r| r.gate_ok());
            // --format picks the report shape; --json is the
            // long-standing spelling of --format json. Giving
            // both with different shapes is a usage error, never
            // a silently ignored flag.
            let format = match (opts.json, opts.format.as_deref()) {
                (true, Some(f)) if f != "json" => {
                    return usage_error(
                        lang.pick(
                            "--json conflicts with --format (give one report shape)",
                            "--json 与 --format 冲突（只能给一种报告格式）",
                        ),
                        lang,
                    );
                }
                (true, _) => "json",
                (false, Some(f)) => f,
                (false, None) => "human",
            };
            if format == "sarif" {
                outln!("{}", sarif_report(&runs, &notices, lang));
            } else if format == "github" {
                print_github_annotations(&runs, &notices, lang);
            } else if format == "json" && runs.len() > 1 {
                let inner: Vec<String> = runs.iter().map(|r| validation_json(r, &[])).collect();
                outln!(
                    "{{\n  \"tool\": \"pipefit\",\n  \"ok\": {},\n  \"strict\": {},\n  \"notices\": {},\n  \"results\": [{}\n  ]\n}}",
                    all_ok,
                    runs.iter().any(|r| r.strict),
                    notices_json(&notices),
                    inner.join(",")
                );
            } else {
                for (i, run) in runs.iter().enumerate() {
                    if i > 0 {
                        outln!("");
                    }
                    print_validation(run, format == "json", lang, &notices);
                }
                if format == "human" {
                    print_config_notices(&notices, lang);
                    if runs.len() > 1 {
                        let passed = runs.iter().filter(|r| r.gate_ok()).count();
                        match lang {
                            Lang::Zh => outln!(
                                "汇总：{} 个 skill，{} 个通过，{} 个未通过",
                                runs.len(),
                                passed,
                                runs.len() - passed
                            ),
                            Lang::En => outln!(
                                "summary: {} skills, {} passed, {} failed",
                                runs.len(),
                                passed,
                                runs.len() - passed
                            ),
                        }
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
            // Same team-config resolution as validate: a
            // suppression the team recorded gates pack the same
            // way (protected codes can never be suppressed, so a
            // secret or symlink still refuses the pack).
            let today = match config_today(lang) {
                Ok(t) => t,
                Err(e) => return usage_error(&e, lang),
            };
            let mut cache: Vec<config::TeamConfig> = Vec::new();
            let cfg_idx = match load_config_for(&opts, dir, &mut cache, lang) {
                Ok(idx) => idx,
                Err(e) => return usage_error(&e, lang),
            };
            let mut validation = validate_skill(dir);
            let (strict, config_path) = match cfg_idx {
                Some(idx) => {
                    cache[idx].apply(dir, &mut validation, &today);
                    (
                        opts.strict || cache[idx].strict,
                        Some(cache[idx].path.display().to_string()),
                    )
                }
                None => (opts.strict, None),
            };
            let notices: Vec<config::ConfigNotice> =
                cache.iter().flat_map(|c| c.notices(&today)).collect();
            let run = SkillRun {
                dir: dir.to_path_buf(),
                validation,
                strict,
                config_path,
            };
            let v = &run.validation;
            if !v.ok() || (strict && v.warnings() > 0) {
                print_validation(&run, opts.json, lang, &notices);
                if !opts.json {
                    print_config_notices(&notices, lang);
                }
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
            let (zip, _manifest) = match pack_skill(dir, v) {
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
                    "{{\"tool\": \"pipefit\", \"packed\": \"{}\", \"bytes\": {}, \"sha256\": \"{}\", \"files\": {}, \"warnings\": {}, \"infos\": {}, \"suppressed\": {}, \"config\": {}, \"notices\": {}}}",
                    json_escape(&out.display().to_string()),
                    zip.len(),
                    hash,
                    v.files.len(),
                    v.warnings(),
                    v.infos(),
                    v.suppressed(),
                    match &run.config_path {
                        Some(path) => format!("\"{}\"", json_escape(path)),
                        None => "null".to_string(),
                    },
                    notices_json(&notices)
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
                print_config_notices(&notices, lang);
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
        "test" => cmd_skill_test(&opts, lang),
        "lock" => cmd_skill_lock(&opts, target, lang),
        other => usage_error(
            &match lang {
                Lang::Zh => format!(
                    "未知 skill 子命令 `{}`（validate | audit | fix | pack | verify | test | lock）",
                    other
                ),
                Lang::En => {
                    format!(
                        "unknown skill subcommand `{}` (validate | audit | fix | pack | verify | test | lock)",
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

/// `skill test <dir>... --cases <file.yaml>` — simulated trigger
/// regression test. Offline lexical simulation over each host's
/// visible listing (describe::simulate caps/budget + token
/// overlap); NOT a measured Claude Code / Codex trigger rate.
/// Exit 1 when any case fails, or when --fail-on-regression is set
/// and a per-skill simulated rate dropped vs --baseline.
fn cmd_skill_test(opts: &Opts, lang: Lang) -> ExitCode {
    let Some(cases_path) = &opts.cases else {
        return usage_error(
            lang.pick(
                "skill test needs --cases <file.yaml>",
                "skill test 需要 --cases <文件.yaml>",
            ),
            lang,
        );
    };
    if opts.fail_on_deviation && opts.host_run.is_none() && opts.host_exec.is_none() {
        return usage_error(
            lang.pick(
                "--fail-on-deviation needs --host-run <recorded real host runs> or --host-exec <host>",
                "--fail-on-deviation 需要 --host-run <真实宿主实测记录> 或 --host-exec <宿主>",
            ),
            lang,
        );
    }
    // --host-exec companions are meaningless without it; never
    // silently ignore a flag the caller believed took effect.
    if opts.host_exec.is_none()
        && (opts.host_bin.is_some()
            || opts.host_cmd.is_some()
            || opts.host_model.is_some()
            || opts.host_timeout.is_some()
            || opts.host_out.is_some()
            || opts.host_isolated_home
            || opts.host_repeat.is_some()
            || opts.host_enterprise)
    {
        return usage_error(
            lang.pick(
                "--host-bin/--host-cmd/--host-model/--host-timeout/--host-out/--host-isolated-home/--host-repeat/--host-enterprise need --host-exec <claude-code|codex>",
                "--host-bin/--host-cmd/--host-model/--host-timeout/--host-out/--host-isolated-home/--host-repeat/--host-enterprise 需要 --host-exec <claude-code|codex>",
            ),
            lang,
        );
    }
    // --host-bin only applies to the built-in invocation; with a
    // --host-cmd template it would be silently ignored, so refuse
    // the combination instead of pretending both took effect.
    if opts.host_bin.is_some() && opts.host_cmd.is_some() {
        return usage_error(
            lang.pick(
                "--host-bin and --host-cmd cannot combine: the template defines the whole command, so --host-bin would be silently ignored. Put the binary in the template, or drop --host-cmd.",
                "--host-bin 与 --host-cmd 不能同用：模板已定义整条命令，--host-bin 会被静默忽略。请把二进制写进模板，或去掉 --host-cmd。",
            ),
            lang,
        );
    }
    // With a template, --host-model only reaches the host through
    // a {model} placeholder; without one the generated record
    // would claim a model that was never passed. Refuse up front,
    // before any host quota is spent.
    if let (Some(_), Some(tmpl)) = (&opts.host_model, &opts.host_cmd) {
        if !tmpl.contains("{model}") {
            return usage_error(
                lang.pick(
                    "--host-model with --host-cmd needs a {model} placeholder in the template; otherwise the model never reaches the host but would be written into the record. Add {model} or drop --host-model.",
                    "--host-model 与 --host-cmd 同用时模板须含 {model} 占位符；否则模型根本没传给宿主、却会写进记录。请加 {model} 或去掉 --host-model。",
                ),
                lang,
            );
        }
    }
    if opts.host_enterprise && (opts.host_cmd.is_some() || opts.host_bin.is_some()) {
        return usage_error(
            lang.pick(
                "--host-enterprise refuses --host-cmd/--host-bin: scrubbed auth keys must only reach the built-in host command",
                "--host-enterprise 拒绝 --host-cmd/--host-bin：清洗后保留的鉴权 key 只能传给内置宿主命令",
            ),
            lang,
        );
    }
    if opts.host_min_pass_rate.is_some() && opts.host_exec.is_none() && opts.host_run.is_none() {
        return usage_error(
            lang.pick(
                "--host-min-pass-rate needs --host-exec <host> or --host-run <records>",
                "--host-min-pass-rate 需要 --host-exec <宿主> 或 --host-run <记录>",
            ),
            lang,
        );
    }
    let host_exec_host: Option<String> = match &opts.host_exec {
        None => None,
        Some(v) => match hostexec::normalize_host(v) {
            Some(h) => Some(h),
            None => {
                return usage_error(
                    &match lang {
                        Lang::Zh => {
                            format!("--host-exec 只能是 claude-code 或 codex，拿到 `{v}`")
                        }
                        Lang::En => {
                            format!("--host-exec must be claude-code or codex, got `{v}`")
                        }
                    },
                    lang,
                )
            }
        },
    };
    if host_exec_host.is_some() && opts.host_run.is_some() {
        return usage_error(
            lang.pick(
                "--host-exec generates fresh host records; it cannot combine with --host-run <imported records>",
                "--host-exec 现场生成宿主记录，不能与 --host-run <导入记录> 同用",
            ),
            lang,
        );
    }
    if opts.fail_on_regression && opts.baseline.is_none() {
        return usage_error(
            lang.pick(
                "--fail-on-regression needs --baseline <previous --json report>",
                "--fail-on-regression 需要 --baseline <之前的 --json 报告>",
            ),
            lang,
        );
    }
    // An explicit single --host that differs from --host-exec would
    // leave every measured record unmatched and silently ungated.
    if let (Some(h), Some(e)) = (opts.host.as_deref(), host_exec_host.as_deref()) {
        let h_norm = if h == "claude" { "claude-code" } else { h };
        if h_norm != "both" && h_norm != e {
            return usage_error(
                lang.pick(
                    "--host and --host-exec name different hosts; the measured records would never be gated. Align them (or use --host both).",
                    "--host 与 --host-exec 指定的宿主不一致，实测记录将无法门禁。请对齐两者（或用 --host both）。",
                ),
                lang,
            );
        }
    }
    let hosts: Vec<describe::Agent> = match opts.host.as_deref() {
        None if host_exec_host.as_deref() == Some("codex") => vec![describe::Agent::Codex],
        None if host_exec_host.is_some() => vec![describe::Agent::ClaudeCode],
        None | Some("both") => vec![describe::Agent::ClaudeCode, describe::Agent::Codex],
        Some("claude-code") | Some("claude") => vec![describe::Agent::ClaudeCode],
        Some("codex") => vec![describe::Agent::Codex],
        Some(other) => {
            return usage_error(
                &match lang {
                    Lang::Zh => format!("--host 只能是 claude-code、codex 或 both，拿到 `{other}`"),
                    Lang::En => {
                        format!("--host must be claude-code, codex or both, got `{other}`")
                    }
                },
                lang,
            )
        }
    };
    let context = match &opts.context {
        Some(c) => match describe::parse_context(c) {
            Ok(v) => v,
            Err(e) => return usage_error(&e, lang),
        },
        None => None,
    };
    let cases_text = match std::fs::read_to_string(cases_path) {
        Ok(t) => t,
        Err(e) => {
            return internal_error(
                &match lang {
                    Lang::Zh => format!("无法读取用例文件 {}：{e}", cases_path.display()),
                    Lang::En => format!("cannot read cases file {}: {e}", cases_path.display()),
                },
                lang,
            )
        }
    };
    let cases = match skilltest::parse_cases(strip_bom(&cases_text)) {
        Ok(c) => c,
        Err(e) => return usage_error(&format!("{}: {e}", cases_path.display()), lang),
    };
    // --record: emit the fill-in skeleton and stop. This is a
    // template for observations a human still has to make in a
    // real host; pipefit runs no host and the unfilled entries
    // fail host-run parsing, so it cannot pose as measured data.
    // Refuses to overwrite: an existing file may hold real runs.
    if let Some(record_path) = &opts.record {
        if opts.host_run.is_some() || opts.fail_on_deviation || host_exec_host.is_some() {
            return usage_error(
                lang.pick(
                    "--record writes a template; it cannot combine with --host-run/--host-exec/--fail-on-deviation",
                    "--record 只生成记录模板，不能与 --host-run/--host-exec/--fail-on-deviation 同用",
                ),
                lang,
            );
        }
        if record_path.exists() {
            return usage_error(
                &match lang {
                    Lang::Zh => format!(
                        "{} 已存在，拒绝覆盖（里面可能有真实实测记录）",
                        record_path.display()
                    ),
                    Lang::En => format!(
                        "{} already exists; refusing to overwrite (it may hold real host runs)",
                        record_path.display()
                    ),
                },
                lang,
            );
        }
        let host_labels: Vec<&str> = hosts.iter().map(|h| h.label()).collect();
        let template = skilltest::render_host_run_template(&cases, &host_labels);
        if let Err(e) = std::fs::write(record_path, &template) {
            return internal_error(
                &match lang {
                    Lang::Zh => format!("无法写入 {}：{e}", record_path.display()),
                    Lang::En => format!("cannot write {}: {e}", record_path.display()),
                },
                lang,
            );
        }
        if opts.json {
            outln!(
                "{{\"tool\": \"pipefit\", \"command\": \"skill test --record\", \"format\": \"{}\", \"record\": \"{}\", \"entries\": {}, \"note\": \"template only; pipefit ran no host and these entries are not measured data until filled from real runs\"}}",
                skilltest::HOST_RUN_FORMAT,
                json_escape(&record_path.display().to_string()),
                template.matches("  - case:").count()
            );
        } else {
            match lang {
                Lang::Zh => outln!(
                    "已写记录骨架 {}（{} 条）：这是模板不是数据——把 skill 装进真实宿主逐条跑完、填入实际观测后再用 --host-run 对比",
                    record_path.display(),
                    template.matches("  - case:").count()
                ),
                Lang::En => outln!(
                    "wrote record skeleton {} ({} entries): a template, not data — run each case in a real host, fill in the observations, then compare with --host-run",
                    record_path.display(),
                    template.matches("  - case:").count()
                ),
            }
        }
        return ExitCode::SUCCESS;
    }
    let mut skills = Vec::new();
    for dir in &opts.positional {
        match skilltest::load_skill(Path::new(dir)) {
            Ok(info) => skills.push(info),
            Err(e) => return internal_error(&e, lang),
        }
    }
    let results = skilltest::run_cases(&cases, &skills, &hosts, context);
    let rates = skilltest::summarize(&results);
    let passed = results.iter().filter(|r| r.pass).count();
    let total = results.len();

    // Baseline: previous `skill test --json` report; compare the
    // per-(host, skill) simulated rates it recorded.
    let mut baseline_deltas: Vec<(String, String, f64, f64)> = Vec::new();
    if let Some(baseline_path) = &opts.baseline {
        let text = match std::fs::read_to_string(baseline_path) {
            Ok(t) => t,
            Err(e) => {
                return internal_error(
                    &match lang {
                        Lang::Zh => format!("无法读取基线 {}：{e}", baseline_path.display()),
                        Lang::En => {
                            format!("cannot read baseline {}: {e}", baseline_path.display())
                        }
                    },
                    lang,
                )
            }
        };
        let parsed = match json::parse(strip_bom(&text)) {
            Ok(v) => v,
            Err(e) => return usage_error(&format!("{}: {e}", baseline_path.display()), lang),
        };
        let per_skill = parsed
            .get("summary")
            .and_then(|s| s.get("per_skill"))
            .and_then(|v| v.as_arr())
            .map(|a| a.to_vec())
            .unwrap_or_default();
        if per_skill.is_empty() {
            return usage_error(
                lang.pick(
                    "baseline has no summary.per_skill (expected a previous `skill test --json` report)",
                    "基线缺少 summary.per_skill（应为之前的 `skill test --json` 报告）",
                ),
                lang,
            );
        }
        for entry in &per_skill {
            let (Some(host), Some(skill), Some(base_rate)) = (
                entry.get("host").and_then(|v| v.as_str()),
                entry.get("skill").and_then(|v| v.as_str()),
                entry.get("rate").and_then(|v| v.as_f64()),
            ) else {
                continue;
            };
            if let Some(now) = rates.iter().find(|r| r.host == host && r.skill == skill) {
                baseline_deltas.push((host.to_string(), skill.to_string(), base_rate, now.rate()));
            }
        }
    }
    let regressed = baseline_deltas
        .iter()
        .any(|(_, _, base, now)| *now < *base - 1e-9);

    // Host-run deviation: recorded REAL host observations joined
    // onto the simulation by (case id, host). Measured rows stay
    // labelled as such; a deviation is calibration data, not a
    // failure, unless --fail-on-deviation gates on it.
    let mut deviation_rows: Vec<skilltest::DeviationRow> = Vec::new();
    let mut unmatched_runs: Vec<skilltest::HostRun> = Vec::new();
    let mut host_exec_meta: Option<(String, String, Option<PathBuf>)> = None;
    let mut evidence_event_digests: Vec<hostexec::HostEventDigest> = Vec::new();
    if let Some(exec_host) = &host_exec_host {
        // Automatic host regression: pipefit drives the local host
        // CLI itself (explicit opt-in). Environment failure (host
        // missing / not logged in / timeout) exits 3 with no
        // fabricated record; success feeds the same deviation
        // comparison as imported records.
        let date = match config_today(lang) {
            Ok(d) => d,
            Err(e) => return usage_error(&e, lang),
        };
        let cfg = hostexec::HostExecConfig {
            host: exec_host.clone(),
            bin: opts.host_bin.clone(),
            cmd_template: opts.host_cmd.clone(),
            model: opts.host_model.clone(),
            timeout_secs: opts.host_timeout.unwrap_or(hostexec::DEFAULT_TIMEOUT_SECS),
            isolated_home: opts.host_isolated_home,
            repeat: opts.host_repeat.unwrap_or(1),
            enterprise: opts.host_enterprise,
        };
        eprintln!(
            "{}",
            lang.pick(
                "warning: --host-exec runs a real agent host: it may spend model quota, access the network, and call local tools. It is NOT a security sandbox. Use --host-enterprise (isolated HOME, scrubbed env, read-only mode) on a dedicated CI runner for untrusted skills.",
                "警告：--host-exec 会运行真实 Agent 宿主：可能消耗模型额度、访问网络、调用本机工具。它不是安全沙箱。测不可信 skill 请加 --host-enterprise（隔离 HOME、环境清洗、只读模式）并用专用 CI runner。"
            )
        );
        let outcome = match hostexec::run_host_cases(&cfg, &cases, &skills, &date) {
            Ok(o) => o,
            Err((code, en, zh)) => {
                let msg = lang.pick(&en, &zh).to_string();
                return if code == 2 {
                    usage_error(&msg, lang)
                } else {
                    internal_error(&msg, lang)
                };
            }
        };
        if let Some(out_path) = &opts.host_out {
            let text = hostexec::render_host_runs(&outcome.runs);
            // Round-trip guard: never write a record file our own
            // parser would reject *or read back as different
            // records* (a skill literally named `none`, a tool
            // name with a comma, ...). Parseable is not enough —
            // the evidence on disk must be the evidence observed.
            match skilltest::parse_host_runs(&text) {
                Ok(parsed) if parsed == outcome.runs => {}
                Ok(_) => {
                    return internal_error(
                        lang.pick(
                            "generated host-run records do not round-trip unchanged, not written",
                            "生成的 host-run 记录往返解析后与实测不一致，未写盘",
                        ),
                        lang,
                    );
                }
                Err(e) => {
                    return internal_error(
                        &match lang {
                            Lang::Zh => format!("生成的 host-run 记录自检失败，未写盘：{e}"),
                            Lang::En => {
                                format!(
                                    "generated host-run records failed self-check, not written: {e}"
                                )
                            }
                        },
                        lang,
                    );
                }
            }
            if let Err(e) = write_atomically(out_path, &text) {
                return internal_error(
                    &match lang {
                        Lang::Zh => format!("无法写入 {}：{e}", out_path.display()),
                        Lang::En => format!("cannot write {}: {e}", out_path.display()),
                    },
                    lang,
                );
            }
        }
        host_exec_meta = Some((
            outcome.host_version.clone(),
            outcome.command_label.clone(),
            opts.host_out.clone(),
        ));
        evidence_event_digests = outcome.event_digests.clone();
        (deviation_rows, unmatched_runs) = skilltest::compare_host_runs(&results, &outcome.runs);
    }
    if let Some(host_run_path) = &opts.host_run {
        let text = match std::fs::read_to_string(host_run_path) {
            Ok(t) => t,
            Err(e) => {
                return internal_error(
                    &match lang {
                        Lang::Zh => {
                            format!("无法读取实测记录 {}：{e}", host_run_path.display())
                        }
                        Lang::En => {
                            format!("cannot read host-run file {}: {e}", host_run_path.display())
                        }
                    },
                    lang,
                )
            }
        };
        let runs = match skilltest::parse_host_runs(strip_bom(&text)) {
            Ok(r) => r,
            Err(e) => return usage_error(&format!("{}: {e}", host_run_path.display()), lang),
        };
        (deviation_rows, unmatched_runs) = skilltest::compare_host_runs(&results, &runs);
    }
    let deviated = deviation_rows
        .iter()
        .any(|r| r.deviation != skilltest::Deviation::Agree);
    // A live host regression gates on reality: actual != expected
    // fails even when the simulation predicted the miss.
    let repeat_stats = skilltest::host_repeat_stats(&deviation_rows);
    let host_failed = match opts.host_min_pass_rate {
        // A gate with zero compared records must never pass.
        Some(min) => deviation_rows.is_empty() || repeat_stats.iter().any(|st| st.rate() < min),
        None => host_exec_meta.is_some() && deviation_rows.iter().any(|r| !r.host_pass),
    };
    let ok = passed == total
        && !host_failed
        && !(opts.fail_on_regression && regressed)
        && !(opts.fail_on_deviation && deviated);

    // pipefit-evidence/1: auditable evidence file. Prompt text is
    // never stored (SHA-256 only); skill trees are pinned by a
    // deterministic fingerprint; payload_sha256 covers the payload
    // object so later edits are detectable. Host event streams are
    // recorded as digests (hash/bytes/truncation), never content.
    // Mode distinguishes simulated prediction, replayed imported
    // records, and live host observation. Not a safety verdict.
    if let Some(ev_path) = &opts.evidence_out {
        let opt_s = |v: &Option<String>| match v {
            Some(x) => format!("\"{}\"", json_escape(x)),
            None => "null".to_string(),
        };
        let mode = if host_exec_meta.is_some() {
            "host"
        } else if deviation_rows.is_empty() && unmatched_runs.is_empty() {
            "simulated"
        } else {
            "replay"
        };
        let generated_at = match config_today(lang) {
            Ok(d) => d,
            Err(e) => return usage_error(&e, lang),
        };
        let mut skill_objs = Vec::new();
        for sk in &skills {
            let (fp, nfiles, nbytes) = match skilltest::skill_fingerprint(&sk.dir) {
                Ok(v) => v,
                Err(e) => return internal_error(&e, lang),
            };
            let skill_md_sha = match std::fs::read(sk.dir.join("SKILL.md")) {
                Ok(b) => format!("\"{}\"", sha256::sha256_hex(&b)),
                Err(_) => "null".to_string(),
            };
            skill_objs.push(format!(
                "{{\"name\": \"{}\", \"version\": {}, \"fingerprint_sha256\": \"{}\", \"tree_sha256\": \"{}\", \"skill_md_sha256\": {}, \"files\": {}, \"bytes\": {}}}",
                json_escape(&sk.name), opt_s(&sk.version), fp, fp, skill_md_sha, nfiles, nbytes
            ));
        }
        let case_objs: Vec<String> = results.iter().map(|r| format!(
            "{{\"id\": \"{}\", \"host\": \"{}\", \"prompt_sha256\": \"{}\", \"expect\": {}, \"predicted\": {}, \"score\": {:.6}, \"pass\": {}, \"listing_status\": \"{}\"}}",
            json_escape(&r.id), r.host, sha256::sha256_hex(r.prompt.as_bytes()),
            opt_s(&r.expect), opt_s(&r.predicted), r.score, r.pass,
            json_escape(&r.listing_status)
        )).collect();
        let run_obj = |run: &skilltest::HostRun, host_pass: bool, deviation: &str| {
            let calls = match &run.tool_calls {
                Some(items) => format!(
                    "[{}]",
                    items
                        .iter()
                        .map(|v| format!("\"{}\"", json_escape(v)))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                None => "null".to_string(),
            };
            let event_log = evidence_event_digests
                .iter()
                .find(|d| d.case_id == run.case_id && Some(d.attempt) == run.attempt)
                .map(|d| format!(
                    "{{\"stdout_sha256\": \"{}\", \"stderr_sha256\": \"{}\", \"stdout_bytes\": {}, \"stderr_bytes\": {}, \"stdout_truncated\": {}, \"stderr_truncated\": {}}}",
                    d.stdout_sha256, d.stderr_sha256, d.stdout_bytes, d.stderr_bytes,
                    d.stdout_truncated, d.stderr_truncated
                ))
                .unwrap_or_else(|| "null".to_string());
            format!(
                "{{\"case\": \"{}\", \"host\": \"{}\", \"host_version\": \"{}\", \"model\": \"{}\", \"date\": \"{}\", \"prompt_sha256\": {}, \"expect\": {}, \"actual\": {}, \"tool_calls\": {}, \"event_log\": {}, \"attempt\": {}, \"exit_reason\": {}, \"result_sha256\": {}, \"host_pass\": {}, \"deviation\": \"{}\"}}",
                json_escape(&run.case_id), json_escape(&run.host),
                json_escape(&run.host_version), json_escape(&run.model),
                json_escape(&run.date),
                opt_s(&run.prompt_sha256.clone().or_else(|| run.prompt.as_ref().map(|t| sha256::sha256_hex(t.as_bytes())))),
                opt_s(&run.expect_skill.clone().flatten()),
                opt_s(&run.actual), calls, event_log,
                run.attempt.map(|n| n.to_string()).unwrap_or_else(|| "null".into()),
                opt_s(&run.exit_reason), opt_s(&run.result_sha256),
                host_pass, deviation
            )
        };
        let mut run_objs: Vec<String> = deviation_rows
            .iter()
            .map(|r| run_obj(&r.run, r.host_pass, r.deviation.label()))
            .collect();
        // Unmatched imported records stay in the evidence (labelled),
        // never silently dropped.
        for u in &unmatched_runs {
            run_objs.push(run_obj(u, false, "unmatched"));
        }
        let host_passed = deviation_rows.iter().filter(|r| r.host_pass).count();
        let payload = format!(
            "{{\"format\": \"{}\", \"schema_version\": 1, \"pipefit_version\": \"{}\", \"mode\": \"{}\", \"generated_at\": \"{}\", \"policy\": {{\"prompt_storage\": \"sha256-only\", \"event_stream_storage\": \"sha256-only\", \"network\": \"host-controlled\", \"telemetry\": false}}, \"skills\": [{}], \"cases\": [{}], \"host_runs\": [{}], \"simulation\": {{\"passed\": {}, \"total\": {}}}, \"host_summary\": {{\"compared\": {}, \"passed\": {}, \"failed\": {}, \"unmatched\": {}}}, \"summary\": {{\"passed\": {}, \"total\": {}, \"ok\": {}}}, \"note\": \"prompt and host event streams are stored as SHA-256 only; evidence records what ran, it is not a safety certification\"}}",
            skilltest::EVIDENCE_FORMAT, env!("CARGO_PKG_VERSION"), mode, generated_at,
            skill_objs.join(", "), case_objs.join(", "), run_objs.join(", "),
            passed, total,
            deviation_rows.len(), host_passed,
            deviation_rows.len() - host_passed, unmatched_runs.len(),
            passed, total, ok
        );
        let doc = format!(
            "{{\"payload\": {}, \"payload_sha256\": \"{}\"}}\n",
            payload,
            sha256::sha256_hex(payload.as_bytes())
        );
        if let Err(e) = std::fs::write(ev_path, &doc) {
            return internal_error(
                &match lang {
                    Lang::Zh => format!("无法写入证据 {}：{e}", ev_path.display()),
                    Lang::En => format!("cannot write evidence {}: {e}", ev_path.display()),
                },
                lang,
            );
        }
    }

    if opts.json {
        let results_json: Vec<String> = results
            .iter()
            .map(|r| {
                format!(
                    "{{\"id\": \"{}\", \"host\": \"{}\", \"prompt\": \"{}\", \"expect\": {}, \"predicted\": {}, \"score\": {:.4}, \"pass\": {}, \"listing_status\": \"{}\"}}",
                    json_escape(&r.id),
                    r.host,
                    json_escape(&r.prompt),
                    r.expect
                        .as_ref()
                        .map(|e| format!("\"{}\"", json_escape(e)))
                        .unwrap_or_else(|| "null".into()),
                    r.predicted
                        .as_ref()
                        .map(|e| format!("\"{}\"", json_escape(e)))
                        .unwrap_or_else(|| "null".into()),
                    r.score,
                    r.pass,
                    r.listing_status
                )
            })
            .collect();
        let per_skill_json: Vec<String> = rates
            .iter()
            .map(|r| {
                format!(
                    "{{\"host\": \"{}\", \"skill\": \"{}\", \"expected\": {}, \"passed\": {}, \"rate\": {:.4}}}",
                    r.host,
                    json_escape(&r.skill),
                    r.expected,
                    r.passed,
                    r.rate()
                )
            })
            .collect();
        let baseline_json = if opts.baseline.is_some() {
            let deltas: Vec<String> = baseline_deltas
                .iter()
                .map(|(host, skill, base, now)| {
                    format!(
                        "{{\"host\": \"{host}\", \"skill\": \"{}\", \"baseline_rate\": {base:.4}, \"rate\": {now:.4}, \"delta\": {:.4}}}",
                        json_escape(skill),
                        now - base
                    )
                })
                .collect();
            format!(
                "{{\"regressed\": {regressed}, \"per_skill\": [{}]}}",
                deltas.join(", ")
            )
        } else {
            "null".into()
        };
        let host_run_json = if opts.host_run.is_some() || host_exec_meta.is_some() {
            let opt_json = |v: &Option<String>| {
                v.as_ref()
                    .map(|e| format!("\"{}\"", json_escape(e)))
                    .unwrap_or_else(|| "null".into())
            };
            let bool_json = |v: &Option<bool>| match v {
                Some(b) => b.to_string(),
                None => "null".into(),
            };
            let rows_json: Vec<String> = deviation_rows
                .iter()
                .map(|r| {
                    let tool_calls = match &r.run.tool_calls {
                        Some(calls) => format!(
                            "[{}]",
                            calls
                                .iter()
                                .map(|t| format!("\"{}\"", json_escape(t)))
                                .collect::<Vec<_>>()
                                .join(", ")
                        ),
                        None => "null".into(),
                    };
                    format!(
                        "{{\"case\": \"{}\", \"host\": \"{}\", \"host_version\": \"{}\", \"model\": \"{}\", \"model_version\": {}, \"date\": \"{}\", \"lang\": {}, \"prompt\": {}, \"prompt_matches\": {}, \"expect\": {}, \"expect_recorded\": {}, \"expect_matches\": {}, \"sim_predicted\": {}, \"host_actual\": {}, \"tool_calls\": {}, \"outcome_matches_expected\": {}, \"deviation\": \"{}\", \"host_pass\": {}, \"attempt\": {}, \"os\": {}, \"pipefit_version\": {}, \"skill_version\": {}, \"skill_commit\": {}, \"prompt_sha256\": {}, \"permission_mode\": {}, \"network_mode\": {}, \"exit_reason\": {}, \"result_sha256\": {}}}",
                        json_escape(&r.run.case_id),
                        r.run.host,
                        json_escape(&r.run.host_version),
                        json_escape(&r.run.model),
                        opt_json(&r.run.model_version),
                        r.run.date,
                        opt_json(&r.run.lang),
                        opt_json(&r.run.prompt),
                        bool_json(&r.prompt_matches),
                        opt_json(&r.expect),
                        // Recorded expectation: null both when not
                        // recorded and when recorded as none;
                        // expect_matches distinguishes the two.
                        opt_json(&r.run.expect_skill.clone().flatten()),
                        bool_json(&r.expect_matches),
                        opt_json(&r.predicted),
                        opt_json(&r.run.actual),
                        tool_calls,
                        bool_json(&r.run.outcome_matches_expected),
                        r.deviation.label(),
                        r.host_pass,
                        r.run.attempt.map(|a| a.to_string()).unwrap_or_else(|| "null".into()),
                        opt_json(&r.run.os),
                        opt_json(&r.run.pipefit_version),
                        opt_json(&r.run.skill_version),
                        opt_json(&r.run.skill_commit),
                        opt_json(&r.run.prompt_sha256),
                        opt_json(&r.run.permission_mode),
                        opt_json(&r.run.network_mode),
                        opt_json(&r.run.exit_reason),
                        opt_json(&r.run.result_sha256)
                    )
                })
                .collect();
            let count = |d: skilltest::Deviation| {
                deviation_rows.iter().filter(|r| r.deviation == d).count()
            };
            format!(
                "{{\"format\": \"{}\", \"source\": \"{}\", \"compared\": {}, \"agree\": {}, \"sim_overpredict\": {}, \"sim_underpredict\": {}, \"wrong_skill\": {}, \"unmatched\": {}, \"mode\": \"{}\", \"min_pass_rate\": {}, \"repeat_stats\": [{}], \"rows\": [{}]}}",
                skilltest::HOST_RUN_FORMAT,
                if host_exec_meta.is_some() {
                    "host-exec (pipefit drove the local host CLI just now; real host observations, not simulated)"
                } else {
                    "host-run (recorded real host observations; not simulated)"
                },
                deviation_rows.len(),
                count(skilltest::Deviation::Agree),
                count(skilltest::Deviation::SimOverpredict),
                count(skilltest::Deviation::SimUnderpredict),
                count(skilltest::Deviation::WrongSkill),
                unmatched_runs.len(),
                if host_exec_meta.is_some() { "host-exec" } else { "host-run" },
                opts.host_min_pass_rate
                    .map(|m| format!("{m:.4}"))
                    .unwrap_or_else(|| "null".into()),
                repeat_stats
                    .iter()
                    .map(|st| format!(
                        "{{\"case\": \"{}\", \"host\": \"{}\", \"expect\": {}, \"runs\": {}, \"correct\": {}, \"never_triggered\": {}, \"wrong_skill\": {}, \"rate\": {:.4}, \"classification\": \"{}\", \"distinct_actuals\": [{}]}}",
                        json_escape(&st.case_id),
                        st.host,
                        st.expect
                            .as_ref()
                            .map(|e| format!("\"{}\"", json_escape(e)))
                            .unwrap_or_else(|| "null".into()),
                        st.runs,
                        st.correct,
                        st.never_triggered,
                        st.wrong_skill,
                        st.rate(),
                        st.classification(),
                        st.distinct_actuals
                            .iter()
                            .map(|a| a
                                .as_ref()
                                .map(|e| format!("\"{}\"", json_escape(e)))
                                .unwrap_or_else(|| "null".into()))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ))
                    .collect::<Vec<_>>()
                    .join(", "),
                rows_json.join(", ")
            )
        } else {
            "null".into()
        };
        outln!(
            "{{\n  \"tool\": \"pipefit\",\n  \"command\": \"skill test\",\n  \"format\": \"{}\",\n  \"sim\": \"{}\",\n  \"note\": \"offline lexical simulation over the host-visible listing; not a measured host trigger rate\",\n  \"ok\": {},\n  \"skills\": [{}],\n  \"results\": [{}],\n  \"summary\": {{\"total\": {}, \"passed\": {}, \"rate\": {:.4}, \"per_skill\": [{}]}},\n  \"baseline\": {},\n  \"host_run\": {}\n}}",
            skilltest::CASES_FORMAT,
            skilltest::SIM_VERSION,
            ok,
            skills
                .iter()
                .map(|s| format!(
                    "{{\"name\": \"{}\", \"dir\": \"{}\"}}",
                    json_escape(&s.name),
                    json_escape(&s.dir.display().to_string())
                ))
                .collect::<Vec<_>>()
                .join(", "),
            results_json.join(", "),
            total,
            passed,
            if total == 0 { 1.0 } else { passed as f64 / total as f64 },
            per_skill_json.join(", "),
            baseline_json,
            host_run_json
        );
    } else {
        match lang {
            Lang::Zh => {
                outln!("pipefit skill test — 触发回归模拟（离线词法模拟，非实测宿主触发率）");
                for r in &results {
                    outln!(
                        "[{}] {} {} 期望={} 预测={} 分数={:.2} 清单={}",
                        if r.pass { "通过" } else { "失败" },
                        r.host,
                        r.id,
                        r.expect.as_deref().unwrap_or("none"),
                        r.predicted.as_deref().unwrap_or("none"),
                        r.score,
                        r.listing_status
                    );
                }
                for r in &rates {
                    outln!(
                        "{} {} 模拟触发通过率 {}/{} = {:.0}%",
                        r.host,
                        r.skill,
                        r.passed,
                        r.expected,
                        r.rate() * 100.0
                    );
                }
                for (host, skill, base, now) in &baseline_deltas {
                    outln!(
                        "基线对比 {host} {skill}: {:.0}% -> {:.0}%",
                        base * 100.0,
                        now * 100.0
                    );
                }
                if opts.host_run.is_some() || host_exec_meta.is_some() {
                    if let Some((ver, label, out_path)) = &host_exec_meta {
                        outln!(
                            "自动宿主回归（--host-exec，pipefit 刚亲自调用本机宿主，非模拟）：宿主版本={ver} 调用={label} 记录文件={}",
                            out_path
                                .as_ref()
                                .map(|p| p.display().to_string())
                                .unwrap_or_else(|| "未保存（加 --host-out 保存）".into())
                        );
                    }
                    outln!(
                        "实测对比（host-run，真实宿主记录，非模拟）：对比 {} 条，未匹配 {} 条",
                        deviation_rows.len(),
                        unmatched_runs.len()
                    );
                    for r in &deviation_rows {
                        outln!(
                            "[{}] {} {} 宿主版本={} 模型={} 日期={} 期望={} 模拟预测={} 实测={}",
                            r.deviation.label(),
                            r.run.host,
                            r.run.case_id,
                            r.run.host_version,
                            r.run.model,
                            r.run.date,
                            r.expect.as_deref().unwrap_or("none"),
                            r.predicted.as_deref().unwrap_or("none"),
                            r.run.actual.as_deref().unwrap_or("none")
                        );
                        if let Some(calls) = &r.run.tool_calls {
                            outln!("    工具调用 tool_calls=[{}]", calls.join(", "));
                        }
                        if let Some(outcome) = r.run.outcome_matches_expected {
                            outln!("    结果符合预期 outcome_matches_expected={outcome}");
                        }
                        if r.prompt_matches == Some(false) {
                            outln!("    警告：记录的 prompt 与用例 prompt 不一致，本行不构成该用例的证据");
                        }
                        if r.expect_matches == Some(false) {
                            outln!("    警告：记录的期望 skill 与用例期望不一致");
                        }
                    }
                    for u in &unmatched_runs {
                        outln!(
                            "[unmatched] {} {} 本次模拟无此用例/宿主，未对比（记录保留）",
                            u.host,
                            u.case_id
                        );
                    }
                }
                for st in &repeat_stats {
                    outln!(
                        "重复运行统计 {} {} 期望={} 正确 {}/{} = {:.0}% 未触发={} 误触发={} 分类={}{}",
                        st.host,
                        st.case_id,
                        st.expect.as_deref().unwrap_or("none"),
                        st.correct,
                        st.runs,
                        st.rate() * 100.0,
                        st.never_triggered,
                        st.wrong_skill,
                        st.classification(),
                        opts.host_min_pass_rate
                            .map(|m| format!(" 最低通过率={:.0}% {}", m * 100.0, if st.rate() >= m { "达标" } else { "未达标，阻断" }))
                            .unwrap_or_default()
                    );
                }
                outln!("汇总：{passed}/{total} 通过");
            }
            Lang::En => {
                outln!(
                    "pipefit skill test — simulated trigger regression (offline lexical sim, not a measured host trigger rate)"
                );
                for r in &results {
                    outln!(
                        "[{}] {} {} expect={} predicted={} score={:.2} listing={}",
                        if r.pass { "PASS" } else { "FAIL" },
                        r.host,
                        r.id,
                        r.expect.as_deref().unwrap_or("none"),
                        r.predicted.as_deref().unwrap_or("none"),
                        r.score,
                        r.listing_status
                    );
                }
                for r in &rates {
                    outln!(
                        "{} {} simulated trigger pass rate {}/{} = {:.0}%",
                        r.host,
                        r.skill,
                        r.passed,
                        r.expected,
                        r.rate() * 100.0
                    );
                }
                for (host, skill, base, now) in &baseline_deltas {
                    outln!(
                        "baseline {host} {skill}: {:.0}% -> {:.0}%",
                        base * 100.0,
                        now * 100.0
                    );
                }
                if opts.host_run.is_some() || host_exec_meta.is_some() {
                    if let Some((ver, label, out_path)) = &host_exec_meta {
                        outln!(
                            "automatic host regression (--host-exec; pipefit just drove the local host CLI, not simulated): host_version={ver} invocation={label} record_file={}",
                            out_path
                                .as_ref()
                                .map(|p| p.display().to_string())
                                .unwrap_or_else(|| "not saved (add --host-out to save)".into())
                        );
                    }
                    outln!(
                        "host-run comparison (recorded real host observations, not simulated): {} compared, {} unmatched",
                        deviation_rows.len(),
                        unmatched_runs.len()
                    );
                    for r in &deviation_rows {
                        outln!(
                            "[{}] {} {} host_version={} model={} date={} expect={} sim_predicted={} host_actual={}",
                            r.deviation.label(),
                            r.run.host,
                            r.run.case_id,
                            r.run.host_version,
                            r.run.model,
                            r.run.date,
                            r.expect.as_deref().unwrap_or("none"),
                            r.predicted.as_deref().unwrap_or("none"),
                            r.run.actual.as_deref().unwrap_or("none")
                        );
                        if let Some(calls) = &r.run.tool_calls {
                            outln!("    tool_calls=[{}]", calls.join(", "));
                        }
                        if let Some(outcome) = r.run.outcome_matches_expected {
                            outln!("    outcome_matches_expected={outcome}");
                        }
                        if r.prompt_matches == Some(false) {
                            outln!("    warning: recorded prompt differs from the case prompt; this row is not evidence about the case as written");
                        }
                        if r.expect_matches == Some(false) {
                            outln!("    warning: recorded expect_skill differs from the case expectation");
                        }
                    }
                    for u in &unmatched_runs {
                        outln!(
                            "[unmatched] {} {} no simulated result for this case/host in this run (record kept, not compared)",
                            u.host, u.case_id
                        );
                    }
                }
                for st in &repeat_stats {
                    outln!(
                        "repeat stats {} {} expect={} correct {}/{} = {:.0}% never_triggered={} wrong_skill={} classification={}{}",
                        st.host,
                        st.case_id,
                        st.expect.as_deref().unwrap_or("none"),
                        st.correct,
                        st.runs,
                        st.rate() * 100.0,
                        st.never_triggered,
                        st.wrong_skill,
                        st.classification(),
                        opts.host_min_pass_rate
                            .map(|m| format!(" min_pass_rate={:.0}% {}", m * 100.0, if st.rate() >= m { "met" } else { "NOT met, blocked" }))
                            .unwrap_or_default()
                    );
                }
                outln!("summary: {passed}/{total} passed");
            }
        }
    }
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

/// JSON rendering of a lock source pin (additive field).
fn lock_source_json(source: &skilltest::LockSource) -> String {
    let opt = |v: &Option<String>| {
        v.as_ref()
            .map(|x| format!("\"{}\"", json_escape(x)))
            .unwrap_or_else(|| "null".into())
    };
    let list = |items: &[String]| {
        format!(
            "[{}]",
            items
                .iter()
                .map(|x| format!("\"{}\"", json_escape(x)))
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    format!(
        "{{\"repository\": {}, \"commit\": {}, \"skill_path\": {}, \"version\": {}, \"dependencies\": {}, \"network\": {}, \"remote_resources\": [{}]}}",
        opt(&source.repository),
        opt(&source.commit),
        opt(&source.skill_path),
        opt(&source.version),
        list(&source.dependencies),
        opt(&source.network),
        source
            .remote_resources
            .iter()
            .map(|r| format!(
                "{{\"url\": \"{}\", \"sha256\": \"{}\"}}",
                json_escape(&r.url),
                r.sha256
            ))
            .collect::<Vec<_>>()
            .join(", ")
    )
}

fn lock_audit_json(audit: &skilltest::LockAudit) -> String {
    let opt = |v: &Option<String>| {
        v.as_ref()
            .map(|x| format!("\"{}\"", json_escape(x)))
            .unwrap_or_else(|| "null".into())
    };
    let regression = match &audit.regression {
        Some(r) => format!(
            "{{\"host\": {}, \"host_version\": {}, \"model\": {}, \"date\": {}, \"runs\": {}, \"passed\": {}, \"file_sha256\": {}, \"result_hash\": {}}}",
            opt(&r.host),
            opt(&r.host_version),
            opt(&r.model),
            opt(&r.date),
            r.runs.map(|n| n.to_string()).unwrap_or_else(|| "null".into()),
            r.passed.map(|n| n.to_string()).unwrap_or_else(|| "null".into()),
            opt(&r.file_sha256),
            opt(&r.result_hash)
        ),
        None => "null".into(),
    };
    format!(
        "{{\"pipefit_version\": {}, \"rules\": {}, \"cases_sha256\": {}, \"last_test\": {}, \"agent\": {}, \"agent_version\": {}, \"model\": {}, \"model_version\": {}, \"permission_mode\": {}, \"network_mode\": {}, \"environment\": {{\"os\": {}, \"arch\": {}}}, \"regression\": {}}}",
        opt(&audit.pipefit_version),
        opt(&audit.rules),
        opt(&audit.cases_sha256),
        opt(&audit.last_test),
        opt(&audit.agent),
        opt(&audit.agent_version),
        opt(&audit.model),
        opt(&audit.model_version),
        opt(&audit.permission_mode),
        opt(&audit.network_mode),
        opt(&audit.environment.os),
        opt(&audit.environment.arch),
        regression
    )
}

/// Summarize a recorded host-run file into the lock regression
/// block. Passed = outcome recorded as matching, else actual ==
/// recorded expectation; runs with neither recorded count as
/// not passed (never invented as passes).
fn regression_summary(path: &Path, lang: Lang) -> Result<skilltest::LockRegression, ExitCode> {
    let bytes = std::fs::read(path).map_err(|e| {
        internal_error(
            &match lang {
                Lang::Zh => format!("无法读取回归记录 {}：{e}", path.display()),
                Lang::En => format!("cannot read regression record {}: {e}", path.display()),
            },
            lang,
        )
    })?;
    let text = String::from_utf8_lossy(&bytes);
    let runs = skilltest::parse_host_runs(strip_bom(&text))
        .map_err(|e| usage_error(&format!("{}: {e}", path.display()), lang))?;
    let passed = runs
        .iter()
        .filter(|r| {
            r.outcome_matches_expected.unwrap_or_else(|| {
                r.expect_skill
                    .as_ref()
                    .is_some_and(|expect| expect == &r.actual)
            })
        })
        .count() as u64;
    let uniform = |pick: &dyn Fn(&skilltest::HostRun) -> &str| -> Option<String> {
        let first = pick(runs.first()?);
        runs.iter()
            .all(|r| pick(r) == first)
            .then(|| first.to_string())
    };
    let date = runs.iter().map(|r| r.date.clone()).max();
    Ok(skilltest::LockRegression {
        host: uniform(&|r| &r.host),
        host_version: uniform(&|r| &r.host_version),
        model: uniform(&|r| &r.model),
        date,
        runs: Some(runs.len() as u64),
        passed: Some(passed),
        file_sha256: Some(sha256::sha256_hex(&bytes)),
        result_hash: Some(sha256::sha256_hex(
            format!("runs={} passed={}", runs.len(), passed).as_bytes(),
        )),
    })
}

/// `skill lock <dir>` writes skill.lock; `--check` verifies the
/// folder still matches it (exit 1 on drift). With `--cases`, the
/// cases file hash is pinned and the simulated test summary is
/// recorded as `last-test` (failures are recorded, not hidden;
/// locking itself still succeeds).
fn cmd_skill_lock(opts: &Opts, target: &str, lang: Lang) -> ExitCode {
    let dir = Path::new(target);
    let lock_path = opts
        .out
        .clone()
        .unwrap_or_else(|| dir.join(skilltest::LOCK_NAME));
    if opts.check {
        let text = match std::fs::read_to_string(&lock_path) {
            Ok(t) => t,
            Err(e) => {
                return internal_error(
                    &match lang {
                        Lang::Zh => format!("无法读取 {}：{e}", lock_path.display()),
                        Lang::En => format!("cannot read {}: {e}", lock_path.display()),
                    },
                    lang,
                )
            }
        };
        let lock = match skilltest::parse_lock(strip_bom(&text)) {
            Ok(l) => l,
            Err(e) => return usage_error(&format!("{}: {e}", lock_path.display()), lang),
        };
        // Source drift: compare the pin against what is
        // detectable now (enclosing git checkout, frontmatter
        // version). Undetectable fields are not claimed either way.
        let current_version = skilltest::load_skill(dir).ok().and_then(|i| i.version);
        let current_source = skilltest::detect_source(dir, current_version.as_deref());
        let mut drift = match skilltest::check_lock(&lock, dir, Some(&current_source)) {
            Ok(d) => d,
            Err(e) => return internal_error(&e, lang),
        };
        // Permission drift gets its own line: a widened
        // allowed-tools is the change reviewers must not miss,
        // even though the SKILL.md hash already moved.
        if let Ok(info) = skilltest::load_skill(dir) {
            if info.allowed_tools != lock.allowed_tools {
                drift.push(format!(
                    "changed: allowed-tools [{}] -> [{}]",
                    lock.allowed_tools.join(", "),
                    info.allowed_tools.join(", ")
                ));
                drift.sort();
            }
        }
        if let Some(cases_path) = &opts.cases {
            match std::fs::read(cases_path) {
                Ok(bytes) => {
                    let hash = sha256::sha256_hex(&bytes);
                    if lock.audit.cases_sha256.as_deref() != Some(hash.as_str()) {
                        drift.push(format!("changed: cases file {}", cases_path.display()));
                    }
                }
                Err(e) => {
                    return internal_error(
                        &match lang {
                            Lang::Zh => {
                                format!("无法读取用例文件 {}：{e}", cases_path.display())
                            }
                            Lang::En => {
                                format!("cannot read cases file {}: {e}", cases_path.display())
                            }
                        },
                        lang,
                    )
                }
            }
        }
        // Audit drift: rules/agent/model pins and regression
        // freshness (only when a max age is required).
        let today = match config_today(lang) {
            Ok(t) => t,
            Err(e) => return usage_error(&e, lang),
        };
        drift.extend(skilltest::check_audit_drift(
            &lock,
            VERSION,
            &today,
            opts.max_regression_age_days,
            opts.agent.as_deref(),
            opts.model.as_deref(),
            opts.agent_version.as_deref(),
        ));
        drift.sort();
        drift.dedup();
        // `note:` lines are provenance information (e.g. HEAD
        // moved since locking), not drift failures.
        let ok = drift.iter().all(|d| d.starts_with("note: "));
        if opts.json {
            let drift_json: Vec<String> = drift
                .iter()
                .map(|d| format!("\"{}\"", json_escape(d)))
                .collect();
            outln!(
                "{{\"tool\": \"pipefit\", \"command\": \"skill lock --check\", \"format\": \"{}\", \"skill\": \"{}\", \"lock\": \"{}\", \"ok\": {}, \"files_checked\": {}, \"source\": {}, \"audit\": {}, \"drift\": [{}]}}",
                skilltest::LOCK_FORMAT,
                json_escape(&lock.name),
                json_escape(&lock_path.display().to_string()),
                ok,
                lock.files.len(),
                lock_source_json(&lock.source),
                lock_audit_json(&lock.audit),
                drift_json.join(", ")
            );
        } else if ok {
            for d in &drift {
                outln!("[{}] {}", lang.pick("NOTE", "提示"), d);
            }
            match lang {
                Lang::Zh => outln!(
                    "skill.lock 校验通过：{}（{} 个文件无漂移）",
                    lock.name,
                    lock.files.len()
                ),
                Lang::En => outln!(
                    "skill.lock OK: {} ({} files, no drift)",
                    lock.name,
                    lock.files.len()
                ),
            }
        } else {
            for d in &drift {
                outln!("[{}] {}", lang.pick("DRIFT", "漂移"), d);
            }
            match lang {
                Lang::Zh => outln!("skill.lock 校验未通过：{} 处漂移", drift.len()),
                Lang::En => outln!("skill.lock FAILED: {} drift item(s)", drift.len()),
            }
        }
        return if ok {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(1)
        };
    }

    let info = match skilltest::load_skill(dir) {
        Ok(i) => i,
        Err(e) => return internal_error(&e, lang),
    };
    let files = match skilltest::hash_skill_files(dir) {
        Ok(f) => f,
        Err(e) => return internal_error(&e, lang),
    };
    let mut cases_hash = None;
    let mut last_test = None;
    if let Some(cases_path) = &opts.cases {
        let bytes = match std::fs::read(cases_path) {
            Ok(b) => b,
            Err(e) => {
                return internal_error(
                    &match lang {
                        Lang::Zh => format!("无法读取用例文件 {}：{e}", cases_path.display()),
                        Lang::En => {
                            format!("cannot read cases file {}: {e}", cases_path.display())
                        }
                    },
                    lang,
                )
            }
        };
        cases_hash = Some(sha256::sha256_hex(&bytes));
        let text = String::from_utf8_lossy(&bytes);
        match skilltest::parse_cases(strip_bom(&text)) {
            Ok(cases) => {
                // Only cases about this skill (or expecting no
                // trigger) belong in its lock; cases for sibling
                // skills would record phantom failures.
                let cases: Vec<skilltest::Case> = cases
                    .into_iter()
                    .filter(|c| c.expect.as_deref().is_none_or(|e| e == info.name))
                    .collect();
                let results = skilltest::run_cases(
                    &cases,
                    std::slice::from_ref(&info),
                    &[describe::Agent::ClaudeCode, describe::Agent::Codex],
                    None,
                );
                let passed = results.iter().filter(|r| r.pass).count();
                last_test = Some(format!(
                    "cases={} passed={} hosts=claude-code,codex sim={}",
                    results.len(),
                    passed,
                    skilltest::SIM_VERSION
                ));
            }
            Err(e) => return usage_error(&format!("{}: {e}", cases_path.display()), lang),
        }
    }
    // Source pin: auto-detect repository/commit/skill_path from
    // the enclosing git checkout (read-only .git parsing, URL
    // userinfo stripped) and version from frontmatter. Declared
    // fields (dependencies/network/remote-resources) and any pin
    // detection cannot see right now are preserved from the
    // existing lock, so hand-edited declarations survive re-lock.
    let mut source = skilltest::detect_source(dir, info.version.as_deref());
    // Audit pin: current pipefit/rules/environment plus whatever
    // the caller declares (agent/model/permission/network) and a
    // regression summary from a recorded host-run file. Declared
    // audit fields survive re-lock like source declarations.
    let mut audit = skilltest::LockAudit::current(VERSION);
    audit.cases_sha256 = cases_hash.clone();
    audit.last_test = last_test.clone();
    audit.agent = opts.agent.clone();
    audit.agent_version = opts.agent_version.clone();
    audit.model = opts.model.clone();
    audit.model_version = opts.model_version.clone();
    audit.permission_mode = opts.permission_mode.clone();
    audit.network_mode = opts.network_mode.clone();
    if let Some(regression_path) = &opts.regression {
        match regression_summary(regression_path, lang) {
            Ok(summary) => {
                if audit.agent.is_none() {
                    audit.agent = summary.host.clone();
                }
                if audit.agent_version.is_none() {
                    audit.agent_version = summary.host_version.clone();
                }
                if audit.model.is_none() {
                    audit.model = summary.model.clone();
                }
                audit.regression = Some(summary);
            }
            Err(code) => return code,
        }
    }
    if let Ok(old_text) = std::fs::read_to_string(&lock_path) {
        if let Ok(old) = skilltest::parse_lock(strip_bom(&old_text)) {
            if audit.cases_sha256.is_none() {
                audit.cases_sha256 = old.audit.cases_sha256.clone();
            }
            if audit.last_test.is_none() {
                audit.last_test = old.audit.last_test.clone();
            }
            if audit.agent.is_none() {
                audit.agent = old.audit.agent.clone();
            }
            if audit.agent_version.is_none() {
                audit.agent_version = old.audit.agent_version.clone();
            }
            if audit.model.is_none() {
                audit.model = old.audit.model.clone();
            }
            if audit.model_version.is_none() {
                audit.model_version = old.audit.model_version.clone();
            }
            if audit.permission_mode.is_none() {
                audit.permission_mode = old.audit.permission_mode.clone();
            }
            if audit.network_mode.is_none() {
                audit.network_mode = old.audit.network_mode.clone();
            }
            if audit.regression.is_none() {
                audit.regression = old.audit.regression.clone();
            }
            if source.repository.is_none() {
                source.repository = old.source.repository;
            }
            if source.commit.is_none() {
                source.commit = old.source.commit;
            }
            if source.skill_path.is_none() {
                source.skill_path = old.source.skill_path;
            }
            if source.version.is_none() {
                source.version = old.source.version;
            }
            source.dependencies = old.source.dependencies;
            source.network = old.source.network;
            source.remote_resources = old.source.remote_resources;
        }
    }
    let text = skilltest::render_lock_audit(&info, &files, &source, &audit);
    if let Err(e) = std::fs::write(&lock_path, &text) {
        return internal_error(
            &match lang {
                Lang::Zh => format!("无法写入 {}：{e}", lock_path.display()),
                Lang::En => format!("cannot write {}: {e}", lock_path.display()),
            },
            lang,
        );
    }
    if opts.json {
        outln!(
            "{{\"tool\": \"pipefit\", \"command\": \"skill lock\", \"format\": \"{}\", \"skill\": \"{}\", \"lock\": \"{}\", \"files\": {}, \"allowed_tools\": [{}], \"source\": {}, \"audit\": {}, \"last_test\": {}}}",
            skilltest::LOCK_FORMAT,
            json_escape(&info.name),
            json_escape(&lock_path.display().to_string()),
            files.len(),
            info.allowed_tools
                .iter()
                .map(|t| format!("\"{}\"", json_escape(t)))
                .collect::<Vec<_>>()
                .join(", "),
            lock_source_json(&source),
            lock_audit_json(&audit),
            last_test
                .as_ref()
                .map(|t| format!("\"{}\"", json_escape(t)))
                .unwrap_or_else(|| "null".into())
        );
    } else {
        match lang {
            Lang::Zh => outln!(
                "已写 {}：{}（{} 个文件哈希已锁定）",
                lock_path.display(),
                info.name,
                files.len()
            ),
            Lang::En => outln!(
                "wrote {}: {} ({} file hashes locked)",
                lock_path.display(),
                info.name,
                files.len()
            ),
        }
        if let Some(t) = &last_test {
            outln!("last-test: {t}");
        }
    }
    ExitCode::SUCCESS
}

/// `pipefit init [dir]` — one-command onboarding: GitHub Action
/// (static|sim|host), skill-tests.yaml, pre-commit, pipefit.toml
/// (SARIF upload wired in the workflow) plus skill.lock for the
/// detected skill. Existing files are never overwritten unless
/// `--force`; host mode is generated disabled (self-hosted only).
fn cmd_init(args: &[String], initial_lang: Lang) -> ExitCode {
    let opts = match parse_opts(args, initial_lang) {
        Ok(o) => o,
        Err(e) => return usage_error(&e, initial_lang),
    };
    let lang = opts.lang;
    if opts.help {
        out!("{}", help_text(lang));
        return ExitCode::SUCCESS;
    }
    if let Err(e) = reject_unsupported(
        &opts,
        "init",
        &[
            "--help",
            "--json",
            "--no-color",
            "--lang",
            "--mode",
            "--skill-dir",
            "--force",
        ],
        lang,
    ) {
        return usage_error(&e, lang);
    }
    if opts.positional.len() > 1 {
        return usage_error(
            lang.pick("init takes at most one directory", "init 最多接受一个目录"),
            lang,
        );
    }
    let dir = PathBuf::from(opts.positional.first().map(|s| s.as_str()).unwrap_or("."));
    let mode = opts.mode.clone().unwrap_or_else(|| "static".into());
    if !matches!(mode.as_str(), "static" | "sim" | "host") {
        return usage_error(
            &match lang {
                Lang::Zh => format!("--mode 只能是 static|sim|host，拿到 `{mode}`"),
                Lang::En => format!("--mode must be static|sim|host, got `{mode}`"),
            },
            lang,
        );
    }
    let mut report = match init::run_init(&init::InitOptions {
        dir: dir.clone(),
        skill_dir: opts.skill_dir.clone(),
        mode: mode.clone(),
        force: opts.force,
        lang_zh: matches!(lang, Lang::Zh),
    }) {
        Ok(r) => r,
        Err(e) => return usage_error(&e, lang),
    };
    // skill.lock for the detected skill (placeholder my-skill has
    // no SKILL.md yet, so there is nothing honest to lock).
    let skill_path = if report.skill_dir == "." {
        dir.clone()
    } else {
        dir.join(&report.skill_dir)
    };
    if skill_path.join("SKILL.md").is_file() {
        let lock_path = skill_path.join(skilltest::LOCK_NAME);
        let lock_rel = if report.skill_dir == "." {
            skilltest::LOCK_NAME.to_string()
        } else {
            format!("{}/{}", report.skill_dir, skilltest::LOCK_NAME)
        };
        if lock_path.exists() && !opts.force {
            report.skipped.push(lock_rel);
        } else {
            match skilltest::load_skill(&skill_path)
                .and_then(|info| skilltest::hash_skill_files(&skill_path).map(|f| (info, f)))
            {
                Ok((info, files)) => {
                    let source = skilltest::detect_source(&skill_path, info.version.as_deref());
                    let mut audit = skilltest::LockAudit::current(VERSION);
                    if let Ok(bytes) = std::fs::read(dir.join("skill-tests.yaml")) {
                        audit.cases_sha256 = Some(sha256::sha256_hex(&bytes));
                    }
                    let text = skilltest::render_lock_audit(&info, &files, &source, &audit);
                    match std::fs::write(&lock_path, text) {
                        Ok(()) => report.created.push(lock_rel),
                        Err(e) => {
                            return internal_error(
                                &match lang {
                                    Lang::Zh => {
                                        format!("无法写入 {}：{e}", lock_path.display())
                                    }
                                    Lang::En => {
                                        format!("cannot write {}: {e}", lock_path.display())
                                    }
                                },
                                lang,
                            )
                        }
                    }
                }
                Err(e) => return internal_error(&e, lang),
            }
        }
    }
    if opts.json {
        let list = |items: &[String]| {
            items
                .iter()
                .map(|x| format!("\"{}\"", json_escape(x)))
                .collect::<Vec<_>>()
                .join(", ")
        };
        outln!(
            "{{\"tool\": \"pipefit\", \"command\": \"init\", \"mode\": \"{}\", \"skill_dir\": \"{}\", \"skill_name\": {}, \"created\": [{}], \"skipped\": [{}]}}",
            json_escape(&mode),
            json_escape(&report.skill_dir),
            report
                .skill_name
                .as_ref()
                .map(|n| format!("\"{}\"", json_escape(n)))
                .unwrap_or_else(|| "null".into()),
            list(&report.created),
            list(&report.skipped)
        );
    } else {
        for f in &report.created {
            outln!("{} {f}", lang.pick("created", "已生成"));
        }
        for f in &report.skipped {
            outln!(
                "{} {f} {}",
                lang.pick("skipped", "跳过"),
                lang.pick("(exists; --force overwrites)", "（已存在；--force 覆盖）")
            );
        }
        match lang {
            Lang::Zh => {
                outln!("下一步：编辑 skill-tests.yaml 的 TODO 用例，然后");
                outln!(
                    "  pipefit skill test {} --cases skill-tests.yaml",
                    report.skill_dir
                );
                if mode == "host" {
                    outln!("host 模式默认禁用：只在自托管 runner 上手动启用（消耗额度、非沙箱）。");
                }
            }
            Lang::En => {
                outln!("next: edit the TODO case in skill-tests.yaml, then");
                outln!(
                    "  pipefit skill test {} --cases skill-tests.yaml",
                    report.skill_dir
                );
                if mode == "host" {
                    outln!("host mode ships disabled: enable only on a self-hosted runner (spends quota, not a sandbox).");
                }
            }
        }
    }
    ExitCode::SUCCESS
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
        Some("init") => cmd_init(&args[1..], lang),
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
    fn write_atomically_replaces_and_leaves_no_temp() {
        let dir = std::env::temp_dir().join(format!("pipefit-atomic-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("host-run.yaml");
        std::fs::write(&path, "old evidence\n").unwrap();
        write_atomically(&path, "new evidence\n").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "new evidence\n");
        let leftovers: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains("pipefit-tmp"))
            .collect();
        assert!(leftovers.is_empty(), "temp file left behind");
        // A target in a missing directory fails without creating
        // anything (and without touching the existing file).
        assert!(write_atomically(&dir.join("nope/host-run.yaml"), "x").is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "new evidence\n");
        let _ = std::fs::remove_dir_all(&dir);
    }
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
