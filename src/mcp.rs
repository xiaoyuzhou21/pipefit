//! Minimal MCP (Model Context Protocol) server over stdio.
//!
//! Transport: newline-delimited JSON-RPC 2.0, one message per line,
//! exactly as MCP's stdio transport specifies. Zero dependencies:
//! JSON parsing/serialization lives in `crate::json`.
//!
//! Tools exposed:
//! - `probe_cli`      {command} -> score report JSON (as text content)
//! - `skill_validate` {dir}     -> validation summary JSON
//! - `describe_check/simulate/scan` {path?,agent?,context?} -> skill/MCP
//!   listing visibility bill (merged from descfit; read-only, secrets
//!   redacted, probe never exposed via MCP)
//!
//! Safety: probing executes the target binary with safe probes only
//! (see probe.rs). The MCP client is responsible for only asking
//! about tools the user trusts, same as the CLI.

use crate::i18n::Lang;
use crate::json::{parse, Json};
use crate::probe::{probe_cli, sanitize, RULESET};
use crate::skill::validate_skill;
use std::io::{BufRead, Write};
use std::path::Path;

const LEGACY_VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const MODERN_VERSION: &str = "2026-07-28";
const INSTRUCTIONS: &str = "Lint Claude Code / Codex skills, audit skill/MCP listing visibility (describe_*), and probe CLIs for agent-friendliness. probe_cli executes the target binary with safe probes only (--help/--version/one invalid flag).";
const INSTRUCTIONS_ZH: &str = "体检 Claude Code / Codex 技能包、审计技能/MCP 清单可见性（describe_*），并给 CLI 做 agent 友好度体检。probe_cli 只用安全探测运行目标二进制（--help/--version/一个无效参数）。";

fn result(id: Json, value: Json) -> Json {
    Json::obj(vec![
        ("jsonrpc", Json::Str("2.0".into())),
        ("id", id),
        ("result", value),
    ])
}

fn error(id: Json, code: i64, message: &str) -> Json {
    Json::obj(vec![
        ("jsonrpc", Json::Str("2.0".into())),
        ("id", id),
        (
            "error",
            Json::obj(vec![
                ("code", Json::Num(code as f64)),
                ("message", Json::Str(message.into())),
            ]),
        ),
    ])
}

fn error_data(id: Json, code: i64, message: &str, data: Json) -> Json {
    Json::obj(vec![
        ("jsonrpc", Json::Str("2.0".into())),
        ("id", id),
        (
            "error",
            Json::obj(vec![
                ("code", Json::Num(code as f64)),
                ("message", Json::Str(message.into())),
                ("data", data),
            ]),
        ),
    ])
}

fn structured_content(payload: Json, is_error: bool) -> Json {
    let text = payload.to_string_compact();
    Json::obj(vec![
        (
            "content",
            Json::Arr(vec![Json::obj(vec![
                ("type", Json::Str("text".into())),
                ("text", Json::Str(text)),
            ])]),
        ),
        ("structuredContent", payload),
        ("isError", Json::Bool(is_error)),
    ])
}

fn text_content(text: String, is_error: bool) -> Json {
    Json::obj(vec![
        (
            "content",
            Json::Arr(vec![Json::obj(vec![
                ("type", Json::Str("text".into())),
                ("text", Json::Str(text)),
            ])]),
        ),
        ("isError", Json::Bool(is_error)),
    ])
}

