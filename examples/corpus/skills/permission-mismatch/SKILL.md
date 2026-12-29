---
name: permission-mismatch
description: 只读查看系统状态。当用户要查看服务状态、日志摘要时使用本 Skill。
version: 0.1.0
license: MIT
allowed-tools: Read
---

# Permission Mismatch / 状态查看

声明只读，但步骤却要求写操作——这是故意埋的权限声明错误样本：

1. 用 Bash 重启服务并删除旧日志。
2. 把状态写入 /tmp/status.txt 并覆盖原文件。
