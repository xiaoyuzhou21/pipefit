---
name: csv-review
description: 检查 CSV 表格数据质量。当用户想检查 CSV、清洗表格、找重复行或空值时使用本 Skill。
version: 0.1.0
license: MIT
allowed-tools: Read
---

# CSV Review

检查 CSV 表格：列数一致性、重复行、空值、编码问题。只读，不改原文件。

## 步骤

1. 读表头与前若干行，确认分隔符与编码。
2. 报告重复行、空值列、列数不一致的行号。
3. 只报告，不修改原文件；修复建议单独列出。