fn tools_list(lang: Lang) -> Json {
    let tool = |name: &str, description: &str, props: Vec<(&str, Json)>, required: &str| {
        Json::obj(vec![
            ("name", Json::Str(name.into())),
            ("description", Json::Str(description.into())),
            (
                "inputSchema",
                Json::obj(vec![
                    ("type", Json::Str("object".into())),
                    (
                        "properties",
                        Json::Obj(props.into_iter().map(|(k, v)| (k.to_string(), v)).collect()),
                    ),
                    (
                        "required",
                        if required.is_empty() {
                            Json::Arr(vec![])
                        } else {
                            Json::Arr(vec![Json::Str(required.into())])
                        },
                    ),
                    ("additionalProperties", Json::Bool(false)),
                ]),
            ),
            (
                "annotations",
                Json::obj(vec![
                    ("readOnlyHint", Json::Bool(name != "probe_cli")),
                    ("destructiveHint", Json::Bool(name == "probe_cli")),
                    ("openWorldHint", Json::Bool(name == "probe_cli")),
                ]),
            ),
        ])
    };
    let string_prop = |desc: &str| {
        Json::obj(vec![
            ("type", Json::Str("string".into())),
            ("description", Json::Str(desc.into())),
        ])
    };
    Json::obj(vec![(
        "tools",
        Json::Arr(vec![
            tool(
                "probe_cli",
                lang.pick(
                    "Probe a CLI for agent-friendliness (safe probes only: --help/--version/one invalid flag) and return a 0-100 score with per-check fixes.",
                    "给 CLI 做 agent 友好度体检（只用安全探测：--help/--version/一个无效参数），返回 0-100 分与逐项修复建议。",
                ),
                vec![
                    (
                        "command",
                        string_prop(lang.pick(
                            "Command name on PATH or path to a binary",
                            "PATH 上的命令名或二进制路径",
                        )),
                    ),
                    (
                        "lang",
                        string_prop(lang.pick(
                            "Report language: zh or en (default: server language)",
                            "报告语言：zh 或 en（默认跟随服务器语言）",
                        )),
                    ),
                ],
                "command",
            ),
            tool(
                "skill_validate",
                lang.pick(
                    "Validate an agent skill folder (SKILL.md frontmatter, referenced files, dangerous-instruction scan). Read-only.",
                    "校验 agent skill 文件夹（SKILL.md frontmatter、引用文件、危险指令扫描）。只读。",
                ),
                vec![
                    (
                        "dir",
                        string_prop(lang.pick("Path to the skill folder", "skill 文件夹路径")),
                    ),
                    (
                        "lang",
                        string_prop(lang.pick(
                            "Report language: zh or en (default: server language)",
                            "报告语言：zh 或 en（默认跟随服务器语言）",
                        )),
                    ),
                ],
                "dir",
            ),
            tool(
                "describe_check",
                lang.pick(
                    "Audit installed skills+MCP: simulate the listing Claude Code/Codex actually see, report truncated/name-only/omitted skills, lost trigger words, duplicates and the estimated MCP token bill. Read-only, offline, config secrets redacted.",
                    "审计已装技能+MCP：模拟 Claude Code/Codex 实际看到的清单，报告被截断/只剩名字/被省略的技能、丢失触发词、重名与 MCP token 账单估算。只读、离线、配置密钥脱敏。",
                ),
                vec![
                    ("path", string_prop(lang.pick("Directory to scan instead of default skill/MCP locations", "扫描目录（替代默认技能/MCP 位置）"))),
                    ("agent", string_prop(lang.pick("claude-code or codex (default claude-code)", "claude-code 或 codex（默认 claude-code）"))),
                    ("context", string_prop(lang.pick("Context window, e.g. 200k (default), 1m, unknown", "上下文窗口，如 200k（默认）、1m、unknown"))),
                ],
                "",
            ),
            tool(
                "describe_simulate",
                lang.pick(
                    "Simulate one agent's skill listing in detail: per-skill visible/truncated/shortened/name-only/omitted status and lost trigger words.",
                    "逐技能模拟某 agent 的清单：可见/截断/缩短/只剩名字/省略状态与丢失触发词。",
                ),
                vec![
                    ("path", string_prop(lang.pick("Directory to scan instead of defaults", "扫描目录（替代默认位置）"))),
                    ("agent", string_prop(lang.pick("claude-code or codex", "claude-code 或 codex"))),
                    ("context", string_prop(lang.pick("Context window, e.g. 200k, 1m, unknown", "上下文窗口，如 200k、1m、unknown"))),
                ],
                "",
            ),
            tool(
                "describe_scan",
                lang.pick(
                    "List discovered skills and configured MCP servers (names, paths, dialects) without simulating. Secrets redacted.",
                    "列出发现的技能与已配置 MCP server（名字、路径、方言），不做模拟。密钥脱敏。",
                ),
                vec![("path", string_prop(lang.pick("Directory to scan instead of defaults", "扫描目录（替代默认位置）")))],
                "",
            ),
        ]),
    )])
}

