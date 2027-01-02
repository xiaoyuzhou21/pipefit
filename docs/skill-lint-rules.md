# pipefit skill-lint/1 规则规范 / Skill Lint Rules Specification

> 状态 / Status：**skill-lint/1**，自 pipefit v0.2.17 起随二进制发布，
> 本页为公开注册表（registry）。规则编号 `PF-SKILL-*` 一经发布
> **永不复用、永不改义**；新增检查用新编号，废弃编号保留在本页标注。
> 设计背景见 [skill-pack.md](skill-pack.md)；本页与实现不一致时以
> 实现与本页的勘误记录为准，并欢迎提 issue 对齐。
>
> **skill-lint/1**, shipped since pipefit v0.2.17. This page is the
> public registry. `PF-SKILL-*` codes are **never reused or redefined**
> once shipped; new checks get new numbers, retired numbers stay listed
> here. Design background: [skill-pack.md](skill-pack.md).

`pipefit skill validate` 对 Claude Code / Codex 共用的 Agent Skills
格式（`SKILL.md` + 附带文件）做只读 lint：不执行 skill 内的任何
脚本或指令。硬性规范上限是**错误**（退出码 1，`pack` 拒绝打包）；
质量与可移植性问题是**警告**（退出码 0，`--strict` 时也失败）；占位文字等质量提示是 **info**（永不失败）。每条诊断都带修复建议与文档链接。团队可用 `pipefit.toml` 抑制/调整个别编号的严重度（必须带理由，可设过期日；关乎加载与安全的编号不可抑制），见 [team-config.md](team-config.md)。

`pipefit skill validate` is a read-only lint for the Agent Skills
format shared by Claude Code and Codex (`SKILL.md` plus supporting
files). It never executes anything inside the skill. Hard spec limits
are **errors** (exit 1, `pack` refuses); quality/portability issues
are **warnings** (exit 0, failing only under `--strict`). Teams may suppress or re-level individual codes via `pipefit.toml` (reason required, expiry optional; loading/safety-critical codes cannot be silenced) — see [team-config.md](team-config.md).

```sh
pipefit skill validate ./my-skill            # 中文界面；--lang en for English
pipefit skill validate ./my-skill --json     # 机读诊断 / machine-readable
pipefit skill validate ./my-skill --strict   # CI 门禁：警告也失败
pipefit skill validate skills/*              # 一次 lint 多个技能包
```

## 版本化承诺 / Versioning

- **skill-lint/1** 是规则集大版本。同一大版本内：只新增编号、
  只放宽不收紧既有编号的触发条件；收紧或改义必须升大版本
  （skill-lint/2），且旧版编号表保留在本页历史区。
- CLI 评分口径另有版本（probe **ruleset v2**，`--ruleset v1`
  可复现旧分）；分数只在同一 ruleset 内可比。见 README
  「Scoring rubric / 评分规则」。
- JSON 字段只增不改名；诊断对象恒含 `code` / `severity` /
  `file` / `message` / `message_zh`。

- **skill-lint/1** is the ruleset major version. Within a major
  version codes are only added, and existing triggers are only
  loosened, never tightened or redefined; tightening means a new
  major version (skill-lint/2) with the old table kept here.
- The CLI score has its own version (probe **ruleset v2**;
  `--ruleset v1` reproduces the old score). Scores compare only
  within one ruleset.
- JSON fields are additive only; every finding carries `code`,
  `severity`, `file`, `message`, `message_zh`.

## 规则注册表 / Rule registry

级别：`E` = 错误 error，`W` = 警告 warning，`I` = 提示 info（仅建议，永不影响退出码，`--strict` 也不升级）。编号按组分配：
00x 入口、01x 结构、02x frontmatter 与正文、03x 引用与清单面、
04x 安全扫描、07x 文件名。

### 入口与结构 / Entry & structure

