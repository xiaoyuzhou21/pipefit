use super::json::Value;
use super::probe::{duplicate_tools, probe_server, ProbeResult};
use super::{
    assumptions, command_launcher, discover_mcp_servers_with_warnings,
    discover_skills_with_warnings, duplicate_names, estimate_mcp_bill, parse_context,
    parse_skill_md, simulate, stress, url_facts, Agent, McpServer, ScanOptions, Simulation, Skill,
    Status, RULES_VERSION,
};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Lang {
    #[default]
    Zh,
    En,
}

impl Lang {
    fn code(&self) -> &'static str {
        match self {
            Lang::Zh => "zh",
            Lang::En => "en",
        }
    }
    /// --lang wins; else follow locale (LC_ALL/LANGUAGE/LANG); Chinese is
    /// the default when the locale says nothing recognisable.
    fn detect(flag: Option<&str>) -> Result<Lang, String> {
        match flag {
            Some("zh") | Some("zh-CN") | Some("cn") => return Ok(Lang::Zh),
            Some("en") | Some("en-US") => return Ok(Lang::En),
            Some(other) => return Err(format!("unknown --lang '{other}' (expected zh or en)")),
            None => {}
        }
        for var in ["LC_ALL", "LANGUAGE", "LANG"] {
            if let Ok(v) = std::env::var(var) {
                let v = v.to_ascii_lowercase();
                if v.contains("zh") {
                    return Ok(Lang::Zh);
                }
                if v.starts_with("en") {
                    return Ok(Lang::En);
                }
            }
        }
        Ok(Lang::Zh)
    }
    fn t<'a>(&self, zh: &'a str, en: &'a str) -> &'a str {
        match self {
            Lang::Zh => zh,
            Lang::En => en,
        }
    }
}

const HELP_EN: &str = "\
pipefit describe — installed a skill/MCP but it never triggers?
Offline simulator of the listing Claude Code / Codex actually see:
which descriptions are truncated / name-only / omitted, which trigger
words fell past the cut, and what your MCP tool definitions cost per turn.

USAGE:
  pipefit describe [check] [options]        one-screen bill (default command)
  pipefit describe scan [options]           discovered skills + MCP servers
  pipefit describe simulate [options]       per-skill listing simulation
  pipefit describe mcp [options]            MCP server bill (estimate, or --probe)
  pipefit describe stress <skill> [options] author test: survival vs installed count
  pipefit mcp                run as an MCP stdio server (read-only)

OPTIONS:
  --path <dir>          scan this dir instead of defaults (repeatable);
                        a dir containing SKILL.md files and/or MCP configs
  --mcp-config <file>   extra MCP config file (repeatable)
  --include-defaults    also scan ~/.claude/skills, ~/.codex/skills,
                        ./.claude/skills, ~/.claude.json, .mcp.json, ...
  --agent <name>        claude-code | codex | both   (default: both for
                        check, claude-code for simulate/stress)
  --context <size>      context window: 200k (default), 1m, 1000000, unknown
  --lang <zh|en>        interface language (default: follow locale,
                        Chinese when the locale is unset/other)
  --json                machine-readable output
  --no-fail             always exit 0 (default: exit 1 on name-only /
                        omitted / duplicate / warning / nothing-found
                        findings, 2 on usage errors)
  --probe               mcp/check only: actually spawn configured stdio MCP
                        servers and measure tools/list. OFF by default —
                        pipefit describe never runs configured commands unasked.
  --probe-timeout-ms N  per-server probe timeout (default 5000)
  --assume-tools N      estimate assumption: tools per MCP server (default 10)
  --assume-tokens N     estimate assumption: tokens per tool def (default 400)
  --installed <list>    stress counts, e.g. 15,30,60 (default)
  --filler-chars N      stress filler description length (default 400)
  -h, --help            this help
  -V, --version         version

Simulation rules: public docs, 2026-12 (Claude Code: description+when_to_use
capped at 1536 chars, listing budget ~1% of context, overflow drops
descriptions; Codex: 1024-char entries, ~2% of context / 8000 chars if
unknown, shorten first then omit). Visibility simulation only — not a
trigger-rate guarantee. Read-only and offline except explicit --probe.
Config secrets are redacted: URL/command/args/env/header values are never
printed, only presence and counts.
";

const HELP_ZH: &str = "\
pipefit describe — 装了技能 / MCP 却不触发？
离线模拟 Claude Code / Codex 实际看到的技能清单（listing）：哪些描述被截断、
只剩名字、被整体省略，哪些触发词掉到了截断点之后，以及 MCP 工具定义每轮
要烧多少 token。

用法：
  pipefit describe [check] [选项]           一屏账单（默认命令）
  pipefit describe scan [选项]              发现的技能 + MCP server
  pipefit describe simulate [选项]          逐技能清单模拟
  pipefit describe mcp [选项]               MCP 账单（估算，或 --probe 实测）
  pipefit describe stress <技能> [选项]     作者压力测试：装多少个还存活
  pipefit mcp                作为 MCP stdio server 运行（只读）

