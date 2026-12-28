# 兼容矩阵 / Compatibility matrix

pipefit 检查 Claude Code 与 Codex 共用的 Agent Skills 格式
（`SKILL.md` + 附带文件）。但不是每条规则都来自官方标准：本页
逐项标注来源，避免把作者经验误认为规范。

pipefit lints the Agent Skills format shared by Claude Code and
Codex. Not every rule is an official standard, though — this page
tags each item's source so author guidance is never mistaken for
spec.

来源标注 / Source tags：**[spec]** Agent Skills 规范（据
skill-lint/1 注册表记录，仓内暂无外部规范链接）· **[host-doc]**
宿主专属（清单预算为 2026-12 公开文档，其余为注册表归属标注）·
**[advisory]** pipefit 作者建议/启发式，非官方标准 · **—**
仓内无证据，不作断言。

[spec] = Agent Skills spec as recorded in the skill-lint/1 registry
(no external spec link in-repo yet) · [host-doc] = host-specific
(listing budgets per public docs as of 2026-12; other attributions
per registry) · [advisory] = pipefit author guidance/heuristic, not
an official standard · — = no evidence in this repo; no claim made.

| 项目 Item | Agent Skills | Claude Code | Codex | pipefit 检查 / 证据 Check & evidence |
|---|---|---|---|---|
| 入口 `SKILL.md`（精确大小写）Entry file, exact case | [spec] 共用格式 shared format | [spec] 同左 same | [spec] 同左 same | E002；[skill-lint-rules.md](skill-lint-rules.md) |
| `name` 1–64、小写 kebab-case、无首尾/连续连字符 | [spec] | [spec] 同左 | [spec] 同左 | E023 |
| `name` 含 `claude`/`anthropic` Vendor word in name | — | [advisory] 宿主可能拒绝（未指明宿主）host may reject, host unspecified | [advisory] 同左 same | W023 |
| `name` 与文件夹名一致 Name matches folder | [spec] 实现消息称规范要求一致 spec requires match (per implementation message) | [advisory] 有些宿主拒绝加载（未指明）some hosts reject, unspecified | [advisory] 同左 same | W024（注册表措辞较弱，待与规范原文对齐 registry wording weaker, to align） |
| `description` 必填、≤1024 字符 Required, ≤1024 chars | [spec] | [spec] 同左 | [spec] 同左 | E025（计数按 Unicode 标量，见 skill-pack.md） |
| 触发质量（太短/无触发语/尖括号）Trigger quality | [advisory] 启发式 heuristic | [advisory] 同左 | [advisory] 同左 | W025 |
| `when_to_use` 及 `argument-hint`/`model`/`context`/`agent`/`hooks`/`paths`/`shell` 等字段 Host fields | — 非规范字段 not a spec field | [host-doc] Claude Code 字段 Claude Code fields | — 仓内未见 not seen in repo | 已知字段白名单 allowlist |
| 清单单条上限 Listing per-skill cap | — | [host-doc] 1536 字符，超出截断 1536 chars, truncated beyond | [host-doc] 1024 字符 1024 chars | W035（按 description+when_to_use 计，见注）；[mcp.md](mcp.md) |
| 清单总预算 Listing budget | — | [host-doc] 约上下文 1% ~1% of context | [host-doc] 约上下文 2% ~2% of context | describe 模拟 simulation；[mcp.md](mcp.md) |
| `agents/openai.yaml` `display_name`/`short_description` | — | — | [host-doc] UI 元数据，缺失警告 UI metadata, warn if incomplete | W034 |
| `compatibility` ≤500、`license`、`metadata`、`allowed-tools` 字段 Fields | [spec] 字段属规范 fields are spec | [spec] 同左 | [spec] 同左 | E029/W029（格式细节为 advisory） |
| `version`/`author`/`tags`/`homepage`/`repository` | [advisory] 生态常用 ecosystem-common | [advisory] 同左 | [advisory] 同左 | 注册表生态字段 |
| 正文预算 Body budget：`SKILL.md` ≤500 行 / 约 5000 估算 token | [advisory] 作者建议 author guidance | [advisory] 非宿主上限 not a host limit | [advisory] 同左 | W028 |
| frontmatter ≤128 行 Frontmatter length | [advisory] | [advisory] 同左 | [advisory] 同左 | W020 |
| 未知字段、结构、引用、安全扫描、打包上限 Unknown fields, structure, references, safety scan, pack limits | [advisory] pipefit 自有规则 pipefit's own rules | [advisory] 同左 | [advisory] 同左 | W022/W010/E011–E018/E030–E043/E070/E014 |