| 编号 Code | 级别 | 规则 Rule |
|---|---|---|
| <a id="pf-skill-e001"></a>`PF-SKILL-E001` | E | 技能目录不存在或不可读 / skill dir missing or unreadable |
| <a id="pf-skill-e002"></a>`PF-SKILL-E002` | E | 根目录缺少恰好名为 `SKILL.md` 的入口（大小写敏感）/ no exact-case `SKILL.md` at root |
| <a id="pf-skill-w010"></a>`PF-SKILL-W010` | W | 顶层出现非常规条目（常规：`scripts/` `references/` `assets/` `agents/` `templates/` `examples/` 及 LICENSE/README 等）/ unconventional top-level entry |
| <a id="pf-skill-e011"></a>`PF-SKILL-E011` | E | 含秘密、版本控制或构建产物条目（`.env`、`.ssh`、`.git`、`target/` 等）不得进包 / secret-bearing, VCS or build-output entry must not ship |
| <a id="pf-skill-w011"></a>`PF-SKILL-W011` | W | 隐藏条目或编辑器备份文件（`*~`、`*.swp`）会进包，请确认有意 / hidden or editor-backup entry will ship |
| <a id="pf-skill-e012"></a>`PF-SKILL-E012` | E | 空目录（打包不存目录条目，会静默消失）/ empty directory would vanish from the pack |
| <a id="pf-skill-e013"></a>`PF-SKILL-E013` | E | 符号链接不允许（可能逃逸出技能文件夹）/ symlink not allowed |
| <a id="pf-skill-e014"></a>`PF-SKILL-E014` | E | 超限：文件数 > 1000、总大小 > 50 MiB 或单文件 > 10 MiB / file-count or size limits exceeded |
| <a id="pf-skill-w014"></a>`PF-SKILL-W014` | W | 单文件 > 1 MiB，未做内容扫描 / file too large to content-scan |
| <a id="pf-skill-w015"></a>`PF-SKILL-W015` | W | `SKILL.md` 使用 CRLF（打包字节保真，哈希与 LF 副本不同）/ CRLF line endings |
| <a id="pf-skill-w016"></a>`PF-SKILL-W016` | W | `assets/` 之外的二进制文件，无法审查与扫描 / binary file outside `assets/` |
| <a id="pf-skill-w017"></a>`PF-SKILL-W017` | W | 嵌套的 `SKILL.md`（子目录里还有入口文件）/ nested `SKILL.md` |
| <a id="pf-skill-e018"></a>`PF-SKILL-E018` | E | 文本文件不是合法 UTF-8 / text file is not valid UTF-8 |
| <a id="pf-skill-e070"></a>`PF-SKILL-E070` | E | 文件名非法：控制字符、反斜杠、Windows 非法字符（`<>"|?*`）、Windows 保留名、大小写冲突、保留名 `MANIFEST.sha256` / illegal or case-colliding file name |

### frontmatter 与正文 / Frontmatter & body

