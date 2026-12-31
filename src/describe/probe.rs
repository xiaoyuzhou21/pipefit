//! Optional MCP probe: spawn a configured stdio server, ask `tools/list`,
//! measure the real tool-definition bill. Only ever called behind an
//! explicit `--probe` flag — pipefit describe never executes configured commands
//! by default.

use super::json::{self, Value};
use super::{est_tokens, McpServer};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct ProbeResult {
    pub server: String,
    pub ok: bool,
    pub error: Option<String>,
    pub tools: Vec<String>,
    pub definition_chars: usize,
    pub est_tokens: u64,
}

pub fn probe_server(server: &McpServer, timeout: Duration) -> ProbeResult {
    let fail = |e: String| ProbeResult {
        server: server.name.clone(),
        ok: false,
        error: Some(e),
        tools: vec![],
        definition_chars: 0,
        est_tokens: 0,
    };
    let Some(cmd) = &server.command else {
        return fail("no stdio command (remote/url servers are not probed)".into());
    };
    // Windows: MCP servers are usually `npx`, i.e. `npx.cmd` on
    // PATH, which std cannot find by bare name (issue #14).
    let mut child: Child = match Command::new(crate::probe::resolve_program(cmd))
        .args(&server.args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(c) => c,
        // Never echo the command/args (may embed secrets); kind only.
        Err(e) => return fail(format!("spawn failed ({:?})", e.kind())),
    };
    // Piped above, so these are present; still fail gracefully
    // instead of panicking if the platform ever says otherwise.
    let (Some(mut stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
        let _ = child.kill();
        let _ = child.wait();
        return fail("spawned server has no piped stdio".into());
    };
    let (tx, rx) = mpsc::channel::<String>();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            match line {
                Ok(l) => {
                    if tx.send(l).is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    });
    let send = |stdin: &mut std::process::ChildStdin, msg: &str| -> Result<(), String> {
        writeln!(stdin, "{msg}")
            .and_then(|_| stdin.flush())
            .map_err(|e| format!("write to server stdin failed ({:?})", e.kind()))
    };
    let result = (|| -> Result<ProbeResult, String> {
        send(
            &mut stdin,
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"pipefit-describe","version":"0.1.0"}}}"#,
        )?;
        wait_for_id(&rx, 1, timeout)?;
        send(
            &mut stdin,
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        )?;
        send(
            &mut stdin,
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}"#,
        )?;
        let resp = wait_for_id(&rx, 2, timeout)?;
        let tools = resp
            .get("result")
            .and_then(|r| r.get("tools"))
            .and_then(|t| t.as_arr())
            .cloned()
            .unwrap_or_default();
        let names: Vec<String> = tools
            .iter()
            .filter_map(|t| {
                t.get("name")
                    .and_then(|n| n.as_str())
                    .map(|s| s.to_string())
            })
            .collect();
        let defs = Value::Arr(tools).to_string_compact();
        Ok(ProbeResult {
            server: server.name.clone(),
            ok: true,
            error: None,
            tools: names,
            definition_chars: defs.chars().count(),
            est_tokens: est_tokens(&defs),
        })
    })();
    let _ = child.kill();
    let _ = child.wait();
    result.unwrap_or_else(fail)
}

fn wait_for_id(rx: &mpsc::Receiver<String>, id: i64, timeout: Duration) -> Result<Value, String> {
    let deadline = std::time::Instant::now() + timeout;
    loop {
        let remain = deadline
            .checked_duration_since(std::time::Instant::now())
            .ok_or_else(|| format!("timeout waiting for response id={id}"))?;
        let line = rx
            .recv_timeout(remain)
            .map_err(|_| format!("timeout/closed waiting for response id={id}"))?;
        if let Ok(v) = json::parse(line.trim()) {
            if matches!(v.get("id"), Some(Value::Num(n)) if *n as i64 == id) {
                if let Some(err) = v.get("error") {
                    // Error payloads can echo config/secrets: code only.
                    let code = err
                        .get("code")
                        .and_then(|c| match c {
                            Value::Num(n) => Some(*n as i64),
                            _ => None,
                        })
                        .map(|c| c.to_string())
                        .unwrap_or_else(|| "unknown".into());
                    return Err(format!("server returned JSON-RPC error (code {code})"));
                }
                return Ok(v);
            }
        }
        // notifications / log lines: keep waiting
    }
}

/// Duplicate tool names across probed servers (name → servers exposing it).
pub fn duplicate_tools(results: &[ProbeResult]) -> Vec<(String, Vec<String>)> {
    let mut map: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for r in results {
        for t in &r.tools {
            map.entry(t.clone()).or_default().push(r.server.clone());
        }
    }
    map.into_iter().filter(|(_, s)| s.len() > 1).collect()
}
