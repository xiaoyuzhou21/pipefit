#!/bin/sh
# pipefit-skill-lint — pre-commit 入口：把变更的 SKILL.md 映射回技能目录再 lint。
# pre-commit entry: map changed SKILL.md files back to their skill folders, then lint each folder once.
# 需要 PATH 上有 pipefit（cargo install pipefit，或从 Releases 下载预构建包）。
# Requires pipefit on PATH (cargo install pipefit, or a Releases binary).
# pre-commit 顺序是 entry + 配置 args + 文件名；args 原样转发（如 --strict / --lang zh）。
# pre-commit passes entry + configured args + filenames; args are forwarded verbatim.
set -u
if ! command -v pipefit >/dev/null 2>&1; then
  echo "pipefit-skill-lint: pipefit 不在 PATH 上 / pipefit not found on PATH" >&2
  echo "  安装 / install: cargo install pipefit  (或 Releases 预构建包 / or a Releases binary)" >&2
  exit 2
fi
opts=""
while [ $# -gt 0 ]; do
  case "$1" in
    --lang|--config) opts="$opts $1 $2"; shift 2 ;;
    -*) opts="$opts $1"; shift ;;
    *) break ;;
  esac
done
dirs=""
for f in "$@"; do
  d=$(dirname "$f")
  case " $dirs " in *" $d "*) ;; *) dirs="$dirs $d" ;; esac
done
if [ -z "$dirs" ]; then
  echo "pipefit-skill-lint: 没有 SKILL.md 变更，跳过 / no SKILL.md changed, skipping"
  exit 0
fi
status=0
for d in $dirs; do
  # shellcheck disable=SC2086
  pipefit skill validate "$d" $opts || status=$?
done
exit "$status"