注 / Notes：

- 1024 出现两次且含义不同：spec 的 `description` 字段上限，与
  Codex 清单截断上限（host-doc）。1024 appears twice with
  different meanings: the spec field limit vs the Codex listing
  cap (host-doc).
- 1536 口径待核：describe 文档作 per-skill cap（清单由
  name+description 拼成），W035 按 description+when_to_use 计算；
  两说并列，不悄悄选一。1536 basis to verify: the describe docs
  say per-skill cap over a name+description listing; W035 sums
  description+when_to_use. Both are shown; neither is silently
  chosen.
- describe 为可见性模拟，不保证触发。describe simulates
  visibility; it does not guarantee triggering.
- 严重级别（E/W/I）是 pipefit 的执法口径，不等于来源分类：
  E011（秘密文件）、E013（符号链接）、E040（危险指令启发式）、
  E070（Windows 文件名）都是错误级，但都是 pipefit 自有规则。
  Severity is pipefit's enforcement choice, not a source
  classification.
- 宿主行为会随版本变化；[host-doc] 项以 2026-12 公开文档与
  注册表归属为准，发现过时请提 issue。Host behaviour changes
  between versions; [host-doc] rows reflect public docs as of
  2026-12 and registry attribution — file an issue if stale.

## 触发兼容性矩阵（骨架）/ Trigger compatibility matrix (skeleton)

上表是规则来源矩阵；本节是**行为**矩阵：同一批触发用例在不同
宿主/模型/语言下的结果。数据来自 `pipefit skill test --json`
（离线模拟，`sim: lexical/1`）与未来的真实宿主实测；两类行
分开标注，模拟行不冒充实测。格式与用例规范见
[skill-compat.md](skill-compat.md)。

The table above maps rule sources; this section maps
**behaviour**: the same trigger cases across hosts/models/
languages. Rows come from `pipefit skill test --json` (offline
simulation, `sim: lexical/1`) and, later, real host runs.
Simulated and measured rows are labelled separately.

| Skill | 宿主 Host | 模型 Model | 语言 Lang | 来源 Source | 用例 Cases | 通过 Passed | 模拟/实测率 Rate | 清单状态 Listing | 日期 Date |
|---|---|---|---|---|---:|---:|---:|---|---|
| csv-review（示例 example） | claude-code | — | zh+en | sim lexical/1 | 2 | 2 | 100% | visible | 2026-12-29 |
| csv-review（示例 example） | codex | — | zh+en | sim lexical/1 | 2 | 2 | 100% | visible | 2026-12-29 |
| image-compress（示例 example） | claude-code | — | zh+en | sim lexical/1 | 2 | 2 | 100% | visible | 2026-12-29 |
| image-compress（示例 example） | codex | — | zh+en | sim lexical/1 | 2 | 2 | 100% | visible | 2026-12-29 |
| _待填 to fill_ | claude-code | _模型版本_ | zh | host-run 实测 | — | — | — | — | — |
| _待填 to fill_ | codex | _模型版本_ | en | host-run 实测 | — | — | — | — | — |

填写方法 / How to fill:

1. 写用例 `skill-tests.yaml`（prompt / expect_skill / lang），
   跑 `pipefit skill test <dirs> --cases skill-tests.yaml --json`，
   把 `summary.per_skill` 每行抄进矩阵，来源标 `sim lexical/1`。
2. 真实宿主实测时记录宿主与模型版本、同一批用例的实际触发
   结果，来源标 `host-run`；与模拟行不一致处就是模拟器校准
   样本，如实保留。
3. 描述或宿主版本变化后重跑；`--baseline <上次报告>
   --fail-on-regression` 把下降变成 CI 失败。

1. Write cases, run `skill test --json`, copy each
   `summary.per_skill` row in, source `sim lexical/1`.
2. For real host runs, record host + model version and actual
   trigger outcomes on the same cases, source `host-run`;
   disagreements with simulated rows are calibration samples —
   keep them.
3. Re-run after description or host changes;
   `--baseline … --fail-on-regression` turns a drop into a CI
   failure.
