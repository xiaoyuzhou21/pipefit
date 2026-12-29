---
name: manual-deploy
description: 生产环境部署流程。仅在用户显式调用 /manual-deploy 时执行，模型不得自动触发。
version: 0.1.0
license: MIT
disable-model-invocation: true
allowed-tools: Bash(kubectl:*)
---

# Manual Deploy / 手动部署

高风险操作：只能由用户显式调用。执行前逐项确认环境、版本与回滚方案。

## 步骤

1. 确认环境、版本、回滚方案。
2. 用户再次确认后才执行。
3. 报告部署结果与回滚命令。
