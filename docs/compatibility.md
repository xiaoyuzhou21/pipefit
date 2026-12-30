# 兼容矩阵 / Compatibility matrix

pipefit 检查 Claude Code 与 Codex 共用的 Agent Skills 格式
（`SKILL.md` + 附带文件）。但不是每条规则都来自官方标准：本页
逐项标注来源，避免把作者经验误认为规范。

pipefit lints the Agent Skills format shared by Claude Code and
Codex. Not every rule is an official standard, though — this page
tags each item's source so author guidance is never mistaken for
spec.

来源标注 / Source tags：**[spec]** [Agent Skills 规范](https://agentskills.io/specification)
· **[host-doc]** 宿主官方文档（[Claude Code skills](https://code.claude.com/docs/en/skills)、
[Codex build skills](https://developers.openai.com/plugins/build/skills)）·
**[advisory]** pipefit 作者建议/启发式，非官方标准 · **—**
仓内无证据，不作断言。归属核对于 2026-12-29；宿主文档页不带
版本号，所以只标核对日期、不假装钉住宿主版本。每条
`PF-SKILL-*` 规则的来源类型/链接/宿主/核对日期/是否影响加载
随诊断输出（JSON 的 `source` 对象、人类输出的「来源」行），
逐条表见 [skill-lint-rules.md](skill-lint-rules.md)「规则来源」。

[spec] = the [Agent Skills specification](https://agentskills.io/specification)
· [host-doc] = official host docs ([Claude Code skills](https://code.claude.com/docs/en/skills),
[Codex build skills](https://developers.openai.com/plugins/build/skills))
· [advisory] = pipefit author guidance/heuristic, not an official
standard · — = no evidence in this repo; no claim made.
Attributions checked 2026-12-29; host doc pages carry no version,
so the checked date is stated instead of a pretend host-version
pin. Every `PF-SKILL-*` finding carries its source (kind / URL /
host / checked date / affects-loading) in JSON (`source`) and
human output; the per-rule table is in
[skill-lint-rules.md](skill-lint-rules.md).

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
2. 真实宿主实测按下方 `pipefit-host-run/1` 格式逐条记录，
   用 `--host-run` 与模拟对比，来源标 `host-run`；偏差行就是
   模拟器校准样本，如实保留，不挑、不合并。
3. 描述或宿主版本变化后重跑；`--baseline <上次报告>
   --fail-on-regression` 把下降变成 CI 失败。

1. Write cases, run `skill test --json`, copy each
   `summary.per_skill` row in, source `sim lexical/1`.
2. Record real host runs one record at a time in the
   `pipefit-host-run/1` format below and compare with
   `--host-run`, source `host-run`; deviation rows are
   simulator calibration samples — keep them, never
   cherry-pick or merge.
3. Re-run after description or host changes;
   `--baseline … --fail-on-regression` turns a drop into a CI
   failure.

### 真实宿主记录格式 / Host-run record format (`pipefit-host-run/1`)

一条记录 = 一次真实运行：某人在真实宿主里原样发送某条用例
prompt，观察实际触发了哪个 skill。pipefit 自己不产生这类
数据，只解析并与模拟对比；缺字段的记录直接报错，不会混进
偏差数据冒充实测。模板与采集规程：
[examples/skill-compat/host-run.template.yaml](../examples/skill-compat/host-run.template.yaml)。

One record = one real run: someone sent a case prompt verbatim
in a real host and observed which skill actually triggered.
pipefit never produces this data itself; it only parses it and
compares against the simulation. A record missing a required
field is an error, never silently admitted as measurement.
Template + collection protocol:
[examples/skill-compat/host-run.template.yaml](../examples/skill-compat/host-run.template.yaml).

| 字段 Field | 必填 Required | 含义 Meaning |
|---|---|---|
| `case` | 是 yes | 用例 id（与 `skill-tests.yaml` 对应）case id |
| `host` | 是 yes | `claude-code` \| `codex`（一次运行一个宿主，`both` 报错）one host per run |
| `host_version` | 是 yes | 宿主版本（`--version` 输出）host version |
| `model` | 是 yes | 会话显示的模型标识 model id shown by the session |
| `model_version` | 否 optional | 宿主单独显示的模型版本/构建 model version if shown separately |
| `date` | 是 yes | 观测日期 `YYYY-MM-DD`（真实日历日期）observation date |
| `prompt` | 否 optional | 原样发送的 prompt；与用例不一致时报告标 `prompt_matches: false` prompt verbatim as sent |
| `expect_skill` | 否 optional | 运行当时记录的期望 skill；裸 `none` = 期望不触发，带引号 `"none"` = 名为 none 的 skill（空值报错）expected skill at run time; bare `none` = expect no trigger, quoted `"none"` is a skill literally named none; empty is an error |
| `actual_skill` | 是 yes | 实际触发的 skill；裸 `none` = 没触发，带引号 `"none"` = 名为 none 的 skill 触发了（空值是未填占位、报错，不等于 `none`）skill that really triggered; bare `none` = nothing triggered, quoted `"none"` is a skill literally named none; empty is an unfilled placeholder and an error, never `none` |
| `tool_calls` | 否 optional | 实际调用的工具，如 `[Read, Bash]`；`[]` = 没调用；含逗号/括号/` #` 的工具名写带引号项 `["a,b"]`，逐项原样回读 tools actually called; quote items containing commas/brackets/` #` (`["a,b"]`) and they read back item-for-item |
| `outcome_matches_expected` | 否 optional | 结果是否符合预期 `true`/`false` outcome matched expectation |
| `lang` | 否 optional | 用例语言 case language |
| `note` | 否 optional | 安装方式/会话条件 install/session conditions |

同一格式也可 JSON 导入（`{"format":"pipefit-host-run/1","runs":[...]}`
或裸数组；`tool_calls` 为字符串数组，`actual_skill`/`expect_skill`
可为 `null`（字符串 `"none"` 是字面 skill 名，只有 `null` 表示无 skill），`outcome_matches_expected` 为布尔）——两种编码走
同一套字段校验，JSON 不是绕过必填检查的后门。生成填空骨架：
`pipefit skill test <dirs> --cases skill-tests.yaml --record host-run.yaml`
（按用例×宿主预填 prompt/期望，观测字段留占位；未填占位会被
解析器拒绝，模板冒充不了实测；文件已存在时拒绝覆盖）。偏差
报告 JSON 每行带齐上述字段，可直接抄成兼容矩阵的 host-run 行。

The same records import as JSON (`{"format":"pipefit-host-run/1",
"runs":[...]}` or a bare array; `tool_calls` a string array,
`actual_skill`/`expect_skill` nullable (the string `"none"` is a literal skill name; only `null` means no skill),
`outcome_matches_expected` boolean) through identical field
validation. `skill test --record host-run.yaml` writes a fill-in
skeleton from the cases (prompt/expectation prefilled, observation
fields placeholdered and rejected until filled; refuses to
overwrite). Deviation JSON rows carry every field above, ready to
copy into the matrix as host-run rows.

```sh
pipefit skill test <dirs> --cases skill-tests.yaml \
  --host-run host-run.yaml            # 人类可读偏差报告
pipefit skill test <dirs> --cases skill-tests.yaml \
  --host-run host-run.yaml --json     # JSON 的 host_run 对象
# CI 门禁：任一偏差即失败（默认偏差只报告、不失败）
pipefit skill test <dirs> --cases skill-tests.yaml \
  --host-run host-run.yaml --fail-on-deviation
```

### 偏差分类 / Deviation classes

偏差是「模拟预测 vs 宿主实测」；宿主是否做对期望的事另记
`host_pass`，两者不混。记录里本次模拟没有的（用例， 宿主）
组合标 `unmatched` 保留报告，不静默丢弃。

Deviation is sim-predicted vs host-actual; whether the host did
the expected thing is recorded separately as `host_pass`.
Records whose (case, host) pair is absent from the current
simulation are reported as `unmatched`, never dropped.

| 分类 Class | 模拟预测 Sim predicted | 宿主实测 Host actual | 校准含义 Calibration reading |
|---|---|---|---|
| `agree` | 与实测相同 same as actual | — | 模拟在此用例可信 sim trustworthy here |
| `sim-overpredict` | 触发某 skill a skill | `none` | 词重叠够了但宿主没选：描述可能太泛/缺触发语境 overlap sufficed, host declined |
| `sim-underpredict` | `none` | 触发某 skill a skill | 宿主靠语义触发、词面没对上：模拟低估 semantic trigger the lexicon missed |
| `wrong-skill` | skill A | skill B | 两个描述在词面/语义上互相抢：查描述区分度 descriptions compete |

采集规程要点（全文见模板文件）：skill 装进真实宿主、开新
会话、prompt 原样发送不加提示、不重试到触发为止、一次运行
一条记录、重复运行写多条。没有真实运行证据时矩阵的
host-run 行保持「待填」——本页 sim 行是 2026-12-29 用示例
用例实跑模拟的结果（10/10），host-run 行目前无实测数据，
不编造。

Collection protocol in brief (full text in the template):
install into the real host, fresh session, prompt verbatim with
no hints, no retry-until-it-triggers, one record per run,
repeat runs as repeat records. Without real run evidence the
host-run rows stay "to fill" — the sim rows above are an actual
2026-12-29 simulation run over the example cases (10/10); the
host-run rows currently have no measured data, and none is
invented.