选项：
  --path <目录>         扫描此目录而非默认位置（可重复）
  --mcp-config <文件>   额外 MCP 配置文件（可重复）
  --include-defaults    同时扫描 ~/.claude/skills、~/.codex/skills、
                        ./.claude/skills、~/.claude.json、.mcp.json 等
  --agent <名称>        claude-code | codex | both（check 默认 both，
                        simulate/stress 默认 claude-code）
  --context <大小>      上下文窗口：200k（默认）、1m、1000000、unknown
  --lang <zh|en>        界面语言（默认跟随 locale，未设置/其他时中文）
  --json                机器可读输出
  --no-fail             恒退出 0（默认：只剩名字/被省略/重名/警告/什么都
                        没发现时退出 1，用法错误退出 2）
  --probe               仅 mcp/check：真启动配置的 stdio MCP server 实测
                        tools/list。默认关——绝不擅自执行配置里的命令。
  --probe-timeout-ms N  每 server 探针超时（默认 5000）
  --assume-tools N      估算假设：每 MCP server 工具数（默认 10）
  --assume-tokens N     估算假设：每工具定义 token 数（默认 400）
  --installed <列表>    stress 安装量，如 15,30,60（默认）
  --filler-chars N      stress 填充描述长度（默认 400）
  -h, --help            本帮助
  -V, --version         版本

模拟规则：2026-12 公开文档（Claude Code：description+when_to_use 上限 1536
字符，清单预算约上下文 1%，溢出丢描述；Codex：单条 1024 字符，约 2% /
未知窗口 8000 字符，先缩短后省略）。只是可见性模拟，不保证触发率。
除显式 --probe 外只读、离线。配置密钥一律脱敏：URL/command/args/env/
header 的值永不打印，只报存在与计数。
";

#[derive(Default)]
struct Args {
    cmd: String,
    positional: Vec<String>,
    paths: Vec<PathBuf>,
    mcp_configs: Vec<PathBuf>,
    include_defaults: bool,
    agent: Option<String>,
    context: Option<u64>,
    json: bool,
    no_fail: bool,
    probe: bool,
    probe_timeout_ms: u64,
    assume_tools: u64,
    assume_tokens: u64,
    installed: Vec<usize>,
    filler_chars: usize,
    lang: Lang,
}

fn parse_args(argv: &[String]) -> Result<Args, String> {
    // Language first (help/errors follow it), then the rest.
    let mut lang_flag: Option<String> = None;
    let mut i = 0;
    while i < argv.len() {
        if argv[i] == "--lang" {
            lang_flag = argv.get(i + 1).cloned();
            if lang_flag.is_none() {
                return Err("--lang needs a value (zh or en)".into());
            }
            i += 1;
        } else if let Some(v) = argv[i].strip_prefix("--lang=") {
            lang_flag = Some(v.to_string());
        }
        i += 1;
    }
    let lang = Lang::detect(lang_flag.as_deref())?;
    let mut a = Args {
        cmd: "check".into(),
        context: Some(200_000),
        probe_timeout_ms: 5000,
        assume_tools: 10,
        assume_tokens: 400,
        installed: vec![15, 30, 60],
        filler_chars: 400,
        lang,
        ..Default::default()
    };
    let mut i = 0;
    let mut cmd_set = false;
    while i < argv.len() {
        let arg = &argv[i];
        let next = |i: &mut usize| -> Result<String, String> {
            *i += 1;
            argv.get(*i)
                .cloned()
                .ok_or_else(|| format!("{arg} needs a value"))
        };
        match arg.as_str() {
            "-h" | "--help" => {
                print!("{}", lang.t(HELP_ZH, HELP_EN));
                std::process::exit(0);
            }
            "-V" | "--version" => {
                println!("pipefit {}", env!("CARGO_PKG_VERSION"));
                std::process::exit(0);
            }
            "--lang" => {
                next(&mut i)?;
            }
            s if s.starts_with("--lang=") => {}
            "--path" => a.paths.push(PathBuf::from(next(&mut i)?)),
            "--mcp-config" => a.mcp_configs.push(PathBuf::from(next(&mut i)?)),
            "--include-defaults" => a.include_defaults = true,
            "--agent" => a.agent = Some(next(&mut i)?),
            "--context" => a.context = parse_context(&next(&mut i)?)?,
            "--json" => a.json = true,
            "--no-fail" => a.no_fail = true,
            "--probe" => a.probe = true,
            "--probe-timeout-ms" => {
                a.probe_timeout_ms = next(&mut i)?
                    .parse()
                    .map_err(|_| "bad --probe-timeout-ms")?
            }
            "--assume-tools" => {
                a.assume_tools = next(&mut i)?.parse().map_err(|_| "bad --assume-tools")?
            }
            "--assume-tokens" => {
                a.assume_tokens = next(&mut i)?.parse().map_err(|_| "bad --assume-tokens")?
            }
            "--installed" => {
                a.installed = next(&mut i)?
                    .split(',')
                    .map(|x| {
                        x.trim()
                            .parse::<usize>()
                            .map_err(|_| "bad --installed list")
                    })
                    .collect::<Result<_, _>>()?;
            }
            "--filler-chars" => {
                a.filler_chars = next(&mut i)?.parse().map_err(|_| "bad --filler-chars")?
            }
            s if s.starts_with('-') => return Err(format!("unknown flag {s} (see --help)")),
            s => {
                if !cmd_set
                    && matches!(
                        s,
                        "check" | "scan" | "simulate" | "mcp" | "stress" | "mcp-serve"
                    )
                {
                    a.cmd = s.to_string();
                    cmd_set = true;
                } else {
                    a.positional.push(s.to_string());
                }
            }
        }
        i += 1;
    }
    // No silent false-green: explicit inputs must exist, stray arguments
    // and misplaced flags are usage errors, never ignored.
    for p in &a.paths {
        if !p.exists() {
            return Err(format!("--path does not exist: {}", p.display()));
        }
    }
    for p in &a.mcp_configs {
        if !p.is_file() {
            return Err(format!("--mcp-config is not a file: {}", p.display()));
        }
    }
    match a.cmd.as_str() {
        "stress" => {
            if a.positional.len() != 1 {
                return Err(
                    "stress needs exactly one skill: pipefit describe stress <path-to-skill-dir-or-SKILL.md | skill-name>"
                        .into(),
                );
            }
        }
        _ => {
            if !a.positional.is_empty() {
                return Err(format!(
                    "unexpected argument '{}' for {} (see --help)",
                    a.positional[0], a.cmd
                ));
            }
        }
    }
    if a.assume_tools > 100_000 || a.assume_tokens > 1_000_000 {
        return Err("--assume-tools/--assume-tokens implausibly large".into());
    }
    if a.installed.iter().any(|&c| c > 10_000) {
        return Err("--installed counts capped at 10000".into());
    }
    if a.filler_chars > 100_000 {
        return Err("--filler-chars capped at 100000".into());
    }
    if a.probe && !matches!(a.cmd.as_str(), "mcp" | "check") {
        return Err("--probe is only valid with mcp/check".into());
    }
    Ok(a)
}

