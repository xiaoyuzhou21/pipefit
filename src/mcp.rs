//! Minimal MCP (Model Context Protocol) server over stdio.
//!
//! Transport: newline-delimited JSON-RPC 2.0, one message per line,
//! exactly as MCP's stdio transport specifies. Zero dependencies:
//! JSON parsing/serialization lives in `crate::json`.
//!
//! Tools exposed:
//! - `probe_cli`      {command} -> score report JSON (as text content)
//! - `skill_validate` {dir}     -> validation summary JSON
//!
//! Safety: probing executes the target binary with safe probes only
//! (see probe.rs). The MCP client is responsible for only asking
//! about tools the user trusts, same as the CLI.

use crate::json::{parse, Json};
use crate::probe::{probe_cli, sanitize, RULESET};
use crate::skill::validate_skill;
use std::io::{BufRead, Write};
use std::path::Path;

const PROTOCOL_VERSION: &str = "2024-11-05";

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

fn tools_list() -> Json {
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
                    ("required", Json::Arr(vec![Json::Str(required.into())])),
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
                "Probe a CLI for agent-friendliness (safe probes only: --help/--version/one invalid flag) and return a 0-100 score with per-check fixes.",
                vec![("command", string_prop("Command name on PATH or path to a binary"))],
                "command",
            ),
            tool(
                "skill_validate",
                "Validate an agent skill folder (SKILL.md frontmatter, referenced files, dangerous-instruction scan). Read-only.",
                vec![("dir", string_prop("Path to the skill folder"))],
                "dir",
            ),
        ]),
    )])
}

fn call_tool(params: &Json) -> Json {
    let name = params.get("name").and_then(Json::as_str).unwrap_or("");
    let args = params.get("arguments").cloned().unwrap_or(Json::Null);
    match name {
        "probe_cli" => {
            let Some(command) = args.get("command").and_then(Json::as_str) else {
                return text_content("missing required argument: command".into(), true);
            };
            let report = probe_cli(command);
            if let Some(err) = &report.spawn_error {
                return text_content(format!("cannot run `{}`: {}", command, err), true);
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
                        ("detail", Json::Str(sanitize(&c.detail))),
                        ("fix", Json::Str(c.fix.into())),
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
            structured_content(payload, false)
        }
        "skill_validate" => {
            let Some(dir) = args.get("dir").and_then(Json::as_str) else {
                return text_content("missing required argument: dir".into(), true);
            };
            let v = validate_skill(Path::new(dir));
            let findings: Vec<Json> = v
                .findings
                .iter()
                .map(|f| {
                    Json::obj(vec![
                        (
                            "severity",
                            Json::Str(
                                match f.severity {
                                    crate::skill::Severity::Error => "error",
                                    crate::skill::Severity::Warning => "warning",
                                }
                                .into(),
                            ),
                        ),
                        ("file", Json::Str(f.file.clone())),
                        ("message", Json::Str(f.message.clone())),
                    ])
                })
                .collect();
            let payload = Json::obj(vec![
                ("dir", Json::Str(dir.into())),
                ("ok", Json::Bool(v.ok())),
                ("errors", Json::Num(v.errors() as f64)),
                ("warnings", Json::Num(v.warnings() as f64)),
                ("files", Json::Num(v.files.len() as f64)),
                ("findings", Json::Arr(findings)),
            ]);
            let is_error = !v.ok();
            structured_content(payload, is_error)
        }
        other => text_content(format!("unknown tool: {}", other), true),
    }
}

/// Handle one JSON-RPC message; returns the response to write, or
/// None for notifications (no id / notifications/* methods).
pub fn handle_message(msg: &Json) -> Option<Json> {
    let method = msg.get("method").and_then(Json::as_str).unwrap_or("");
    let id = msg.get("id").cloned();
    if method.starts_with("notifications/") || id.is_none() {
        return None;
    }
    let id = id.unwrap();
    let params = msg.get("params").cloned().unwrap_or(Json::Null);
    Some(match method {
        "initialize" => result(
            id,
            Json::obj(vec![
                (
                    "protocolVersion",
                    Json::Str(
                        params
                            .get("protocolVersion")
                            .and_then(Json::as_str)
                            .unwrap_or(PROTOCOL_VERSION)
                            .into(),
                    ),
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
                (
                    "protocolVersions",
                    Json::Arr(vec![Json::Str(PROTOCOL_VERSION.into())]),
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
        "tools/list" => result(id, tools_list()),
        "tools/call" => result(id, call_tool(&params)),
        _ => error(id, -32601, &format!("method not found: {}", method)),
    })
}

/// Serve MCP on stdin/stdout until EOF. Logs go to stderr only;
/// stdout carries protocol messages exclusively.
pub fn serve() -> i32 {
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let response = match parse(line) {
            Ok(msg) => handle_message(&msg),
            Err(e) => Some(error(Json::Null, -32700, &format!("parse error: {}", e))),
        };
        if let Some(response) = response {
            if writeln!(stdout, "{}", response.to_string_compact()).is_err() {
                return 1;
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
        assert_eq!(tools.len(), 2);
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
