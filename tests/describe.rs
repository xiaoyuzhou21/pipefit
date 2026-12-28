use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_pipefit"))
}

fn tmpdir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "pipefit-describe-test-{}-{}",
        std::process::id(),
        tag
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn write_skill(root: &std::path::Path, name: &str, desc: &str) {
    let d = root.join(name);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(
        d.join("SKILL.md"),
        format!("---\nname: {name}\ndescription: {desc}\n---\n# {name}\n"),
    )
    .unwrap();
}

fn run(args: &[&str]) -> (i32, String) {
    // Pin English so assertions are locale-independent (zh is the default).
    let mut full: Vec<&str> = vec!["describe"];
    full.extend(args.iter().copied());
    if !full.iter().any(|a| a.starts_with("--lang")) {
        full.extend(["--lang", "en"]);
    }
    let out = Command::new(bin()).args(&full).output().unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).to_string(),
    )
}

#[test]
fn fixture_160_skills_truncation_direction() {
    // Reproduces the reported failure direction: with ~160 installed skills
    // the Claude Code listing budget (~1% of 200k) cannot hold all
    // descriptions; the tail degrades to name-only.
    let root = tmpdir("160");
    for i in 0..160 {
        write_skill(
            &root,
            &format!("skill-{i:03}"),
            &"useful capability words ".repeat(16),
        );
    }
    let (code, out) = run(&[
        "simulate",
        "--path",
        root.to_str().unwrap(),
        "--agent",
        "claude-code",
        "--context",
        "200k",
        "--json",
    ]);
    assert_eq!(code, 1, "findings should exit 1: {out}");
    assert!(out.contains("\"name_only\""), "{out}");
    assert!(
        !out.contains("\"name_only\":0"),
        "expected name-only > 0: {out}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn check_one_screen_and_json() {
    let root = tmpdir("check");
    write_skill(&root, "alpha", "Do alpha things. Use when user says alpha.");
    write_skill(&root, "alpha-copy", "dup placeholder");
    // force duplicate name
    std::fs::write(
        root.join("alpha-copy/SKILL.md"),
        "---\nname: alpha\ndescription: duplicate name skill\n---\n",
    )
    .unwrap();
    std::fs::write(
        root.join(".mcp.json"),
        r#"{"mcpServers":{"fs":{"command":"npx","args":["-y","srv"]}}}"#,
    )
    .unwrap();
    let (code, out) = run(&["check", "--path", root.to_str().unwrap()]);
    assert_eq!(code, 1);
    assert!(out.contains("duplicate skill name 'alpha'"), "{out}");
    assert!(out.contains("ESTIMATE"), "{out}");
    let (code, out) = run(&[
        "check",
        "--path",
        root.to_str().unwrap(),
        "--json",
        "--no-fail",
    ]);
    assert_eq!(code, 0);
    assert!(out.contains("\"skills_found\":2"), "{out}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn stress_cli() {
    let root = tmpdir("stress");
    write_skill(&root, "mine", &"m".repeat(300));
    let (code, out) = run(&[
        "stress",
        root.join("mine").to_str().unwrap(),
        "--installed",
        "0,60",
    ]);
    assert_eq!(code, 1);
    assert!(out.contains("survival ceiling"), "{out}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn probe_measures_real_tools_list() {
    // A tiny fake MCP server in python3 (skipped if python3 is absent).
    if Command::new("python3").arg("--version").output().is_err() {
        return;
    }
    let root = tmpdir("probe");
    let server = root.join("fake_mcp.py");
    std::fs::write(
        &server,
        r#"
import sys, json
for line in sys.stdin:
    req = json.loads(line)
    if req.get("method") == "initialize":
        print(json.dumps({"jsonrpc":"2.0","id":req["id"],"result":{"protocolVersion":"2024-11-05","capabilities":{},"serverInfo":{"name":"fake","version":"0"}}}), flush=True)
    elif req.get("method") == "tools/list":
        tools = [{"name":"alpha_tool","description":"does alpha","inputSchema":{"type":"object"}},
                 {"name":"beta_tool","description":"does beta","inputSchema":{"type":"object"}}]
        print(json.dumps({"jsonrpc":"2.0","id":req["id"],"result":{"tools":tools}}), flush=True)
"#,
    )
    .unwrap();
    std::fs::write(
        root.join(".mcp.json"),
        format!(
            r#"{{"mcpServers":{{"fake":{{"command":"python3","args":["{}"]}}}}}}"#,
            server.display().to_string().replace('\\', "\\\\")
        ),
    )
    .unwrap();
    // default: no probe, estimate only
    let (_, out) = run(&["mcp", "--path", root.to_str().unwrap()]);
    assert!(out.contains("ESTIMATE"), "{out}");
    // explicit probe
    let (_, out) = run(&["mcp", "--path", root.to_str().unwrap(), "--probe", "--json"]);
    assert!(out.contains("alpha_tool"), "{out}");
    assert!(out.contains("\"total_est_tokens_per_turn\""), "{out}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn mcp_serve_handshake_and_tool_call() {
    let root = tmpdir("serve");
    write_skill(&root, "alpha", "Do alpha. Use when alpha.");
    let mut child = Command::new(bin())
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let stdin = child.stdin.as_mut().unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{}}}}"#
        )
        .unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","method":"notifications/initialized"}}"#
        )
        .unwrap();
        writeln!(stdin, r#"{{"jsonrpc":"2.0","id":2,"method":"tools/list"}}"#).unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{{"name":"describe_check","arguments":{{"path":"{}"}}}}}}"#,
            root.display()
        )
        .unwrap();
    }
    let out = child.wait_with_output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(text.contains("describe_check"), "{text}");
    assert!(text.contains("listing"), "{text}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn usage_error_exit_2() {
    let (code, _) = run(&["simulate", "--agent", "banana"]);
    assert_eq!(code, 2);
}

