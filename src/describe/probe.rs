//! Optional MCP probe: spawn a configured stdio server, ask `tools/list`,
//! measure the real tool-definition bill. Only ever called behind an
//! explicit `--probe` flag — pipefit describe never executes configured commands
//! by default.

use super::json::{self, Value};
use super::{est_tokens, McpServer};
use std::collections::BTreeMap;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

/// Cap on one JSON-RPC line from a probed server. A `tools/list`
/// reply is legitimately large, but a server streaming an endless
/// line must not grow pipefit's memory without bound; past the
/// cap the probe fails instead of buffering forever.
const MAX_LINE_BYTES: u64 = 8 * 1024 * 1024;

/// Read one `\n`-terminated line, refusing to buffer more than
/// `cap` bytes for it. `Ok(None)` is a clean EOF.
fn read_line_capped<R: BufRead>(reader: &mut R, cap: u64) -> io::Result<Option<String>> {
    let mut buf = Vec::new();
    // `take(cap + 1)`: one byte past the cap proves the line is
    // oversize without reading the rest of it into memory.
    let n = reader.by_ref().take(cap + 1).read_until(b'\n', &mut buf)?;
    if n == 0 {
        return Ok(None);
    }
    if buf.len() as u64 > cap {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "line exceeds cap",
        ));
    }
    Ok(Some(String::from_utf8_lossy(&buf).into_owned()))
}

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
    let mut command = Command::new(crate::probe::resolve_program(cmd));
    command
        .args(&server.args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // Own process group so cleanup can kill the whole tree:
        // `npx` is a launcher, and killing only it leaves the real
        // server running as an orphan after the probe.
        command.process_group(0);
    }
    let mut child: Child = match command.spawn() {
        Ok(c) => c,
        // Never echo the command/args (may embed secrets); kind only.
        Err(e) => return fail(format!("spawn failed ({:?})", e.kind())),
    };
    // Piped above, so these are present; still fail gracefully
    // instead of panicking if the platform ever says otherwise.
    let (Some(mut stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
        crate::probe::kill_tree(&mut child);
        let _ = child.wait();
        return fail("spawned server has no piped stdio".into());
    };
    // Bounded queue: a server flooding notifications must not pile
    // unbounded lines up in memory while we wait for our reply.
    let (tx, rx) = mpsc::sync_channel::<Result<String, String>>(64);
    std::thread::spawn(move || {
        let mut reader = BufReader::new(stdout);
        loop {
            match read_line_capped(&mut reader, MAX_LINE_BYTES) {
                Ok(Some(line)) => {
                    if tx.send(Ok(line)).is_err() {
                        break;
                    }
                }
                Ok(None) => break,
                Err(e) => {
                    let msg = if e.kind() == io::ErrorKind::InvalidData {
                        format!(
                            "server sent a line over the {} MiB cap; probe aborted",
                            MAX_LINE_BYTES / (1024 * 1024)
                        )
                    } else {
                        format!("reading server stdout failed ({:?})", e.kind())
                    };
                    let _ = tx.send(Err(msg));
                    break;
                }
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
    // Whole tree, not just the launcher: an `npx`-spawned server
    // must not outlive the probe as an orphan.
    crate::probe::kill_tree(&mut child);
    let _ = child.wait();
    result.unwrap_or_else(fail)
}

fn wait_for_id(
    rx: &mpsc::Receiver<Result<String, String>>,
    id: i64,
    timeout: Duration,
) -> Result<Value, String> {
    let deadline = std::time::Instant::now() + timeout;
    loop {
        let remain = deadline
            .checked_duration_since(std::time::Instant::now())
            .ok_or_else(|| format!("timeout waiting for response id={id}"))?;
        let line = rx
            .recv_timeout(remain)
            .map_err(|_| format!("timeout/closed waiting for response id={id}"))??;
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn capped_reader_returns_lines_and_eof() {
        let mut r = Cursor::new(b"{\"id\":1}\n{\"id\":2}".to_vec());
        assert_eq!(
            read_line_capped(&mut r, 64).unwrap().as_deref(),
            Some("{\"id\":1}\n")
        );
        // Final line without a newline still counts.
        assert_eq!(
            read_line_capped(&mut r, 64).unwrap().as_deref(),
            Some("{\"id\":2}")
        );
        assert_eq!(read_line_capped(&mut r, 64).unwrap(), None);
    }

    #[test]
    fn capped_reader_refuses_oversize_line_without_buffering_it_all() {
        // 1 MiB of payload, cap 1024: must error, and must not
        // have consumed the whole line to decide that.
        let mut data = vec![b'x'; 1024 * 1024];
        data.push(b'\n');
        let mut r = Cursor::new(data);
        let err = read_line_capped(&mut r, 1024).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
        assert!(
            r.position() <= 1025,
            "reader consumed {} bytes past the cap",
            r.position()
        );
    }

    #[test]
    fn capped_reader_accepts_line_exactly_at_cap() {
        let mut r = Cursor::new(b"abcd\n".to_vec());
        assert_eq!(
            read_line_capped(&mut r, 5).unwrap().as_deref(),
            Some("abcd\n")
        );
    }
}
