#!/usr/bin/env bash
# good-cli.sh — 模范 CLI fixture（pipefit 测试用）
#
# 目的：给探测器一个稳定、可复现的“满分样本”。它示范 agent / CI
# 友好的表面行为：
#   1. --help 清晰：有 Usage、子命令、选项、示例、退出码、JSON 字段说明。
#   2. --version / -V 输出 semver（good-cli 1.2.3），exit 0。
#   3. --json 输出合法 JSON（单行、字段稳定），exit 0。
#   4. 未知参数 exit 2，错误打到 stderr 并给出用法提示；stdout 保持干净。
#   5. 从不输出 ANSI 颜色（非 TTY 自然无色；NO_COLOR 也被接受），
#      无 spinner、无回车重绘，输出有界、纯文本可解析。
#   6. 从不阻塞：无参数直接打印状态并 exit 0，不等交互输入、不开 pager。
#
# 安全声明：本脚本不写文件、不联网、不删除/修改任何东西，只打印文本。

set -u

VERSION="1.2.3"
PROG="good-cli"

print_help() {
  cat <<EOF
Usage: $PROG [OPTIONS] [COMMAND]

A small example CLI that behaves well for both humans and agents.
Read-only: never prompts for input.

Commands:
  status          Show current status (default when no command is given)

Options:
  -h, --help      Show this help message and exit
  -V, --version   Show version and exit
      --json      Output status as JSON (machine-readable)
      --quiet     Only print the status line
      --verbose   Print extra detail
      --no-color  Disable colored output (always plain anyway)

JSON output:
  With --json, status is printed as one JSON object on stdout:
  {"name": string, "version": string, "status": string, "items": array}
  Example: {"name":"$PROG","version":"$VERSION","status":"ok","items":[]}

Examples:
  $PROG
  $PROG status
  $PROG --json
  $PROG status --json

Environment:
  NO_COLOR        Accepted; output is always plain text, never colored

Exit codes:
  0  success
  2  invalid argument (error message and usage hint go to stderr)

Docs: https://example.com/good-cli
EOF
}

print_version() {
  printf '%s %s\n' "$PROG" "$VERSION"
}

print_status_text() {
  printf '%s: ok (version %s)\n' "$PROG" "$VERSION"
}

print_status_json() {
  printf '{"name":"%s","version":"%s","status":"ok","items":[]}\n' "$PROG" "$VERSION"
}

usage_error() {
  # 错误只进 stderr，stdout 保持干净；说清错在哪，并给出下一步。
  printf 'error: %s\n' "$1" >&2
  printf "Try '%s --help' for usage.\n" "$PROG" >&2
  exit 2
}

main() {
  local json=0
  local command=""

  while [ $# -gt 0 ]; do
    case "$1" in
      -h|--help)
        print_help
        exit 0
        ;;
      -V|--version)
        print_version
        exit 0
        ;;
      --json)
        json=1
        ;;
      --quiet|--verbose|--no-color)
        ;;

      status)
        if [ -n "$command" ]; then
          usage_error "unexpected argument '$1'"
        fi
        command="status"
        ;;
      --)
        shift
        if [ $# -gt 0 ]; then
          usage_error "unexpected argument '$1'"
        fi
        break
        ;;
      -*)
        usage_error "unknown option '$1'"
        ;;
      *)
        usage_error "unknown command '$1'"
        ;;
    esac
    shift
  done

  if [ "$json" -eq 1 ]; then
    print_status_json
  else
    print_status_text
  fi
  exit 0
}

main "$@"