fn call_tool(params: &Json, default_lang: Lang) -> Result<Json, String> {
    let lang = params
        .get("arguments")
        .and_then(|a| a.get("lang"))
        .and_then(Json::as_str)
        .and_then(Lang::parse)
        .unwrap_or(default_lang);
    let name = params.get("name").and_then(Json::as_str).unwrap_or("");
    let args = params.get("arguments").cloned().unwrap_or(Json::Null);
    match name {
        "probe_cli" => {
            let Some(command) = args.get("command").and_then(Json::as_str) else {
                return Err(lang
                    .pick(
                        "missing required argument: command",
                        "缺少必填参数：command",
                    )
                    .into());
            };
            let report = probe_cli(command);
            if let Some(err) = &report.spawn_error {
                return Ok(text_content(
                    match lang {
                        Lang::Zh => format!("无法运行 `{}`：{}", command, err),
                        Lang::En => format!("cannot run `{}`: {}", command, err),
                    },
                    true,
                ));
            }
            let checks: Vec<Json> = report
                .checks
                .iter()
                .map(|c| {
                    Json::obj(vec![
                        ("id", Json::Str(c.id.into())),
                        ("score", Json::Num(c.score as f64)),
                        ("max", Json::Num(c.max as f64)),
                        ("status", Json::Str(c.status.as_str().into())),
                        ("severity", Json::Str(c.status.severity().into())),
                        ("docs", Json::Str(crate::probe::check_docs(c.id).into())),
                        ("name", Json::Str(c.name.into())),
                        ("name_zh", Json::Str(c.name_zh.into())),
                        ("detail", Json::Str(sanitize(&c.detail))),
                        ("detail_zh", Json::Str(sanitize(&c.detail_zh))),
                        ("fix", Json::Str(c.fix.into())),
                        ("fix_zh", Json::Str(c.fix_zh.into())),
                    ])
                })
                .collect();
            let payload = Json::obj(vec![
                ("target", Json::Str(report.target.clone())),
                ("score", Json::Num(report.score as f64)),
                ("score_v1", Json::Num(report.score_v1 as f64)),
                ("grade", Json::Str(report.grade.into())),
                ("ruleset", Json::Num(RULESET as f64)),
                ("checks", Json::Arr(checks)),
            ]);
            Ok(structured_content(payload, false))
        }
        "skill_validate" => {
            let Some(dir) = args.get("dir").and_then(Json::as_str) else {
                return Err(lang
                    .pick("missing required argument: dir", "缺少必填参数：dir")
                    .into());
            };
            let v = validate_skill(Path::new(dir));
            let findings: Vec<Json> = v
                .findings
                .iter()
                .map(|f| {
                    Json::obj(vec![
                        ("severity", Json::Str(f.severity.as_str().into())),
                        ("code", Json::Str(f.code.into())),
                        ("file", Json::Str(f.file.clone())),
                        ("message", Json::Str(f.message.clone())),
                        ("message_zh", Json::Str(f.message_zh.clone())),
                        ("fix", Json::Str(f.fix.into())),
                        ("fix_zh", Json::Str(f.fix_zh.into())),
                        ("docs", Json::Str(f.docs.into())),
                        (
                            "source",
                            Json::obj(vec![
                                ("kind", Json::Str(f.source.kind.into())),
                                (
                                    "url",
                                    f.source
                                        .url
                                        .map(|u| Json::Str(u.into()))
                                        .unwrap_or(Json::Null),
                                ),
                                (
                                    "host",
                                    f.source
                                        .host
                                        .map(|h| Json::Str(h.into()))
                                        .unwrap_or(Json::Null),
                                ),
                                ("checked", Json::Str(f.source.checked.into())),
                                ("affects_loading", Json::Bool(f.source.affects_loading)),
                            ]),
                        ),
                    ])
                })
                .collect();
            let payload = Json::obj(vec![
                ("dir", Json::Str(dir.into())),
                ("ok", Json::Bool(v.ok())),
                ("errors", Json::Num(v.errors() as f64)),
                ("warnings", Json::Num(v.warnings() as f64)),
                ("infos", Json::Num(v.infos() as f64)),
                ("files", Json::Num(v.files.len() as f64)),
                ("findings", Json::Arr(findings)),
            ]);
            // Validation findings are the product, not a tool failure.
            Ok(structured_content(payload, false))
        }
        "describe_check" | "describe_simulate" | "describe_scan" | "descfit_check"
        | "descfit_simulate" | "descfit_scan" => {
            // Convert pipefit Json args to describe's Value via text.
            let dargs = crate::describe::json::parse(&args.to_string_compact())
                .unwrap_or(crate::describe::json::Value::Null);
            match crate::describe::tools::run_tool(name, &dargs) {
                Ok(text) => Ok(text_content(text, false)),
                Err(e) => Ok(text_content(e, true)),
            }
        }
        other => Err(match lang {
            Lang::Zh => format!("未知工具：{}", other),
            Lang::En => format!("unknown tool: {}", other),
        }),
    }
}

