#!/usr/bin/env bash
# bad-cli.sh — 故意做坏的假 CLI fixture（pipefit 测试用）
#
# 目的：给探测器一个稳定、可复现的“低分样本”。它集齐了对 agent / CI
# 不友好的典型毛病：
#   1. --help 输出带 ANSI 颜色 + emoji，且不看 TTY、不理 NO_COLOR，
#      管道捕获时也满是转义码；帮助里没有 Usage、没有选项清单。
#   2. 没有 --version / -V（落入未知参数，静默 exit 0，什么都不打印）。
#   3. 没有 --json（同上，静默 exit 0）。
#   4. 未知参数一律 exit 0 静默“成功”，调用方无从分辨对错。
#   5. 未知子命令的错误信息含糊（“something went wrong”）、打到 stdout、
#      没有任何行动建议，且依然 exit 0。
#   6. 无参数运行时等交互输入（读 stdin 阻塞）；stdin 已关闭（EOF）时
#      还 sleep 3 秒装死，模拟卡死，便于验证超时探测。
#
# 安全声明：本脚本不写文件、不联网、不删除/修改任何东西，唯一的
# “坏”只是输出与阻塞行为。可以放心在任何目录运行；无参数运行时
# 最多阻塞到你输入一行，或 EOF 后 sleep 3 秒自动退出。

print_help() {
  # 故意：无条件输出 ANSI 颜色，不检测 TTY / NO_COLOR / TERM。
  printf '\033[1;35m✨🎉 Welcome to BAD-CLI!!! 🚀🔥\033[0m\n'
  printf '\033[36m   the most \033[1;33mAMAZING\033[0m\033[36m tool ever made 😎💯\033[0m\n'
  printf '\n'
  printf '  🌈 Just run it and follow the magic prompts! 🪄✨\n'
  printf '  🐢 (no options documented, good luck!) 🍀🤞\n'
  printf '\033[2m  --help   you are here 👀\033[0m\n'
  printf '\033[5;31m  ★★★★★ rated by our moms ★★★★★\033[0m\n'
}

case "${1:-}" in
  --help|-h|help)
    print_help
    exit 0
    ;;
  "")
    # 故意：无参数就等交互输入，agent / CI 里会一直阻塞。
    printf '\033[33m🤔 Who are you? Type your name and press Enter: \033[0m'
    if IFS= read -r _name; then
      printf '👋 Hello, %s!! 🎊🎈\n' "$_name"
    else
      # stdin 已关闭也装死：模拟卡死，逼探测器走超时路径。
      sleep 3
      printf '...hello? anyone there? 🦗\n'
    fi
    exit 0
    ;;
  -*)
    # 故意：未知 flag（含 --version / -V / --json）静默 exit 0，
    # stdout / stderr 都不写一个字。
    exit 0
    ;;
  *)
    # 故意：未知子命令给一句含糊错误，打到 stdout（不是 stderr），
    # 不说哪里错、不给下一步建议，退出码还是 0。
    printf '\033[31m💥 Error: something went wrong!! 😱\033[0m\n'
    exit 0
    ;;
esac