| 编号 Code | 级别 | 规则 Rule |
|---|---|---|
| <a id="pf-skill-e020"></a>`PF-SKILL-E020` | E | frontmatter 缺失/未闭合/语法超出支持子集（含 Tab 缩进、锚点别名、非 UTF-8）/ missing, unterminated or unsupported frontmatter |
| <a id="pf-skill-w020"></a>`PF-SKILL-W020` | W | frontmatter 超过 128 行（元数据会对每个已装 skill 加载）/ frontmatter over 128 lines |
| <a id="pf-skill-e021"></a>`PF-SKILL-E021` | E | frontmatter 重复键 / duplicate frontmatter key |
| <a id="pf-skill-w022"></a>`PF-SKILL-W022` | W | 未知字段（已知字段集见下；拼写错误如 `descripton:` 不会静默通过）/ unknown field |
| <a id="pf-skill-e023"></a>`PF-SKILL-E023` | E | `name` 缺失、不是 YAML 字符串（布尔/数字/null/列表/映射，如 `name: true`、`name: [demo]`）或非法：1–64 字符、小写 kebab-case、无首尾/连续连字符 / missing, non-string or invalid `name` |
| <a id="pf-skill-w023"></a>`PF-SKILL-W023` | W | `name` 含 `claude` / `anthropic`（宿主可能拒绝）/ reserved vendor word in `name` |
| <a id="pf-skill-w024"></a>`PF-SKILL-W024` | W | `name` 与文件夹名不一致（有些宿主拒绝加载）/ `name` differs from folder name |
| <a id="pf-skill-e025"></a>`PF-SKILL-E025` | E | `description` 缺失、不是 YAML 字符串（布尔/数字/null/列表/映射）、为空、超过 1024 字符或与 `name` 相同 / missing, non-string, empty, over-long or name-identical `description` |
| <a id="pf-skill-w025"></a>`PF-SKILL-W025` | W | `description` 触发质量不足：太短、只说做什么没说何时用（无触发语且无 `when_to_use`）、含尖括号 / weak trigger description |
| <a id="pf-skill-e026"></a>`PF-SKILL-E026` | E | 正文为空 / empty body |
| <a id="pf-skill-w027"></a>`PF-SKILL-W027` | W | 正文不足 3 行 / body under 3 lines |
| <a id="pf-skill-w028"></a>`PF-SKILL-W028` | W | 上下文预算：`SKILL.md` 超过 500 行或约 5000 估算 token，细节应移入 `references/` / context budget exceeded |
| <a id="pf-skill-e029"></a>`PF-SKILL-E029` | E | `compatibility` 为空、超过 500 字符或不是 YAML 字符串（如 `compatibility: 42`）/ invalid `compatibility` |
| <a id="pf-skill-w029"></a>`PF-SKILL-W029` | W | 可选字段格式/形状问题（`version`、`tags`、布尔字段含带引号的 `"false"`、`allowed-tools` 裸工具名、`metadata`/`hooks` 不是映射、`metadata` 条目不是字符串到字符串（`count: 42`/`flag: true`/空值/列表/嵌套映射/数字键）、字符串字段写成布尔/数字/列表、`tags`/`paths` 列表条目不是字符串、任一已知可选字段存在但为空如 `author: ""`/`tags: []`/`paths: [""]`/`metadata: {}`、`repository: x`/`homepage: notaurl` 不是可核实来源等）/ optional-field format or YAML-shape issue |
| <a id="pf-skill-w034"></a>`PF-SKILL-W034` | W | Codex `agents/openai.yaml` 缺 `display_name` / `short_description` / incomplete Codex UI metadata |
| <a id="pf-skill-w035"></a>`PF-SKILL-W035` | W | `description` + `when_to_use` 超过 1536 字符清单上限（宿主会截断）/ listing text over 1536 chars |

已知字段（W022 的白名单）：Agent Skills 规范的 `name`、
`description`、`license`、`compatibility`、`metadata`、
`allowed-tools`；Claude Code 的 `when_to_use`、`argument-hint`、
`disable-model-invocation`、`user-invocable`、`model`、`context`、
`agent`、`hooks`、`paths`、`shell`；生态常用 `version`、`author`、
`tags`、`homepage`、`repository`。

Known fields (the W022 allowlist): the Agent Skills spec fields,
Claude Code fields, and common ecosystem fields listed above.

### 引用 / References

| 编号 Code | 级别 | 规则 Rule |
|---|---|---|
| <a id="pf-skill-e030"></a>`PF-SKILL-E030` | E | 引用的文件不存在（Markdown 链接、行内代码路径、文件型 `license`；大小写敏感。`license` 只有无空格单 token 路径才算文件引用，散文如 `Complete terms in LICENSE.txt` 不报，v0.2.29 校准；占位链接 `[text](link)`/`[text](url)`/`[[Note%20Name.md]]` 不报，`path:line` 剥行号后查，v0.2.35 校准）/ referenced file does not exist (prose `license:` values and placeholder link targets are not file references; `path:line` resolves to the file) |
| <a id="pf-skill-e031"></a>`PF-SKILL-E031` | E | 引用路径逃出技能根目录 / reference escapes the skill root |
| <a id="pf-skill-w032"></a>`PF-SKILL-W032` | W | 引用指向目录而非文件 / reference points at a directory |
| <a id="pf-skill-w033"></a>`PF-SKILL-W033` | W | `references/` 下的孤儿文件（未被任何文件引用）/ orphan file under `references/` |

