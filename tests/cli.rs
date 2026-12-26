use std::path::PathBuf;
use std::process::Command;

fn pipefit() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pipefit"))
}

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(name)
}

#[test]
fn help_and_version_exit_zero() {
    let out = pipefit().arg("--help").output().unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("Usage:"));
    let out = pipefit().arg("--version").output().unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("pipefit"));
}

#[test]
fn unknown_flag_exits_two_with_actionable_error() {
    let out = pipefit().arg("--nope").output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("--help"));
}

#[test]
fn self_probe_scores_high() {
    let me = env!("CARGO_BIN_EXE_pipefit");
    let out = pipefit().args(["probe", me, "--json"]).output().unwrap();
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    // Parse the score without a JSON dependency.
    let score: u32 = text
        .lines()
        .find_map(|l| l.trim().strip_prefix("\"score\": "))
        .and_then(|v| v.trim_end_matches(',').parse().ok())
        .expect("score in json");
    assert!(
        score >= 90,
        "pipefit should pass its own checkup, got {}",
        score
    );
}

// Fixtures are POSIX shell scripts; they cannot execute on Windows.
#[cfg(not(windows))]
#[test]
fn bad_fixture_is_caught_and_good_fixture_passes() {
    for (name, expect_high) in [("bad-cli.sh", false), ("good-cli.sh", true)] {
        let path = fixture(name);
        if !path.exists() {
            continue; // fixtures are provided by the test workstream
        }
        let out = pipefit()
            .args(["probe", path.to_str().unwrap(), "--json"])
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        let score: u32 = text
            .lines()
            .find_map(|l| l.trim().strip_prefix("\"score\": "))
            .and_then(|v| v.trim_end_matches(',').parse().ok())
            .expect("score in json");
        if expect_high {
            assert!(score >= 85, "good fixture scored {}", score);
        } else {
            assert!(score <= 50, "bad fixture scored {}", score);
        }
    }
}

#[test]
fn fail_under_gate() {
    let me = env!("CARGO_BIN_EXE_pipefit");
    let out = pipefit()
        .args(["probe", me, "--fail-under", "100"])
        .output()
        .unwrap();
    // Either we truly score 100 (exit 0) or the gate trips (exit 1);
    // it must never be a usage error.
    assert!(matches!(out.status.code(), Some(0) | Some(1)));
    let out = pipefit()
        .args(["probe", "ls", "--fail-under", "100"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1), "ls cannot score 100");
}

#[test]
fn skill_pack_verify_roundtrip() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let sample = root.join("examples/sample-skill");
    if !sample.exists() {
        return;
    }
    let out_zip = std::env::temp_dir().join(format!("pipefit-it-{}.zip", std::process::id()));
    let out = pipefit()
        .args([
            "skill",
            "pack",
            sample.to_str().unwrap(),
            "--out",
            out_zip.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "pack failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let out = pipefit()
        .args(["skill", "verify", out_zip.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(out.status.success());
    let _ = std::fs::remove_file(&out_zip);
}

#[cfg(not(windows))]
#[test]
fn hanging_cli_times_out_instead_of_hanging_pipefit() {
    // Shell script whose child (sleep) inherits the pipes: killing only
    // the direct child used to hang pipefit forever (audit P0-1).
    let dir = std::env::temp_dir().join(format!("pipefit-hang-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let script = dir.join("hang.sh");
    std::fs::write(&script, "#!/bin/sh\nsleep 60\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let start = std::time::Instant::now();
    let out = pipefit()
        .args(["probe", script.to_str().unwrap(), "--json"])
        .output()
        .unwrap();
    assert!(
        start.elapsed() < std::time::Duration::from_secs(20),
        "probe took {:?}",
        start.elapsed()
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("\"timed_out\": true"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn nonexistent_target_exits_two() {
    let out = pipefit()
        .args(["probe", "/nonexistent/binary-xyz", "--json"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stdout).contains("spawn_error"));
}