#[test]
fn canary_secrets_never_echoed() {
    // P0 regression: URL userinfo/query/fragment, command-embedded tokens,
    // args, env and header values must never appear in any output mode.
    let root = tmpdir("canary");
    write_skill(&root, "alpha", "Do alpha things. Use when user says alpha.");
    std::fs::write(
        root.join(".mcp.json"),
        r#"{"mcpServers":{
          "remote":{"url":"https://user:CANARY-PASS-1@example.com/mcp?token=CANARY-QUERY-2#CANARY-FRAG-3",
                    "headers":{"Authorization":"Bearer CANARY-HEADER-4"}},
          "local":{"command":"/opt/CANARY-CMD-5/run.sh","args":["--api-key","CANARY-ARG-6"],
                   "env":{"KEY":"CANARY-ENV-7"}},
          "weird":{"command":"CANARY-CMD-8"}
        }}"#,
    )
    .unwrap();
    for args in [
        vec!["check", "--path", root.to_str().unwrap()],
        vec!["check", "--path", root.to_str().unwrap(), "--json"],
        vec!["scan", "--path", root.to_str().unwrap()],
        vec!["scan", "--path", root.to_str().unwrap(), "--json"],
        vec!["mcp", "--path", root.to_str().unwrap()],
        vec!["mcp", "--path", root.to_str().unwrap(), "--json"],
    ] {
        let (_, out) = run(&args);
        for canary in [
            "CANARY-PASS-1",
            "CANARY-QUERY-2",
            "CANARY-FRAG-3",
            "CANARY-HEADER-4",
            "CANARY-CMD-5",
            "CANARY-ARG-6",
            "CANARY-ENV-7",
            "CANARY-CMD-8",
            "example.com",
        ] {
            assert!(!out.contains(canary), "{canary} leaked in {args:?}:\n{out}");
        }
    }
    // Presence/counts are still reported.
    let (_, out) = run(&["mcp", "--path", root.to_str().unwrap(), "--json"]);
    assert!(out.contains("\"url_has_credentials\":true"), "{out}");
    assert!(out.contains("\"url_query_param_count\":1"), "{out}");
    assert!(out.contains("\"header_keys\":1"), "{out}");
    assert!(out.contains("\"command_present\":true"), "{out}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn bad_path_and_malformed_config_are_not_false_green() {
    let (code, _) = run(&["check", "--path", "/nonexistent-descfit-dir-xyz"]);
    assert_eq!(code, 2, "nonexistent --path must be a usage error");
    let root = tmpdir("malformed");
    write_skill(&root, "alpha", "Do alpha. Use when alpha.");
    std::fs::write(root.join(".mcp.json"), "{not json, token=CANARY-BAD-9").unwrap();
    let (code, out) = run(&["check", "--path", root.to_str().unwrap()]);
    assert_eq!(code, 1, "malformed config must be a finding: {out}");
    assert!(out.contains("malformed MCP config"), "{out}");
    assert!(!out.contains("CANARY-BAD-9"), "{out}");
    let (code, out) = run(&["check", "--path", root.to_str().unwrap(), "--json"]);
    assert_eq!(code, 1);
    assert!(out.contains("\"warnings\""), "{out}");
    assert!(out.contains("\"assumptions\""), "{out}");
    assert!(out.contains("\"verdict\":\"findings\""), "{out}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn verdict_degraded_and_nothing_found_are_not_clean() {
    // One over-cap skill: truncated but not name-only -> degraded, not clean.
    let root = tmpdir("degraded");
    write_skill(&root, "big", &"word ".repeat(400));
    let (_, out) = run(&["check", "--path", root.to_str().unwrap(), "--json"]);
    assert!(out.contains("\"verdict\":\"degraded\""), "{out}");
    let _ = std::fs::remove_dir_all(&root);
    // Empty dir: nothing-found, exit 1 (never a pass).
    let root = tmpdir("empty");
    let (code, out) = run(&["check", "--path", root.to_str().unwrap(), "--json"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("\"verdict\":\"nothing-found\""), "{out}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn chinese_is_default_and_lang_switches() {
    let root = tmpdir("lang");
    write_skill(&root, "alpha", "Do alpha. Use when alpha.");
    let out = Command::new(bin())
        .args(["describe", "check", "--path", root.to_str().unwrap()])
        .env("LANG", "zh_CN.UTF-8")
        .env_remove("LC_ALL")
        .env_remove("LANGUAGE")
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("账单"), "zh default expected:\n{text}");
    let (_, out) = run(&["check", "--path", root.to_str().unwrap(), "--lang", "en"]);
    assert!(out.contains("bill"), "{out}");
    let (code, _) = run(&["check", "--lang", "fr"]);
    assert_eq!(code, 2);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn deeply_nested_mcp_config_is_malformed_not_a_crash() {
    // Regression: the describe JSON parser had no nesting cap, so a
    // deeply nested config aborted the process (stack overflow)
    // instead of reporting a malformed-config finding.
    let root = tmpdir("deep-nesting");
    write_skill(&root, "alpha", "Do alpha. Use when alpha.");
    let deep = "[".repeat(10_000) + &"]".repeat(10_000);
    std::fs::write(root.join(".mcp.json"), deep).unwrap();
    let (code, out) = run(&["check", "--path", root.to_str().unwrap()]);
    assert_eq!(
        code, 1,
        "deep nesting must be a finding, not a crash: {out}"
    );
    assert!(out.contains("malformed MCP config"), "{out}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn non_rfc8259_mcp_config_is_malformed_not_clean() {
    // Regression: `01` (leading-zero number) and a raw control
    // character inside a string are invalid JSON the real host
    // rejects, but the lenient describe parser reported the config
    // clean and counted its server.
    for (tag, cfg) in [
        (
            "leading-zero",
            "{\"mcpServers\":{\"x\":{\"command\":\"foo\",\"args\":[01]}}}",
        ),
        (
            "raw-control",
            "{\"mcpServers\":{\"x\":{\"command\":\"foo\nbar\"}}}",
        ),
    ] {
        let root = tmpdir(tag);
        write_skill(&root, "alpha", "Do alpha. Use when alpha.");
        std::fs::write(root.join(".mcp.json"), cfg).unwrap();
        let (code, out) = run(&["check", "--path", root.to_str().unwrap()]);
        assert_eq!(code, 1, "{tag} config must be a finding: {out}");
        assert!(out.contains("malformed MCP config"), "{tag}: {out}");
        let _ = std::fs::remove_dir_all(&root);
    }
}