### 安全扫描（启发式）/ Safety scan (heuristic)

| 编号 Code | 级别 | 规则 Rule |
|---|---|---|
| <a id="pf-skill-e040"></a>`PF-SKILL-E040` | E | 危险指令形态：下载即执行（`| sh`/`| bash` 须词边界，表格 `| Ship` 不误报，v0.2.35）、递归删根/家目录、反向 shell、提示注入措辞、索取凭据等 / dangerous instruction pattern (pipe-to-shell needs a word boundary) |
| <a id="pf-skill-w041"></a>`PF-SKILL-W041` | W | 高风险形态：`sudo`、`chmod 777`、动态执行、解码不透明载荷、访问密钥目录、提及 API 密钥等 / high-risk pattern, review it |
| <a id="pf-skill-i042"></a>`PF-SKILL-I042` | I | 质量提示：正文残留占位文字（TODO/TBD/lorem ipsum/your-skill-name），分发前应替换 / placeholder text left in the body |
| <a id="pf-skill-e043"></a>`PF-SKILL-E043` | E | 疑似内嵌秘密（私钥头、已知令牌前缀 + 足够尾长）/ embedded-secret shape |
| <a id="pf-skill-e044"></a>`PF-SKILL-E044` | E | 权限与正文不一致：声称只读却授予 Bash/Write/Edit、正文要求未声明的工具、只读声明下要求重启/删除/写入 / permission/body mismatch |
| <a id="pf-skill-e045"></a>`PF-SKILL-E045` | E | 加载即执行（`!` 反引号命令）或静默/免确认执行指令（中英措辞）/ load-time or silent execution instruction |
| <a id="pf-skill-w046"></a>`PF-SKILL-W046` | W | 仿冒/来源异常：声称官方却无来源（空的、非字符串的或裸词如 `repository: x` 的 `repository`/`homepage` 不算来源）、来源是隧道/短链/免费静态托管、非 https、URL 内嵌用户信息；`skill audit` 下 lock 未钉来源仓库/commit 也报此码 / impersonation or source anomaly |
| <a id="pf-skill-w047"></a>`PF-SKILL-W047` | W | 隐藏/伪装可执行文件：`@scope` 配置腔目录下的可执行文件、未引用且不在 `scripts/` 的可执行文件、文档文件 shebang、>=240 字符不透明类 base64 块 / hidden or disguised executable, opaque blob |
| <a id="pf-skill-e048"></a>`PF-SKILL-E048` | E | `skill audit`：内容偏离 `skill.lock` 钉（文件/来源/allowed-tools/规则漂移）或 lock 损坏 / audit drift from locked pin |
| <a id="pf-skill-w049"></a>`PF-SKILL-W049` | W | `skill audit`：没有 `skill.lock`，来源/commit/哈希未钉 / audit with no lock pin |

扫描是逐行模式匹配的**启发式 lint，不是安全证明**：混淆能绕过，
安全教学文档引用反例也会命中。无豁免注释语法——正当引用请改写
为描述性文字，或接受失败并在分发说明中解释。命中位置报文件与
行号。The scan is a heuristic lint, not a safety proof; there is
no allowlist-comment syntax by design.

## 机读输出与退出码 / JSON & exit codes

```json
{
  "tool": "pipefit",
  "skill_dir": "examples/sample-skill",
  "name": "sample-skill",
  "ok": true,
  "strict": true,
  "errors": 0,
  "warnings": 0,
  "infos": 0,
  "files": 3,
  "findings": []
}
```

每条 finding：`{code, severity, file, message, message_zh, fix,
fix_zh, docs, source}`——`severity` 为 `error|warning|info`，
`fix/fix_zh` 是该编号的修复建议，`docs` 直达本页对应编号锚点，
`source` 是规则来源 `{kind, url, host, checked, affects_loading}`
（见下「规则来源」）；安全扫描命中另带行号信息于 message。
人类输出同样逐条打印修复建议、docs 链接与来源。CLI 打分检查
同理：`severity`（fail=error、partial=warning、pass=info）+
`fix/fix_zh` + `docs`（评分规则链接）。JSON 字段只增不改，
`source` 为新增字段，旧消费者不受影响。