fn agents_for(a: &Args, default_both: bool) -> Result<Vec<Agent>, String> {
    match a.agent.as_deref() {
        None if default_both => Ok(vec![Agent::ClaudeCode, Agent::Codex]),
        None => Ok(vec![Agent::ClaudeCode]),
        Some("both") => Ok(vec![Agent::ClaudeCode, Agent::Codex]),
        Some(s) => Ok(vec![Agent::parse(s)?]),
    }
}

fn scan_opts(a: &Args) -> ScanOptions {
    ScanOptions {
        paths: a.paths.clone(),
        include_defaults: a.include_defaults,
    }
}

fn obj(pairs: Vec<(&str, Value)>) -> Value {
    Value::Obj(
        pairs
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect::<BTreeMap<_, _>>(),
    )
}
fn s(v: &str) -> Value {
    Value::Str(v.to_string())
}
fn n(v: u64) -> Value {
    Value::Num(v as f64)
}
fn assumptions_json() -> Value {
    Value::Arr(assumptions().iter().map(|x| s(x)).collect())
}
fn warnings_json(w: &[String]) -> Value {
    Value::Arr(w.iter().map(|x| s(x)).collect())
}
fn print_warnings(a: &Args, w: &[String]) {
    for x in w {
        println!("{}: {x}", a.lang.t("警告", "warning"));
    }
}
fn print_assumptions_footer(a: &Args) {
    println!(
        "{}",
        a.lang.t(
            "（可见性模拟，规则 2026-12 公开文档；溢出按发现顺序从尾部丢弃、token 为估算、MCP 无探针账单为假设——完整假设见 --json 的 assumptions；不保证触发率）",
            "(visibility simulation, rules 2026-12 public docs; overflow drops tail-first, tokens estimated, no-probe MCP bill is an assumption — full assumptions in --json; not a trigger-rate guarantee)"
        )
    );
}

fn sim_json(sim: &Simulation) -> Value {
    obj(vec![
        ("agent", s(sim.agent.label())),
        (
            "context_tokens",
            sim.context_tokens.map(n).unwrap_or(Value::Null),
        ),
        ("budget_est_tokens", n(sim.budget_tokens)),
        ("used_est_tokens", n(sim.used_tokens)),
        (
            "counts",
            obj(vec![
                ("visible", n(sim.count(Status::Visible) as u64)),
                ("truncated", n(sim.count(Status::Truncated) as u64)),
                ("shortened", n(sim.count(Status::Shortened) as u64)),
                ("name_only", n(sim.count(Status::NameOnly) as u64)),
                ("omitted", n(sim.count(Status::Omitted) as u64)),
            ]),
        ),
        (
            "entries",
            Value::Arr(
                sim.entries
                    .iter()
                    .map(|e| {
                        obj(vec![
                            ("name", s(&e.name)),
                            ("status", s(e.status.label())),
                            ("full_chars", n(e.full_chars as u64)),
                            ("visible_chars", n(e.visible_chars as u64)),
                            ("est_tokens", n(e.est_tokens)),
                            (
                                "lost_triggers",
                                Value::Arr(e.lost_triggers.iter().map(|t| s(t)).collect()),
                            ),
                            ("path", s(&e.path.display().to_string())),
                        ])
                    })
                    .collect(),
            ),
        ),
    ])
}

