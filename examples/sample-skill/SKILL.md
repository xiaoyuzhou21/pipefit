---
name: sample-skill
description: 示例 Skill：演示合规的 SKILL.md 写法。当用户想了解 pipefit skill 的文件结构、frontmatter 字段或引用写法时，使用本 Skill 作为模板讲解。
version: 0.1.0
license: MIT
tags: example, template
---

# Sample Skill

这是一个合格的示例 Skill，用来演示 `pipefit skill validate`
期望的文件结构与写法。它本身不执行任何操作，只提供讲解模板。

## 何时使用

- 用户询问 Skill 文件夹应该如何组织时。
- 用户想照着模板新建自己的 Skill 时。
- 演示 frontmatter 必填字段（`name`、`description`）与可选字段
  （`version`、`license`、`tags`）的写法时。

## 步骤

1. 先说明根目录必须有 `SKILL.md`，且 frontmatter 位于文件开头。
2. 再讲解 `name` 使用小写 kebab-case，并应与文件夹名一致。
3. 最后说明 `description` 要写清「做什么 + 何时触发」，
   这是 Agent 判断是否启用本 Skill 的依据。

更详细的字段说明与常见错误见
[references/notes.md](references/notes.md)，讲解时引用其中内容，
不要凭记忆编造字段规则。

## 边界与注意事项

- 本示例只做讲解，不修改用户文件，不运行任何命令。
- 若用户的问题超出 Skill 结构范畴，明确说明并转交其他能力，
  不要硬套本模板。
- 引用包内文件时使用相对路径，并确保目标文件真实存在；
  引用不存在的文件会被校验器以 PF-SKILL-E030 报错。

Codex 技能列表展示用的界面元数据在 `agents/openai.yaml`，
Claude Code 会忽略它；两边共用同一份 `SKILL.md`。
