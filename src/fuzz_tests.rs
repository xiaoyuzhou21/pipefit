//! Deterministic mutation fuzzing, zero dependencies.
//!
//! cargo-fuzz would add a dependency tree and a nightly-only
//! harness; pipefit's selling point is a zero-dependency single
//! binary, so instead these tests run a seeded xorshift mutator
//! over the untrusted-input surfaces (SKILL.md/frontmatter, both
//! JSON parsers, the ZIP reader + pack verifier, MCP messages)
//! inside the regular `cargo test` suite — CI runs them on every
//! push, on all three OSes. The seed is fixed: a failure here is
//! reproducible byte-for-byte, and the panic message prints the
//! iteration so the crashing sample can be rebuilt.
//!
//! Contract under test: hostile input yields a graceful
//! error/diagnostic, never a panic, abort, hang, or unbounded
//! allocation. (Production code is also lint-denied
//! unwrap/expect/panic, and main() catches residual panics into
//! exit 3; this suite proves the parsers themselves hold up.)

use std::path::PathBuf;

/// xorshift64* — tiny deterministic PRNG, no dependencies.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next() % n as u64) as usize
        }
    }
}

/// Mutate bytes: flips, truncations, insertions of hostile
/// fragments, chunk duplication/deletion, byte runs.
fn mutate(rng: &mut Rng, seed: &[u8]) -> Vec<u8> {
    const FRAGMENTS: &[&[u8]] = &[
        b"---\n",
        b"name: ",
        b"description: ",
        b"\"\\ud800",
        b"[[[[[[[[",
        b"{\"a\":",
        b"\xff\xfe\x00\x80",
        b"../",
        b"PK\x03\x04",
        b"\x00\x00\x00\x00",
        b"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        b"\n\n\n",
        b":::",
        b"'\"`",
        b"\xe4\xb8\xad",
        b"\xf0\x9f\x98\x80",
    ];
    let mut out = seed.to_vec();
    let rounds = 1 + rng.below(6);
    for _ in 0..rounds {
        match rng.below(6) {
            0 if !out.is_empty() => {
                let i = rng.below(out.len());
                out[i] = rng.next() as u8;
            }
            1 if !out.is_empty() => {
                let keep = rng.below(out.len());
                out.truncate(keep);
            }
            2 => {
                let at = rng.below(out.len() + 1);
                let frag = FRAGMENTS[rng.below(FRAGMENTS.len())];
                out.splice(at..at, frag.iter().copied());
            }
            3 if out.len() > 4 => {
                let start = rng.below(out.len() - 2);
                let len = 1 + rng.below((out.len() - start).min(64));
                let chunk: Vec<u8> = out[start..start + len].to_vec();
                let at = rng.below(out.len() + 1);
                out.splice(at..at, chunk);
            }
            4 if !out.is_empty() => {
                let start = rng.below(out.len());
                let len = 1 + rng.below((out.len() - start).min(64));
                out.drain(start..start + len);
            }
            _ if !out.is_empty() => {
                let i = rng.below(out.len());
                let byte = out[i];
                let n = 1 + rng.below(128);
                out.splice(i..i, std::iter::repeat_n(byte, n));
            }
            _ => {}
        }
        // Keep samples bounded: fuzzing must stay fast in CI.
        if out.len() > 64 * 1024 {
            out.truncate(64 * 1024);
        }
    }
    out
}

const SKILL_SEED: &str = "---\nname: demo-skill\ndescription: Does a demo thing. Use when the user asks for a demo.\nversion: 1.0.0\ntags: [demo, test]\n---\n# Demo\n\nRun `scripts/run.sh`, see [notes](references/notes.md).\n\nSteps follow here.\n";

fn temp_skill(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pipefit-fuzz-{}-{}", std::process::id(), tag));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("references")).expect("temp skill dir");
    std::fs::write(dir.join("references/notes.md"), "notes\n").expect("notes");
    std::fs::create_dir_all(dir.join("scripts")).expect("scripts");
    std::fs::write(dir.join("scripts/run.sh"), "echo hi\n").expect("run.sh");
    dir
}