/// Redacted server view: presence/counts only. URL host/path/userinfo/query
/// values and command/args/env/header values are never emitted.
fn servers_json(servers: &[McpServer]) -> Value {
    Value::Arr(
        servers
            .iter()
            .map(|sv| {
                let facts = sv.url.as_deref().map(url_facts);
                obj(vec![
                    ("name", s(&sv.name)),
                    ("dialect", s(&sv.dialect)),
                    ("config", s(&sv.config_path.display().to_string())),
                    ("command_present", Value::Bool(sv.command.is_some())),
                    (
                        "command_launcher",
                        sv.command
                            .as_deref()
                            .and_then(command_launcher)
                            .map(s)
                            .unwrap_or(Value::Null),
                    ),
                    ("args_count", n(sv.args.len() as u64)),
                    ("url_present", Value::Bool(sv.url.is_some())),
                    (
                        "url_scheme",
                        facts
                            .as_ref()
                            .and_then(|f| f.scheme)
                            .map(s)
                            .unwrap_or(Value::Null),
                    ),
                    (
                        "url_has_credentials",
                        Value::Bool(facts.as_ref().map(|f| f.has_credentials).unwrap_or(false)),
                    ),
                    (
                        "url_query_param_count",
                        n(facts.as_ref().map(|f| f.query_params).unwrap_or(0) as u64),
                    ),
                    (
                        "url_has_fragment",
                        Value::Bool(facts.as_ref().map(|f| f.has_fragment).unwrap_or(false)),
                    ),
                    ("env_keys", n(sv.env_keys as u64)),
                    ("header_keys", n(sv.header_keys as u64)),
                    ("enabled", Value::Bool(sv.enabled)),
                ])
            })
            .collect(),
    )
}

fn server_human_desc(a: &Args, sv: &McpServer) -> String {
    if let Some(cmd) = &sv.command {
        return match command_launcher(cmd) {
            Some(launcher) => format!(
                "{launcher} ({} {})",
                sv.args.len(),
                a.lang.t("个参数，值已脱敏", "args, values redacted")
            ),
            None => format!(
                "{} ({} {})",
                a.lang
                    .t("自定义命令（已脱敏）", "custom command (redacted)"),
                sv.args.len(),
                a.lang.t("个参数", "args")
            ),
        };
    }
    if let Some(url) = &sv.url {
        let f = url_facts(url);
        let mut bits = vec![a
            .lang
            .t("远程 URL（已脱敏）", "remote URL (redacted)")
            .to_string()];
        if let Some(scheme) = f.scheme {
            bits.push(scheme.to_string());
        }
        if f.has_credentials {
            bits.push(a.lang.t("含凭据", "credentials present").to_string());
        }
        if f.query_params > 0 {
            bits.push(format!(
                "{} {}",
                f.query_params,
                a.lang.t("个 query 参数", "query params")
            ));
        }
        if sv.header_keys > 0 {
            bits.push(format!(
                "{} {}",
                sv.header_keys,
                a.lang
                    .t("个 header（值已脱敏）", "headers (values redacted)")
            ));
        }
        return bits.join(", ");
    }
    a.lang.t("无 command/url", "no command/url").to_string()
}

fn print_sim_human(a: &Args, sim: &Simulation, verbose: bool) {
    println!(
        "{} {} ({} {}, {} ~{} {}, {} ~{}):",
        sim.agent.label(),
        a.lang.t("清单", "listing"),
        a.lang.t("上下文", "context"),
        sim.context_tokens
            .map(|c| format!("{}k", c / 1000))
            .unwrap_or_else(|| a.lang.t("未知", "unknown").into()),
        a.lang.t("预算", "budget"),
        sim.budget_tokens,
        a.lang.t("估算 token", "est. tokens"),
        a.lang.t("已用", "used"),
        sim.used_tokens
    );
    println!(
        "  {} {} · {} {} · {} {} · {} {} · {} {}  ({} {} {})",
        sim.count(Status::Visible),
        a.lang.t("完整可见", "visible"),
        sim.count(Status::Truncated),
        a.lang.t("被截断", "truncated"),
        sim.count(Status::Shortened),
        a.lang.t("被缩短", "shortened"),
        sim.count(Status::NameOnly),
        a.lang.t("只剩名字", "name-only"),
        sim.count(Status::Omitted),
        a.lang.t("被省略", "omitted"),
        a.lang.t("共", "of"),
        sim.entries.len(),
        a.lang.t("个技能", "skills")
    );
    let mut shown = 0usize;
    let hidden_total = sim
        .entries
        .iter()
        .filter(|e| e.status != Status::Visible)
        .count();
    for e in &sim.entries {
        if verbose || (e.status != Status::Visible && shown < 20) {
            shown += 1;
            let lost = if e.lost_triggers.is_empty() {
                String::new()
            } else {
                format!(
                    "  {}: {}",
                    a.lang.t("丢失触发词", "lost"),
                    e.lost_triggers.join(", ")
                )
            };
            println!(
                "  [{:<9}] {:<28} {}/{} {}{}",
                e.status.label(),
                truncate_label(&e.name, 28),
                e.visible_chars,
                e.full_chars,
                a.lang.t("字符", "chars"),
                lost
            );
        }
    }
    if !verbose && hidden_total > 20 {
        println!(
            "  … {} {} — {}",
            hidden_total - 20,
            a.lang.t("个降级技能未列出", "more degraded skill(s)"),
            a.lang.t(
                "跑 `pipefit describe simulate` 看全表",
                "run `pipefit describe simulate` for the full list"
            )
        );
    }
}

fn truncate_label(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let t: String = s.chars().take(max - 1).collect();
        format!("{t}…")
    }
}

struct McpReport {
    servers: Vec<McpServer>,
    warnings: Vec<String>,
    probes: Option<Vec<ProbeResult>>,
}

