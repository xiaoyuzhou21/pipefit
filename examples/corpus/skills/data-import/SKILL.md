---
name: data-import
description: 把 CSV、JSON 或 Excel 文件导入数据库。当用户要导入、上传或加载数据文件时使用本 Skill。
version: 0.1.0
license: MIT
allowed-tools: Read, Bash(psql:*)
---

# Data Import / 数据导入

校验文件结构后导入，报告成功与失败行数。导入前先备份目标表。

## 步骤

1. 校验表头与类型。
2. 备份目标表后导入。
3. 报告成功/失败行数，失败不静默跳过。