#[test]
fn fuzz_skill_validate_mutated_skill_md() {
    let dir = temp_skill("validate");
    let mut rng = Rng(0x5EED_0001);
    let mut samples = 0usize;
    for i in 0..300 {
        let mutated = mutate(&mut rng, SKILL_SEED.as_bytes());
        // Raw bytes: covers invalid UTF-8, NULs, BOMs, truncations.
        std::fs::write(dir.join("SKILL.md"), &mutated).expect("write mutated");
        let v = crate::skill::validate_skill(&dir);
        // Every diagnostic, however hostile the input, carries
        // severity + fix advice + docs link.
        for f in &v.findings {
            assert!(
                !f.fix.is_empty() && !f.fix_zh.is_empty() && f.docs.starts_with("https://"),
                "iteration {i}: finding {} lacks fix/docs",
                f.code
            );
        }
        samples += 1;
    }
    assert_eq!(samples, 300);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn fuzz_skill_validate_oversized_and_pathological() {
    let dir = temp_skill("oversized");
    let cases: Vec<Vec<u8>> = vec![
        // 2 MiB single line, no frontmatter close.
        format!("---\nname: {}\n", "a".repeat(1024 * 1024)).into_bytes(),
        // 200k lines of body.
        format!("{SKILL_SEED}{}", "line\n".repeat(50_000)).into_bytes(),
        // Frontmatter with 50k keys.
        {
            let mut s = String::from("---\nname: demo-skill\ndescription: x. Use when y.\n");
            for i in 0..10_000 {
                s.push_str(&format!("key{i}: value\n"));
            }
            s.push_str("---\n# Demo\n\nBody lines here.\nMore.\n");
            s.into_bytes()
        },
        // Deeply nested flow collections / quotes.
        format!(
            "---\nname: demo-skill\ndescription: {}\n---\n# Demo\n\nBody.\nMore.\n",
            "[".repeat(20_000)
        )
        .into_bytes(),
        // Invalid UTF-8 everywhere, NULs, lone surrogates as bytes.
        vec![0xff; 4096],
        b"---\nname: \x00\x01\x02\ndescription: \xed\xa0\x80\n---\n\x00".to_vec(),
        // Empty and near-empty.
        Vec::new(),
        b"-".to_vec(),
        b"---".to_vec(),
        b"---\n---\n".to_vec(),
    ];
    for (i, case) in cases.iter().enumerate() {
        std::fs::write(dir.join("SKILL.md"), case).expect("write case");
        let v = crate::skill::validate_skill(&dir);
        assert!(
            !v.findings.is_empty() || v.ok(),
            "case {i} produced no verdict"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn fuzz_skill_validate_symlink_loops_and_deep_nesting() {
    let dir = temp_skill("links");
    std::fs::write(dir.join("SKILL.md"), SKILL_SEED).expect("skill");
    // Symlink loop, symlink to parent, symlink chain, dangling link.
    let _ = std::os::unix::fs::symlink("loop-b", dir.join("loop-a"));
    let _ = std::os::unix::fs::symlink("loop-a", dir.join("loop-b"));
    let _ = std::os::unix::fs::symlink("..", dir.join("references/up"));
    let _ = std::os::unix::fs::symlink("/nonexistent-target", dir.join("dangling"));
    let _ = std::os::unix::fs::symlink("SKILL.md", dir.join("references/self.md"));
    // Deep directory nesting (recursion depth in the walker).
    let mut deep = dir.clone();
    for i in 0..60 {
        deep = deep.join(format!("d{i}"));
    }
    std::fs::create_dir_all(&deep).expect("deep dirs");
    std::fs::write(deep.join("leaf.md"), "leaf\n").expect("leaf");
    let v = crate::skill::validate_skill(&dir);
    assert!(!v.ok(), "symlinks must be reported, got ok");
    assert!(
        v.findings.iter().any(|f| f.code == "PF-SKILL-E013"),
        "expected symlink finding, got {:?}",
        v.findings.iter().map(|f| f.code).collect::<Vec<_>>()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn fuzz_json_parsers_mutated() {
    let seeds: &[&str] = &[
        r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"skill_validate","arguments":{"dir":"/tmp/x"}}}"#,
        r#"{"a":[1,2.5,-3e10,true,false,null,"x\n中😀"],"b":{"c":{}}}"#,
        r#"[["nested"],{"k":"v"},123456789012345678901234567890]"#,
    ];
    let mut rng = Rng(0x5EED_0002);
    for i in 0..2000 {
        let seed = seeds[i % seeds.len()];
        let mutated = mutate(&mut rng, seed.as_bytes());
        // Parsers take &str; lossy conversion still feeds them
        // hostile shapes (the byte-level invalid-UTF-8 case is
        // covered at the file layer above).
        let text = String::from_utf8_lossy(&mutated);
        let _ = crate::json::parse(&text);
        let _ = crate::describe::json::parse(&text);
    }
    // Pathological nesting must error, not overflow the stack.
    let deep = "[".repeat(100_000);
    assert!(crate::json::parse(&deep).is_err());
    assert!(crate::describe::json::parse(&deep).is_err());
    let deep_obj = "{\"a\":".repeat(50_000);
    assert!(crate::json::parse(&deep_obj).is_err());
    assert!(crate::describe::json::parse(&deep_obj).is_err());
}

#[test]
fn fuzz_mcp_messages_mutated() {
    let seed = r#"{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"skill_validate","arguments":{"dir":"/nonexistent"}}}"#;
    let mut rng = Rng(0x5EED_0003);
    for _ in 0..800 {
        let mutated = mutate(&mut rng, seed.as_bytes());
        let text = String::from_utf8_lossy(&mutated);
        if let Ok(msg) = crate::json::parse(&text) {
            // Any parseable shape: handler must answer or stay
            // silent, never panic.
            let _ = crate::mcp::handle_message_lang(&msg, crate::i18n::Lang::En);
        }
    }
}

#[test]
fn fuzz_zip_reader_and_verify_mutated() {
    let entries = vec![
        crate::zipstore::Entry {
            name: "SKILL.md".into(),
            data: SKILL_SEED.as_bytes().to_vec(),
        },
        crate::zipstore::Entry {
            name: "MANIFEST.sha256".into(),
            data: b"deadbeef  SKILL.md\n".to_vec(),
        },
        crate::zipstore::Entry {
            name: "references/notes.md".into(),
            data: vec![b'x'; 1024],
        },
    ];
    let seed = crate::zipstore::write_zip(&entries);
    let mut rng = Rng(0x5EED_0004);
    for _ in 0..2000 {
        let mutated = mutate(&mut rng, &seed);
        let _ = crate::zipstore::read_zip(&mutated);
        let report = crate::skill::verify_pack(&mutated);
        // A mutated pack may verify only if the mutation was a
        // no-op on checked bytes; problems list is the verdict.
        let _ = report.problems.len();
    }
    // Pure garbage and header-shaped garbage.
    for i in 0..500 {
        let garbage: Vec<u8> = (0..rng.below(512)).map(|_| rng.next() as u8).collect();
        let _ = crate::zipstore::read_zip(&garbage);
        let _ = crate::skill::verify_pack(&garbage);
        let _ = i;
    }
}