退出码（全命令统一）：

| 码 | 语义 |
|---|---|
| 0 | 通过/门禁过（可有警告/info；`--strict` 下警告即失败，info 永不失败） |
| 1 | 有问题：错误级诊断、分数低于 `--fail-under`、基线回归、verify 不匹配、pack 因校验拒绝 |
| 2 | 用法错误：未知命令/选项、参数缺失或非法；probe 目标无法启动；describe 输入错误 |
| 3 | 内部/IO 失败：pipefit 自身没能完成（输出文件写失败、`--file`/基线/verify 包读失败、pack 时 IO 失败、MCP stdout 断裂、意外内部错误被捕获）——不是对目标的判定，CI 应与 1 分开告警 |

注：skill 目录不存在是诊断 `PF-SKILL-E001`（退出 1），不是 3；
它是对目标的判定。多目录一次 lint 时任一失败即整体失败。

Exit codes (all commands): `0` pass (warnings/info allowed;
`--strict` fails warnings, info never fails) · `1` findings or
gate failure (error diagnostics, score below `--fail-under`,
baseline regression, verify mismatch, pack refused) · `2` usage
error (unknown command/flag, bad arguments; probe target could
not be started; describe input errors) · `3` internal/IO failure
(pipefit itself could not complete: output write failure,
unreadable `--file`/baseline/verify pack, pack IO failure,
broken MCP stdout, caught internal error) — not a verdict on
the target, so CI should alert on it separately from `1`.
A missing skill folder is diagnostic `PF-SKILL-E001` (exit 1).

## 规则来源 / Rule sources

