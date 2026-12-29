#!/usr/bin/env bash
# Assert every hard-coded version surface matches Cargo.toml.
set -euo pipefail
cd "$(dirname "$0")/.."
version="$(awk '/^\[package\]/{p=1;next} /^\[/{p=0} p&&/^version[[:space:]]*=/{sub(/^[^"]*"/,"");sub(/".*$/,"");print;exit}' Cargo.toml)"
fail=0
check() { # file, expected-substring
  if ! grep -qF "$2" "$1"; then echo "::error::$1 missing '$2' (Cargo.toml is $version)"; fail=1; fi
}
check app/src-tauri/Cargo.toml "version = \"$version\""
check app/src-tauri/tauri.conf.json "\"version\": \"$version\""
check server.json "\"version\": \"$version\""
check action.yml "ver=\"v$version\""
check README.md "xiaoyuzhou21/pipefit@v$version"
check README.zh-CN.md "xiaoyuzhou21/pipefit@v$version"
check app/README.md "v$version"
check examples/skill-ci.yml "pipefit@v$version"
check examples/skill-sarif.yml "pipefit@v$version"
check examples/pre-commit-config.yaml "rev: v$version"
check docs/pre-commit.md "rev: v$version"
check src/init.rs "INIT_PINNED_VERSION: &str = \"$version\""
check CHANGELOG.md "## [$version]"
[ "$fail" -eq 0 ] && echo "version sync OK: $version"
exit "$fail"
