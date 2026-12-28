# 分数徽章示例 / Score badge example

![agent-friendly](badge.svg)

这是 pipefit 用自己探自己生成的真实徽章快照：2026-12-28，
pipefit v0.2.22 本地 release 构建自检 **100/100 A**（probe
ruleset v2）。徽章是生成时刻的快照，不是实时证明；复现命令：

This is a real badge snapshot of pipefit probing itself:
2026-12-28, pipefit v0.2.22 local release build, **100/100 A**
(probe ruleset v2). A badge is a snapshot from generation time,
not live proof. Reproduce it:

```sh
pipefit badge ./pipefit --out badge.svg --endpoint pipefit-endpoint.json
```

- [`badge.svg`](badge.svg) — 静态 SVG，README 贴一行
  `![agent-friendly](badge.svg)`，离线/私有仓可用。
- [`pipefit-endpoint.json`](pipefit-endpoint.json) — shields.io
  endpoint JSON；托管到公开 URL 后 README 贴一行
  `![agent-friendly](https://img.shields.io/endpoint?url=<你的JSON地址>)`。

规范（字段、颜色段、诚实用法）见
[docs/skill-lint-rules.md](../../docs/skill-lint-rules.md) 的
「分数徽章规范」一节。CI 门禁请用
`pipefit probe ./my-cli --fail-under <门槛>`，徽章只作展示。

Spec (fields, color bands, honest use):
[docs/skill-lint-rules.md](../../docs/skill-lint-rules.md),
"Score badge" section. Gate in CI with `--fail-under`;
the badge is display only.