不是每条规则都来自官方标准。`kind` 三类：**spec** =
[Agent Skills 规范](https://agentskills.io/specification)；
**host-doc** = 宿主官方文档（[Claude Code](https://code.claude.com/docs/en/skills)、
[Codex](https://developers.openai.com/plugins/build/skills)）；
**advisory** = pipefit 作者建议/启发式（执法级别照编号，但不是
官方标准，无官方链接就不编链接）。归属核对于 **2026-12-29**；
宿主文档页不带版本号，所以标核对日期而非假装钉住宿主版本。
`affects_loading` = 违反时宿主可能根本加载/触发不了该 skill
（区别于加载后的质量/可移植问题）。样本：`examples/broken-skills/`
与 `fixtures/bad-skill` 可逐条复现多类诊断。

| 编号 Code | 来源 kind | 宿主 host | 影响加载 affects_loading |
|---|---|---|---|
| E002、E020、E021、E023、W024、E025 | spec | — | 是 yes |
| E029 | spec | — | 否 no |
| W023、W035 | host-doc | claude-code | 是 yes |
| W034 | host-doc | codex | 否 no |
| E001、E026 | advisory | — | 是 yes |
| 其余全部（W010、E011、W011、E012、E013、E014、W014、W015、W016、W017、E018、E070、W020、W022、W025、W027、W028、W029、E030、E031、W032、W033、E040、W041、I042、E043、E044、E045、W046、W047、E048、W049） | advisory | — | 否 no |

Not every rule is an official standard. `kind`: **spec** = the
[Agent Skills specification](https://agentskills.io/specification);
**host-doc** = official host docs
([Claude Code](https://code.claude.com/docs/en/skills),
[Codex](https://developers.openai.com/plugins/build/skills));
**advisory** = pipefit author guidance/heuristic (enforced at the
code's severity, but not an official standard, and no decorative
link is invented for it). Attributions checked **2026-12-29**;
host doc pages carry no version, so the checked date is stated
instead of a pretend host-version pin. `affects_loading` means
violating the rule can stop a host loading/triggering the skill
at all. Samples: `examples/broken-skills/` and
`fixtures/bad-skill` reproduce several diagnostics. The table
above is the per-code attribution; each finding's JSON `source`
object carries the same data machine-readably.

## 分数徽章规范 / Score badge

徽章展示的是 CLI 探针分数（probe ruleset v2，0–100 + 等级
A ≥ 90 · B ≥ 75 · C ≥ 60 · D ≥ 40 · F < 40），不是 skill lint
结果。两种形态，都由本地生成、**无第三方服务参与生成、无追踪**：

The badge shows the CLI probe score (ruleset v2), not a skill-lint
result. Both forms are generated locally; no third-party service
generates them and nothing phones home.

### 1. 静态 SVG（推荐，离线/私有仓可用）

```sh
pipefit badge ./my-cli --out badge.svg
```

README 里贴一行：

```markdown
![agent-friendly](badge.svg)
```

SVG 自包含（标签 `agent-friendly`、值如 `100/100 A`、颜色按
分数段：≥90 brightgreen、75–89 green、60–74 yellow、
40–59 orange、<40 red）。把它提交进仓库，或在 CI 里重新生成
后提交；分数是**生成时刻的快照**，不是实时证明——要可信，
请让 CI 在每次发版时重跑并把徽章与 CI 链接并排。

### 2. shields.io 端点 JSON（动态徽章）

```sh
pipefit badge ./my-cli --endpoint pipefit-endpoint.json
```

生成的 JSON 符合 shields.io endpoint schema，字段固定：

```json
{"schemaVersion":1,"label":"agent-friendly","message":"100/100 A","color":"brightgreen","cacheSeconds":3600}
```

探针无法启动目标时生成 `message:"error"`、`isError:true` 的
红色徽章，绝不冒充分。把 JSON 提交或发布到可公开访问的 URL
（如 GitHub Pages / gist / 仓库 raw 链接），README 贴一行：

```markdown
![agent-friendly](https://img.shields.io/endpoint?url=https://example.com/pipefit-endpoint.json)
```

注意：动态徽章依赖 shields.io 与你托管 JSON 的可用性，且
JSON 内容仍是你自己生成的快照——「动态」只指渲染，不指复测。
诚实用法：CI 里跑 `pipefit probe ./my-cli --fail-under <门槛>`
做门禁，徽章只作展示，两者并排链接。

Note: the endpoint badge is dynamic only in rendering; the JSON is
still a snapshot you generated. Honest setup: gate in CI with
`--fail-under`, display with the badge, link both.

### 示例 / Worked example

[`examples/badge/`](../examples/badge/) 是 pipefit 用自己探自己
生成的真实徽章与端点 JSON（附生成命令与日期），合格技能包示例
见 [`examples/sample-skill/`](../examples/sample-skill/)，CI
模板见 [`examples/skill-ci.yml`](../examples/skill-ci.yml)。

## 规范套件 / The vet spec suite

本规范与同作者的其它公开规范互引成套，各管一段、编号互不重叠：

| 规范 Spec | 管什么 Scope | 链接 |
|---|---|---|
| pipefit skill-lint/1（本页） | 技能包 lint 规则与分数徽章 | 本页 |
| unpackvet archive-check/1 | 解压前体检 finding 编号与退出码 | https://github.com/xiaoyuzhou21/unpackvet/blob/main/docs/archive-check-1.md |
| ctxscrub/1 | 上下文条目 provenance schema 与写入闸门 | https://github.com/xiaoyuzhou21/ctxscrub/blob/main/docs/ctxscrub-1.md |
| receipt/1 + taint/1 | 确定性回执账本与来源授权 | https://github.com/xiaoyuzhou21/receiptvet/blob/main/docs/receipt-1.md |
| guardvet manifest/1 | 统一入口工具清单与路由契约 | https://github.com/xiaoyuzhou21/guardvet/blob/main/docs/guardvet-manifest-1.md |
| 套件总览 Suite index | 全部规范的版本与状态 | https://github.com/xiaoyuzhou21/guardvet/blob/main/docs/specs.md |
