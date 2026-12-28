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
质量与可移植性问题是**警告**（退出码 0，`--strict` 时也失败）。

`pipefit skill validate` is a read-only lint for the Agent Skills
format shared by Claude Code and Codex (`SKILL.md` plus supporting
files). It never executes anything inside the skill. Hard spec limits
are **errors** (exit 1, `pack` refuses); quality/portability issues
are **warnings** (exit 0, failing only under `--strict`).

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

级别：`E` = 错误 error，`W` = 警告 warning。编号按组分配：
00x 入口、01x 结构、02x frontmatter 与正文、03x 引用与清单面、
04x 安全扫描、07x 文件名。

### 入口与结构 / Entry & structure

| 编号 Code | 级别 | 规则 Rule |
|---|---|---|
| `PF-SKILL-E001` | E | 技能目录不存在或不可读 / skill dir missing or unreadable |
| `PF-SKILL-E002` | E | 根目录缺少恰好名为 `SKILL.md` 的入口（大小写敏感）/ no exact-case `SKILL.md` at root |
| `PF-SKILL-W010` | W | 顶层出现非常规条目（常规：`scripts/` `references/` `assets/` `agents/` `templates/` `examples/` 及 LICENSE/README 等）/ unconventional top-level entry |
| `PF-SKILL-E011` | E | 含秘密、版本控制或构建产物条目（`.env`、`.ssh`、`.git`、`target/` 等）不得进包 / secret-bearing, VCS or build-output entry must not ship |
| `PF-SKILL-W011` | W | 隐藏条目或编辑器备份文件（`*~`、`*.swp`）会进包，请确认有意 / hidden or editor-backup entry will ship |
| `PF-SKILL-E012` | E | 空目录（打包不存目录条目，会静默消失）/ empty directory would vanish from the pack |
| `PF-SKILL-E013` | E | 符号链接不允许（可能逃逸出技能文件夹）/ symlink not allowed |
| `PF-SKILL-E014` | E | 超限：文件数 > 1000、总大小 > 50 MiB 或单文件 > 10 MiB / file-count or size limits exceeded |
| `PF-SKILL-W014` | W | 单文件 > 1 MiB，未做内容扫描 / file too large to content-scan |
| `PF-SKILL-W015` | W | `SKILL.md` 使用 CRLF（打包字节保真，哈希与 LF 副本不同）/ CRLF line endings |
| `PF-SKILL-W016` | W | `assets/` 之外的二进制文件，无法审查与扫描 / binary file outside `assets/` |
| `PF-SKILL-W017` | W | 嵌套的 `SKILL.md`（子目录里还有入口文件）/ nested `SKILL.md` |
| `PF-SKILL-E018` | E | 文本文件不是合法 UTF-8 / text file is not valid UTF-8 |
| `PF-SKILL-E070` | E | 文件名非法：控制字符、反斜杠、Windows 保留名、大小写冲突、保留名 `MANIFEST.sha256` / illegal or case-colliding file name |

### frontmatter 与正文 / Frontmatter & body

| 编号 Code | 级别 | 规则 Rule |
|---|---|---|
| `PF-SKILL-E020` | E | frontmatter 缺失/未闭合/语法超出支持子集（含 Tab 缩进、锚点别名、非 UTF-8）/ missing, unterminated or unsupported frontmatter |
| `PF-SKILL-W020` | W | frontmatter 超过 128 行（元数据会对每个已装 skill 加载）/ frontmatter over 128 lines |
| `PF-SKILL-E021` | E | frontmatter 重复键 / duplicate frontmatter key |
| `PF-SKILL-W022` | W | 未知字段（已知字段集见下；拼写错误如 `descripton:` 不会静默通过）/ unknown field |
| `PF-SKILL-E023` | E | `name` 缺失或非法：1–64 字符、小写 kebab-case、无首尾/连续连字符 / missing or invalid `name` |
| `PF-SKILL-W023` | W | `name` 含 `claude` / `anthropic`（宿主可能拒绝）/ reserved vendor word in `name` |
| `PF-SKILL-W024` | W | `name` 与文件夹名不一致（有些宿主拒绝加载）/ `name` differs from folder name |
| `PF-SKILL-E025` | E | `description` 缺失、为空、超过 1024 字符或与 `name` 相同 / missing, empty, over-long or name-identical `description` |
| `PF-SKILL-W025` | W | `description` 触发质量不足：太短、只说做什么没说何时用（无触发语且无 `when_to_use`）、含尖括号 / weak trigger description |
| `PF-SKILL-E026` | E | 正文为空 / empty body |
| `PF-SKILL-W027` | W | 正文不足 3 行 / body under 3 lines |
| `PF-SKILL-W028` | W | 上下文预算：`SKILL.md` 超过 500 行或约 5000 估算 token，细节应移入 `references/` / context budget exceeded |
| `PF-SKILL-E029` | E | `compatibility` 为空或超过 500 字符 / invalid `compatibility` |
| `PF-SKILL-W029` | W | 可选字段格式问题（`version`、`tags`、布尔字段、`allowed-tools` 裸工具名、`metadata` 为空等）/ optional-field format issue |
| `PF-SKILL-W034` | W | Codex `agents/openai.yaml` 缺 `display_name` / `short_description` / incomplete Codex UI metadata |
| `PF-SKILL-W035` | W | `description` + `when_to_use` 超过 1536 字符清单上限（宿主会截断）/ listing text over 1536 chars |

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
| `PF-SKILL-E030` | E | 引用的文件不存在（Markdown 链接、行内代码路径、文件型 `license`；大小写敏感）/ referenced file does not exist |
| `PF-SKILL-E031` | E | 引用路径逃出技能根目录 / reference escapes the skill root |
| `PF-SKILL-W032` | W | 引用指向目录而非文件 / reference points at a directory |
| `PF-SKILL-W033` | W | `references/` 下的孤儿文件（未被任何文件引用）/ orphan file under `references/` |

### 安全扫描（启发式）/ Safety scan (heuristic)

| 编号 Code | 级别 | 规则 Rule |
|---|---|---|
| `PF-SKILL-E040` | E | 危险指令形态：下载即执行、递归删根/家目录、反向 shell、提示注入措辞、索取凭据等 / dangerous instruction pattern |
| `PF-SKILL-W041` | W | 高风险形态：`sudo`、`chmod 777`、动态执行、解码不透明载荷、访问密钥目录、提及 API 密钥等 / high-risk pattern, review it |
| `PF-SKILL-E043` | E | 疑似内嵌秘密（私钥头、已知令牌前缀 + 足够尾长）/ embedded-secret shape |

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
  "files": 3,
  "findings": []
}
```

每条 finding：`{code, severity, file, message, message_zh}`，
安全扫描命中另带行号信息于 message。退出码：`0` 通过（可有
警告；`--strict` 下警告即失败）· `1` 有错误级诊断 · `2` 用法错误。
多目录一次 lint 时任一失败即整体失败，逐个输出报告。

Exit codes: `0` pass (warnings allowed unless `--strict`) ·
`1` error-level findings · `2` usage error.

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
| vetkit manifest/1 | 统一入口工具清单与路由契约 | https://github.com/xiaoyuzhou21/vetkit/blob/main/docs/vetkit-manifest-1.md |
| 套件总览 Suite index | 全部规范的版本与状态 | https://github.com/xiaoyuzhou21/vetkit/blob/main/docs/specs.md |