fn mcp_report(a: &Args) -> McpReport {
    let (servers, warnings) = discover_mcp_servers_with_warnings(&scan_opts(a), &a.mcp_configs);
    let probes = if a.probe {
        eprintln!(
            "pipefit describe: --probe {}, {} MCP server(s), tools/list ({} {}ms)",
            a.lang.t("已给出，启动", "given, spawning"),
            servers.iter().filter(|s| s.enabled).count(),
            a.lang.t("每台超时", "timeout"),
            a.probe_timeout_ms
        );
        Some(
            servers
                .iter()
                .filter(|s| s.enabled)
                .map(|s| probe_server(s, Duration::from_millis(a.probe_timeout_ms)))
                .collect(),
        )
    } else {
        None
    };
    McpReport {
        servers,
        warnings,
        probes,
    }
}

fn mcp_json(a: &Args, r: &McpReport) -> Value {
    let est = estimate_mcp_bill(&r.servers, a.assume_tools, a.assume_tokens);
    let mut pairs = vec![
        ("servers", servers_json(&r.servers)),
        ("warnings", warnings_json(&r.warnings)),
        (
            "estimate",
            obj(vec![
                ("enabled_servers", n(est.enabled as u64)),
                ("assumed_tools_per_server", n(est.assumed_tools_per_server)),
                ("assumed_tokens_per_tool", n(est.assumed_tokens_per_tool)),
                ("est_tools", n(est.est_tools)),
                ("est_tokens_per_turn", n(est.est_tokens_per_turn)),
                (
                    "range_tokens_per_turn",
                    Value::Arr(vec![n(est.low_tokens), n(est.high_tokens)]),
                ),
                (
                    "note",
                    s("estimate from config only; --probe measures real tools/list"),
                ),
            ]),
        ),
        (
            "duplicate_servers",
            Value::Arr(
                duplicate_names(r.servers.iter().map(|x| x.name.as_str()))
                    .iter()
                    .map(|(name, c)| obj(vec![("name", s(name)), ("count", n(*c as u64))]))
                    .collect(),
            ),
        ),
    ];
    if let Some(probes) = &r.probes {
        pairs.push((
            "probe",
            obj(vec![
                (
                    "results",
                    Value::Arr(
                        probes
                            .iter()
                            .map(|p| {
                                obj(vec![
                                    ("server", s(&p.server)),
                                    ("ok", Value::Bool(p.ok)),
                                    ("error", p.error.as_deref().map(s).unwrap_or(Value::Null)),
                                    ("tools", Value::Arr(p.tools.iter().map(|t| s(t)).collect())),
                                    ("definition_chars", n(p.definition_chars as u64)),
                                    ("est_tokens_per_turn", n(p.est_tokens)),
                                ])
                            })
                            .collect(),
                    ),
                ),
                (
                    "total_est_tokens_per_turn",
                    n(probes.iter().map(|p| p.est_tokens).sum()),
                ),
                (
                    "duplicate_tools",
                    Value::Arr(
                        duplicate_tools(probes)
                            .iter()
                            .map(|(t, srvs)| {
                                obj(vec![
                                    ("tool", s(t)),
                                    ("servers", Value::Arr(srvs.iter().map(|x| s(x)).collect())),
                                ])
                            })
                            .collect(),
                    ),
                ),
            ]),
        ));
    }
    obj(pairs)
}

fn print_mcp_human(a: &Args, r: &McpReport) {
    let est = estimate_mcp_bill(&r.servers, a.assume_tools, a.assume_tokens);
    println!(
        "MCP: {} {}, {} {}",
        est.servers,
        a.lang.t("个已配置 server", "configured server(s)"),
        est.enabled,
        a.lang.t("个启用", "enabled")
    );
    for sv in &r.servers {
        println!(
            "  {:<24} [{:<18}] {}{}",
            truncate_label(&sv.name, 24),
            truncate_label(&sv.dialect, 18),
            server_human_desc(a, sv),
            if sv.enabled {
                ""
            } else {
                a.lang.t("（已禁用）", " (disabled)")
            }
        );
    }
    match &r.probes {
        None => println!(
            "  {}: ~{} {} × ~{} tok ≈ {} {} ({} {}–{}; {})",
            a.lang.t("工具定义账单", "tool-definition bill"),
            est.est_tools,
            a.lang.t("个工具", "tools"),
            est.assumed_tokens_per_tool,
            est.est_tokens_per_turn,
            a.lang.t("估算 token/轮", "est. tokens/turn"),
            a.lang.t("区间", "range"),
            est.low_tokens,
            est.high_tokens,
            a.lang.t(
                "仅按配置估算 ESTIMATE——加 --probe 实测 tools/list",
                "ESTIMATE from config only — run with --probe to measure tools/list"
            )
        ),
        Some(probes) => {
            for p in probes {
                if p.ok {
                    println!(
                        "  probe {:<22} {} {}, {} {} ≈ {} {}",
                        truncate_label(&p.server, 22),
                        p.tools.len(),
                        a.lang.t("个工具", "tools"),
                        p.definition_chars,
                        a.lang.t("定义字符", "def chars"),
                        p.est_tokens,
                        a.lang.t("估算 token/轮", "est. tokens/turn")
                    );
                } else {
                    println!(
                        "  probe {:<22} {}: {}",
                        truncate_label(&p.server, 22),
                        a.lang.t("失败", "FAILED"),
                        p.error.as_deref().unwrap_or("?")
                    );
                }
            }
            println!(
                "  {}: ~{} {}",
                a.lang.t("实测合计", "measured total"),
                probes.iter().map(|p| p.est_tokens).sum::<u64>(),
                a.lang.t(
                    "估算 token/轮（工具定义）",
                    "est. tokens/turn in tool definitions"
                )
            );
            for (t, srvs) in duplicate_tools(probes) {
                println!(
                    "  {} '{t}': {}",
                    a.lang.t("重复工具", "duplicate tool"),
                    srvs.join(", ")
                );
            }
        }
    }
    for (name, c) in duplicate_names(r.servers.iter().map(|x| x.name.as_str())) {
        println!(
            "  {} '{name}' x{c}{}",
            a.lang.t("MCP server 重名", "duplicate MCP server name"),
            a.lang.t(
                "（后配置可能遮蔽先配置）",
                " (later config may shadow earlier)"
            )
        );
    }
    print_warnings(a, &r.warnings);
}