/// Handle one JSON-RPC message; returns the response to write, or
/// None for notifications (no id / notifications/* methods).
#[cfg(test)]
pub fn handle_message(msg: &Json) -> Option<Json> {
    handle_message_lang(msg, Lang::detect())
}

pub fn handle_message_lang(msg: &Json, lang: Lang) -> Option<Json> {
    let method = msg.get("method").and_then(Json::as_str).unwrap_or("");
    let id = msg.get("id").cloned();
    if method.starts_with("notifications/") {
        return None;
    }
    // No id = notification: nothing to answer.
    let id = id?;
    let params = msg.get("params").cloned().unwrap_or(Json::Null);
    // Modern-era requests carry protocol version in params._meta.
    let modern_version = params
        .get("_meta")
        .and_then(|m| m.get("io.modelcontextprotocol/protocolVersion"))
        .and_then(Json::as_str)
        .map(str::to_string);
    if let Some(v) = &modern_version {
        if v != MODERN_VERSION {
            return Some(error_data(
                id,
                -32022,
                lang.pick("unsupported protocol version", "不支持的协议版本"),
                Json::obj(vec![
                    (
                        "supported",
                        Json::Arr(vec![Json::Str(MODERN_VERSION.into())]),
                    ),
                    ("requested", Json::Str(v.clone())),
                ]),
            ));
        }
    }
    let modern = modern_version.is_some() || method == "server/discover";
    Some(match method {
        "initialize" => result(
            id,
            Json::obj(vec![
                (
                    "protocolVersion",
                    Json::Str(match params.get("protocolVersion").and_then(Json::as_str) {
                        Some(v) if LEGACY_VERSIONS.contains(&v) => v.to_string(),
                        _ => LEGACY_VERSIONS[0].to_string(),
                    }),
                ),
                (
                    "instructions",
                    Json::Str(lang.pick(INSTRUCTIONS, INSTRUCTIONS_ZH).into()),
                ),
                (
                    "capabilities",
                    Json::obj(vec![("tools", Json::obj(vec![]))]),
                ),
                (
                    "serverInfo",
                    Json::obj(vec![
                        ("name", Json::Str("pipefit".into())),
                        ("version", Json::Str(env!("CARGO_PKG_VERSION").into())),
                    ]),
                ),
            ]),
        ),
        "ping" => result(id, Json::obj(vec![])),
        "server/discover" => result(
            id,
            Json::obj(vec![
                ("resultType", Json::Str("complete".into())),
                (
                    "supportedVersions",
                    Json::Arr(vec![Json::Str(MODERN_VERSION.into())]),
                ),
                (
                    "instructions",
                    Json::Str(lang.pick(INSTRUCTIONS, INSTRUCTIONS_ZH).into()),
                ),
                ("ttlMs", Json::Num(3_600_000.0)),
                ("cacheScope", Json::Str("public".into())),
                (
                    "capabilities",
                    Json::obj(vec![("tools", Json::obj(vec![]))]),
                ),
                (
                    "serverInfo",
                    Json::obj(vec![
                        ("name", Json::Str("pipefit".into())),
                        ("version", Json::Str(env!("CARGO_PKG_VERSION").into())),
                    ]),
                ),
            ]),
        ),
        "tools/list" => {
            let mut list = tools_list(lang);
            if modern {
                if let Json::Obj(fields) = &mut list {
                    fields.push(("resultType".into(), Json::Str("complete".into())));
                    fields.push(("ttlMs".into(), Json::Num(3_600_000.0)));
                    fields.push(("cacheScope".into(), Json::Str("public".into())));
                }
            }
            result(id, list)
        }
        "tools/call" => match call_tool(&params, lang) {
            Ok(mut value) => {
                if modern {
                    if let Json::Obj(fields) = &mut value {
                        fields.push(("resultType".into(), Json::Str("complete".into())));
                    }
                }
                result(id, value)
            }
            Err(message) => error(id, -32602, &message),
        },
        _ => error(
            id,
            -32601,
            &match lang {
                Lang::Zh => format!("方法不存在：{}", method),
                Lang::En => format!("method not found: {}", method),
            },
        ),
    })
}

/// Serve MCP on stdin/stdout until EOF. Logs go to stderr only;
/// stdout carries protocol messages exclusively.
pub fn serve(lang: Lang) -> i32 {
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let line = line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() {
            continue;
        }
        let response = match parse(line) {
            Ok(msg) => handle_message_lang(&msg, lang),
            Err(e) => Some(error(
                Json::Null,
                -32700,
                &match lang {
                    Lang::Zh => format!("解析错误：{}", crate::json::localize_error(&e)),
                    Lang::En => format!("parse error: {}", e),
                },
            )),
        };
        if let Some(response) = response {
            if writeln!(stdout, "{}", response.to_string_compact()).is_err() {
                // Broken stdout is an internal/IO failure (exit 3),
                // not a verdict on the request.
                return 3;
            }
            let _ = stdout.flush();
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rpc(text: &str) -> Json {
        handle_message(&parse(text).unwrap()).expect("response expected")
    }

    #[test]
    fn initialize_and_list() {
        let r = rpc(
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"t","version":"0"}}}"#,
        );
        assert_eq!(
            r.get("result")
                .and_then(|v| v.get("serverInfo"))
                .and_then(|v| v.get("name"))
                .and_then(Json::as_str),
            Some("pipefit")
        );
        let r = rpc(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#);
        let tools = r
            .get("result")
            .and_then(|v| v.get("tools"))
            .and_then(Json::as_arr)
            .unwrap();
        assert_eq!(tools.len(), 5); // probe_cli, skill_validate, describe_check/simulate/scan
    }

    #[test]
    fn notification_gets_no_response() {
        let msg = parse(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#).unwrap();
        assert!(handle_message(&msg).is_none());
    }

    #[test]
    fn unknown_method_is_error() {
        let r = rpc(r#"{"jsonrpc":"2.0","id":9,"method":"nope/nope"}"#);
        assert_eq!(
            r.get("error")
                .and_then(|e| e.get("code"))
                .and_then(Json::as_f64),
            Some(-32601.0)
        );
    }

    #[test]
    fn probe_tool_runs() {
        let r = rpc(
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"probe_cli","arguments":{"command":"ls"}}}"#,
        );
        let text = r
            .get("result")
            .and_then(|v| v.get("content"))
            .and_then(Json::as_arr)
            .and_then(|a| a.first())
            .and_then(|c| c.get("text"))
            .and_then(Json::as_str)
            .unwrap();
        let payload = parse(text).unwrap();
        assert!(payload.get("score").and_then(Json::as_f64).is_some());
    }
}