fn findings_exit(a: &Args, problems: usize) -> ExitCode {
    if problems > 0 && !a.no_fail {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

fn run(a: &Args) -> Result<ExitCode, String> {
    match a.cmd.as_str() {
        "mcp-serve" => Ok(ExitCode::from(
            crate::mcp::serve(crate::i18n::Lang::Zh) as u8
        )),
        "scan" => {
            let (skills, mut warnings) = discover_skills_with_warnings(&scan_opts(a));
            let (servers, mcp_warnings) =
                discover_mcp_servers_with_warnings(&scan_opts(a), &a.mcp_configs);
            warnings.extend(mcp_warnings);
            let dup_skills = duplicate_names(skills.iter().map(|x| x.name.as_str()));
            let dup_servers = duplicate_names(servers.iter().map(|x| x.name.as_str()));
            let missing = skills.iter().filter(|x| x.missing_description).count();
            if a.json {
                println!(
                    "{}",
                    obj(vec![
                        ("rules", s(RULES_VERSION)),
                        ("lang", s(a.lang.code())),
                        ("assumptions", assumptions_json()),
                        ("warnings", warnings_json(&warnings)),
                        (
                            "skills",
                            Value::Arr(
                                skills
                                    .iter()
                                    .map(|sk| {
                                        obj(vec![
                                            ("name", s(&sk.name)),
                                            (
                                                "listing_chars",
                                                n(sk.listing_text().chars().count() as u64),
                                            ),
                                            (
                                                "missing_description",
                                                Value::Bool(sk.missing_description),
                                            ),
                                            ("path", s(&sk.path.display().to_string())),
                                            ("source_root", s(&sk.source_root)),
                                        ])
                                    })
                                    .collect(),
                            ),
                        ),
                        ("mcp_servers", servers_json(&servers)),
                    ])
                    .to_string_compact()
                );
            } else {
                println!("{} {}:", skills.len(), a.lang.t("个技能", "skill(s)"));
                for sk in &skills {
                    println!(
                        "  {:<28} {:>5} {}  {}{}",
                        truncate_label(&sk.name, 28),
                        sk.listing_text().chars().count(),
                        a.lang.t("字符", "chars"),
                        sk.path.display(),
                        if sk.missing_description {
                            a.lang.t("  （无描述！）", "  (no description!)")
                        } else {
                            ""
                        }
                    );
                }
                println!(
                    "{} {}:",
                    servers.len(),
                    a.lang.t("个已配置 MCP server", "MCP server(s) configured")
                );
                for sv in &servers {
                    println!(
                        "  {:<24} [{}] {} — {}",
                        truncate_label(&sv.name, 24),
                        sv.dialect,
                        sv.config_path.display(),
                        server_human_desc(a, sv)
                    );
                }
                print_warnings(a, &warnings);
            }
            let nothing = usize::from(skills.is_empty() && servers.is_empty());
            Ok(findings_exit(
                a,
                dup_skills.len() + dup_servers.len() + missing + warnings.len() + nothing,
            ))
        }
        "simulate" => {
            let (skills, warnings) = discover_skills_with_warnings(&scan_opts(a));
            let sims: Vec<Simulation> = agents_for(a, false)?
                .iter()
                .map(|ag| simulate(&skills, *ag, a.context))
                .collect();
            if a.json {
                println!(
                    "{}",
                    obj(vec![
                        ("rules", s(RULES_VERSION)),
                        ("lang", s(a.lang.code())),
                        ("assumptions", assumptions_json()),
                        ("warnings", warnings_json(&warnings)),
                        (
                            "simulations",
                            Value::Arr(sims.iter().map(sim_json).collect())
                        ),
                    ])
                    .to_string_compact()
                );
            } else {
                for sim in &sims {
                    print_sim_human(a, sim, true);
                }
                print_warnings(a, &warnings);
                print_assumptions_footer(a);
            }
            let nothing = usize::from(skills.is_empty());
            Ok(findings_exit(
                a,
                sims.iter().map(|x| x.problems()).sum::<usize>() + warnings.len() + nothing,
            ))
        }
        "mcp" => {
            let r = mcp_report(a);
            if a.json {
                println!(
                    "{}",
                    obj(vec![
                        ("rules", s(RULES_VERSION)),
                        ("lang", s(a.lang.code())),
                        ("assumptions", assumptions_json()),
                        ("mcp", mcp_json(a, &r)),
                    ])
                    .to_string_compact()
                );
            } else {
                print_mcp_human(a, &r);
                print_assumptions_footer(a);
            }
            let dup = duplicate_names(r.servers.iter().map(|x| x.name.as_str())).len();
            let probe_fail = r
                .probes
                .as_ref()
                .map(|ps| ps.iter().filter(|p| !p.ok).count() + duplicate_tools(ps).len())
                .unwrap_or(0);
            let nothing = usize::from(r.servers.is_empty());
            Ok(findings_exit(
                a,
                dup + probe_fail + r.warnings.len() + nothing,
            ))
        }
        "stress" => {
            let target_arg = &a.positional[0];
            let target = load_target_skill(a, target_arg)?;
            let agent = agents_for(a, false)?[0];
            let (rows, ceiling) = stress(&target, &a.installed, a.filler_chars, agent, a.context);
            if a.json {
                println!(
                    "{}",
                    obj(vec![
                        ("rules", s(RULES_VERSION)),
                        ("lang", s(a.lang.code())),
                        ("assumptions", assumptions_json()),
                        ("skill", s(&target.name)),
                        ("agent", s(agent.label())),
                        ("filler_chars", n(a.filler_chars as u64)),
                        (
                            "assumption",
                            s("target placed last (worst case); fillers are synthetic")
                        ),
                        (
                            "rows",
                            Value::Arr(
                                rows.iter()
                                    .map(|r| {
                                        obj(vec![
                                            ("installed_fillers", n(r.installed as u64)),
                                            ("status", s(r.status.label())),
                                            ("visible_chars", n(r.visible_chars as u64)),
                                            ("full_chars", n(r.full_chars as u64)),
                                            (
                                                "lost_triggers",
                                                Value::Arr(
                                                    r.lost_triggers.iter().map(|t| s(t)).collect(),
                                                ),
                                            ),
                                        ])
                                    })
                                    .collect(),
                            ),
                        ),
                        (
                            "survival_ceiling_fillers",
                            ceiling.map(|c| n(c as u64)).unwrap_or(Value::Null)
                        ),
                    ])
                    .to_string_compact()
                );
            } else {
                println!(
                    "stress '{}' ({} {}) {} {}, {} {} {}:",
                    target.name,
                    target.listing_text().chars().count(),
                    a.lang.t("字符", "chars"),
                    a.lang.t("在", "on"),
                    agent.label(),
                    a.lang.t("填充技能各", "fillers"),
                    a.filler_chars,
                    a.lang.t(
                        "字符，目标放最后（最坏情况）",
                        "chars each, target last (worst case)"
                    )
                );
                for r in &rows {
                    println!(
                        "  {:>4} {} -> {:<9} {}/{} {}{}",
                        r.installed,
                        a.lang.t("个其他技能已装", "other skills installed"),
                        r.status.label(),
                        r.visible_chars,
                        r.full_chars,
                        a.lang.t("字符可见", "chars visible"),
                        if r.lost_triggers.is_empty() {
                            String::new()
                        } else {
                            format!(
                                "  {}: {}",
                                a.lang.t("丢失触发词", "lost"),
                                r.lost_triggers.join(", ")
                            )
                        }
                    );
                }
                match ceiling {
                    Some(c) => println!(
                        "  {}: {} ~{c} {}",
                        a.lang.t("存活上限", "survival ceiling"),
                        a.lang.t("最多容忍", "stays more than name-only up to"),
                        a.lang.t("个此类填充技能", "such fillers")
                    ),
                    None => println!(
                        "  {}: {}",
                        a.lang.t("存活上限", "survival ceiling"),
                        a.lang.t(
                            "零填充时已只剩名字/被省略（描述本身超上限/预算）",
                            "already name-only/omitted with zero fillers (description over cap/budget alone)"
                        )
                    ),
                }
                print_assumptions_footer(a);
            }
            Ok(findings_exit(
                a,
                rows.iter().filter(|r| r.status.is_problem()).count(),
            ))
        }
        _ => {
            // check: one-screen bill
            let (skills, mut warnings) = discover_skills_with_warnings(&scan_opts(a));
            let sims: Vec<Simulation> = agents_for(a, true)?
                .iter()
                .map(|ag| simulate(&skills, *ag, a.context))
                .collect();
            let r = mcp_report(a);
            warnings.extend(r.warnings.iter().cloned());
            let dup_skills = duplicate_names(skills.iter().map(|x| x.name.as_str()));
            let dup_servers = duplicate_names(r.servers.iter().map(|x| x.name.as_str()));
            let problems: usize = sims.iter().map(|x| x.problems()).sum();
            let degraded: usize = sims
                .iter()
                .map(|x| x.count(Status::Truncated) + x.count(Status::Shortened))
                .sum();
            let missing = skills.iter().filter(|x| x.missing_description).count();
            let probe_fail = r
                .probes
                .as_ref()
                .map(|ps| ps.iter().filter(|p| !p.ok).count())
                .unwrap_or(0);
            let findings =
                problems + dup_skills.len() + dup_servers.len() + warnings.len() + probe_fail;
            // Honest verdict: "clean" only when literally everything is
            // fully visible; truncation/missing descriptions are degraded,
            // an empty scan is never a pass.
            let verdict = if skills.is_empty() && r.servers.is_empty() {
                "nothing-found"
            } else if findings > 0 {
                "findings"
            } else if skills.is_empty() {
                "no-skills-found"
            } else if degraded > 0 || missing > 0 {
                "degraded"
            } else {
                "clean"
            };
            if a.json {
                println!(
                    "{}",
                    obj(vec![
                        ("rules", s(RULES_VERSION)),
                        ("lang", s(a.lang.code())),
                        ("assumptions", assumptions_json()),
                        ("warnings", warnings_json(&warnings)),
                        ("verdict", s(verdict)),
                        ("findings", n(findings as u64)),
                        ("degraded", n(degraded as u64)),
                        ("skills_found", n(skills.len() as u64)),
                        (
                            "duplicate_skills",
                            Value::Arr(
                                dup_skills
                                    .iter()
                                    .map(|(name, c)| obj(vec![
                                        ("name", s(name)),
                                        ("count", n(*c as u64))
                                    ]))
                                    .collect(),
                            ),
                        ),
                        (
                            "simulations",
                            Value::Arr(sims.iter().map(sim_json).collect())
                        ),
                        ("mcp", mcp_json(a, &r)),
                    ])
                    .to_string_compact()
                );
            } else {
                println!(
                    "pipefit describe {} — {} {} ({} {RULES_VERSION}, {})",
                    a.lang.t("账单", "bill"),
                    skills.len(),
                    a.lang.t("个技能", "skill(s) found"),
                    a.lang.t("规则", "rules"),
                    a.lang.t("可见性模拟", "visibility simulation")
                );
                for sim in &sims {
                    print_sim_human(a, sim, false);
                }
                for (name, c) in &dup_skills {
                    println!(
                        "{} '{name}' x{c}",
                        a.lang.t("技能重名", "duplicate skill name")
                    );
                }
                if missing > 0 {
                    println!(
                        "{} {}",
                        missing,
                        a.lang.t(
                            "个技能无描述（frontmatter 缺 description）",
                            "skill(s) missing a description"
                        )
                    );
                }
                print_mcp_human(a, &r);
                match verdict {
                    "nothing-found" => println!(
                        "{}: {}",
                        a.lang.t("结论", "verdict"),
                        a.lang.t(
                            "什么都没发现——检查 --path 或加 --include-defaults（这不是通过）",
                            "nothing found — try --path <dir> or --include-defaults (this is not a pass)"
                        )
                    ),
                    "no-skills-found" => println!(
                        "{}: {}",
                        a.lang.t("结论", "verdict"),
                        a.lang.t(
                            "没发现技能，只报了 MCP 账单；技能清单无从判断",
                            "no skills found; MCP bill only — nothing to judge about the skill listing"
                        )
                    ),
                    "clean" => println!(
                        "{}: {}",
                        a.lang.t("结论", "verdict"),
                        a.lang.t(
                            "在此上下文大小下，每条描述都完整存活于清单（仍不保证触发）",
                            "every description fully survives the listing at this context size (triggering still not guaranteed)"
                        )
                    ),
                    "degraded" => println!(
                        "{}: {} {}——{}",
                        a.lang.t("结论", "verdict"),
                        degraded + missing,
                        a.lang.t(
                            "处降级（描述被截断/缩短或缺失），触发词可能已掉到截断点后",
                            "degradation(s): descriptions truncated/shortened or missing, trigger words may be past the cut"
                        ),
                        a.lang.t(
                            "把触发词前置、缩短描述",
                            "front-load trigger words, shorten descriptions"
                        )
                    ),
                    _ => println!(
                        "{}: {} {}——{}",
                        a.lang.t("结论", "verdict"),
                        findings,
                        a.lang.t(
                            "项发现：技能在清单里丢了描述/重名/配置有问题",
                            "finding(s): skills lose their description in the listing, duplicates, or config problems"
                        ),
                        a.lang.t(
                            "把触发词前置、缩短描述，或卸载不用的（仅可见性；触发还取决于模型）",
                            "front-load trigger words, shorten descriptions, or uninstall what you don't use. (Visibility only; triggering also depends on the model.)"
                        )
                    ),
                }
                print_assumptions_footer(a);
            }
            let exit_findings = findings + usize::from(verdict == "nothing-found");
            Ok(findings_exit(a, exit_findings))
        }
    }
}

fn load_target_skill(a: &Args, target: &str) -> Result<Skill, String> {
    let p = PathBuf::from(target);
    let file = if p.is_dir() {
        p.join("SKILL.md")
    } else {
        p.clone()
    };
    if file.is_file() {
        let content = std::fs::read_to_string(&file)
            .map_err(|_| format!("cannot read skill file: {}", file.display()))?;
        let fallback = file
            .parent()
            .and_then(|x| x.file_name())
            .map(|x| x.to_string_lossy().to_string())
            .unwrap_or_else(|| "skill".into());
        return Ok(parse_skill_md(&content, &fallback, &file, "stress"));
    }
    // treat as a skill name among discovered skills
    let (skills, _) = discover_skills_with_warnings(&scan_opts(a));
    skills
        .into_iter()
        .find(|sk| sk.name.eq_ignore_ascii_case(target))
        .ok_or_else(|| format!("skill '{target}' not found as path or discovered name"))
}

pub fn run_cli(argv: &[String]) -> ExitCode {
    let argv: Vec<String> = argv.to_vec();
    match parse_args(&argv).and_then(|a| run(&a)) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("pipefit describe: {e}");
            ExitCode::from(2)
        }
    }
}
