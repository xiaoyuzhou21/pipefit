🌐 **语言 / Language: 简体中文 | [English](README.md)**

# pipefit

**Claude Code / Codex 技能包的 lint 工具：技能静默不触发前先体检。**

pipefit 是面向 Claude Code skills 与 Codex skills（Agent Skills）的 SKILL.md 校验器：frontmatter、触发描述、引用文件、危险指令、上下文预算一并检查，还能确定性打包/验包；另外也能给任意 CLI 打 agent 友好分。

[![CI](https://img.shields.io/github/actions/workflow/status/xiaoyuzhou21/pipefit/ci.yml?branch=main&label=CI)](https://github.com/xiaoyuzhou21/pipefit/actions)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Release](https://img.shields.io/github/v/release/xiaoyuzhou21/pipefit)](https://github.com/xiaoyuzhou21/pipefit/releases)
[![pipefit score](https://img.shields.io/badge/pipefit-self--checked-brightgreen.svg)](#徽章)
[![GitHub Marketplace](https://img.shields.io/badge/GitHub%20Marketplace-pipefit-blue?logo=github)](https://github.com/marketplace/actions/pipefit-is-your-cli-agent-friendly)
[![xiaoyuzhou21/pipefit MCP server](https://glama.ai/mcp/servers/xiaoyuzhou21/pipefit/badges/score.svg)](https://glama.ai/mcp/servers/xiaoyuzhou21/pipefit)
[![Indexed on TensorBlock MCP Index](https://mcp-index.tensorblock.co/v1/servers/github-xiaoyuzhou21-pipefit-59014cfd/badge.svg)](https://www.tensorblock.co/mcp/servers/github-xiaoyuzhou21-pipefit-59014cfd)

**16 项检查 · 100 分 · 约 634 KiB · 零依赖。** 安装：下载 [Release 二进制](https://github.com/xiaoyuzhou21/pipefit/releases)（Linux/macOS/Windows），或 `git clone https://github.com/xiaoyuzhou21/pipefit && cd pipefit && cargo install --path .`

技能不触发比没技能更糟：frontmatter 写坏、description 没有触发语、引用文件不存在、SKILL.md 太长吃光上下文预算——宿主都是静默失效。`pipefit skill validate ./my-skill` 按 Agent Skills 规范体检 Claude Code / Codex 技能文件夹，诊断带稳定代码（`PF-SKILL-*`），再用 `pack`/`verify` 按哈希确定性分享；GitHub Action 的 `skill-dir` 输入可放进 CI 每次变更自动 lint。

装了技能/MCP 却不触发？`pipefit describe check` 离线模拟 Claude Code / Codex 实际看到的技能清单：哪些描述被截断、只剩名字、被省略，触发词掉到哪，以及 MCP 工具定义每轮烧多少 token（原 descfit 已并入 pipefit）。第二能力：`pipefit <命令>` 给任意 CLI 打 agent 友好分（16 项检查、100 分），安全探测并给出确切修法。

pipefit 是零外部依赖的单二进制——strip 后的 Linux x86_64 release
二进制约 634 KiB（本地 release 构建 649,024 字节，2026-12-28 实测；构建随工具链略有差异）。

分数低不代表工具不好，只代表它「先为人类设计」——这完全没问题。
pipefit 只是把面向自动化的那一面变得可见、可测、好改进。

## 桌面 App（不用命令行，直接安装）

把 CLI 程序文件拖进窗口（或输入命令名如 `git`），就能看到 0-100 分的 Agent 友好度体检报告：每项检查的中文说明、丢分原因和可直接抄的修法。拖 Skill 文件夹进来则校验 SKILL.md 包。

**[⬇️ 下载桌面 App（v0.2.32，与命令行版同页）](https://github.com/xiaoyuzhou21/pipefit/releases/tag/v0.2.32)**：macOS `.dmg` / Windows `setup.exe` / Linux `.deb`（另有免安装 AppImage），双击安装即可，不用解压 tar.gz。未签名（没买证书）：macOS 首次右键点 App → 打开；Windows 点「更多信息 → 仍要运行」。Intel Mac 暂未覆盖。说明见 [app/README.md](app/README.md)。

## 安装（一键 / 让 AI 装 / 手动）

macOS / Linux 一行搞定（自动识别系统、校验 SHA256、装到 `~/.local/bin`，不用 sudo）：

```sh
curl -fsSL https://raw.githubusercontent.com/xiaoyuzhou21/pipefit/main/install.sh | sh
```

Windows PowerShell：

```powershell
irm https://raw.githubusercontent.com/xiaoyuzhou21/pipefit/main/install.ps1 | iex
```

> 不放心 `curl | sh` 很正常：脚本很短，先打开 [install.sh](install.sh) 看完再跑，或者到 [Releases](https://github.com/xiaoyuzhou21/pipefit/releases) 手动下载对应系统的包并核对 `SHA256SUMS.txt`。装好后运行 `pipefit --version` 验证。

**让 AI 帮你装**——把这一句话复制给你的 AI agent：

> 请帮我安装 pipefit：从 https://github.com/xiaoyuzhou21/pipefit 的最新 Release 下载适合我系统的版本，校验 SHA256，装到 PATH 并运行 `pipefit --version` 验证，装好告诉我怎么用（一句话：体检 Claude Code / Codex 技能包：`pipefit skill validate ./my-skill`）。

有 Rust 工具链也可以从 [crates.io](https://crates.io/crates/pipefit) 装：`cargo install pipefit`

## 快速开始

从 [v0.2.32 Release](https://github.com/xiaoyuzhou21/pipefit/releases/tag/v0.2.32)
下载对应平台的预构建二进制，先用 Release 里的 `SHA256SUMS.txt` 校验
（`sha256sum -c SHA256SUMS.txt`，macOS 用 `shasum -a 256 -c SHA256SUMS.txt`），
解压后把 `pipefit`（Windows 为 `pipefit.exe`）放进 `PATH`：

| 平台 | 资产 |
|---|---|
| Linux x86_64 | `pipefit-v0.2.32-x86_64-unknown-linux-gnu.tar.gz` |
| Linux arm64 | `pipefit-v0.2.32-aarch64-unknown-linux-gnu.tar.gz` |
| macOS Apple Silicon（arm64） | `pipefit-v0.2.32-aarch64-apple-darwin.tar.gz` |
| macOS Intel（x86_64） | `pipefit-v0.2.32-x86_64-apple-darwin.tar.gz` |
| Windows x86_64 | `pipefit-v0.2.32-x86_64-pc-windows-msvc.zip` |

**从源码构建**（任何有 Rust 工具链的平台）：

```sh
git clone https://github.com/xiaoyuzhou21/pipefit
cd pipefit
cargo install --path .
```

pipefit 也已发布到 [crates.io](https://crates.io/crates/pipefit)，
`cargo install pipefit` 同样可用。

探测 `PATH` 上的任意 CLI（也可以直接给二进制路径）：

```sh
pipefit probe git
pipefit probe ./target/release/my-tool
```

输出示例（节选自本地真实运行 `pipefit probe git`）：

```text
pipefit probe: git  ->  70/100  (grade C, ruleset v2; v1 score 84)

[PASS]  12/12  Help is available (--help exits 0 with real content)
       `git --help` exit=Some(0), 2126 bytes of output
[PART]   3/4   Help documents usage, options and examples
       usage section: true, options listed: true, examples: false
       fix: Include a Usage line, an options list and at least one example in --help.
[FAIL]   0/12  Structured output is offered (--json or equivalent, per --help)
       no --json / structured output mentioned in --help
       fix: Add --json (or --output json) so agents parse data, not prose.
...
```

一次测多个出排行榜、与上次对比、或拿可复制的修复片段。
界面默认跟随语言环境（`LC_ALL` > `LC_MESSAGES` > `LANG`，含 `zh`
即中文帮助/报告/错误），任意位置的 `--lang zh|en` 可覆盖；
JSON 字段名始终保持英文：

```sh
pipefit probe git curl ls jq          # 排行榜
pipefit probe ./my-cli --baseline last.json --fail-on-regression
pipefit probe ./my-cli --fix --lang zh
```

## 评分规则

满分 100，共十六条检查（评分口径 v2，v0.2.0 起）。每条规则都只靠安全探测判定（见[安全边界与信任](#安全边界与信任)），
pipefit 绝不运行被测工具的真实子命令。规则是启发式的——每条结论都附
判定依据，你可以自己判断是否认同。

| ID | 规则 | 分值 | 判定方式 |
|----|------|-----:|----------|
| `help` | `--help` 可用：以 0 退出且有真实内容 | 12 | 运行 `--help`（回退 `-h`）；有内容但退出非 0 给部分分 |
| `help-quality` | 帮助写清用法、选项与示例 | 4 | 帮助文本含 usage 行、选项和示例（`no examples are provided` 之类否定句不给分） |
| `version` | `--version` 可被机器校验 | 8 | 以 0 退出（4）+ 可解析 semver（2）+ 走 stdout（2） |
| `structured-output` | 提供结构化输出（`--json`/`--jsonl`/`--ndjson`） | 12 | 依据 `--help` 是否宣传完整开关判定（`--jsonpath` 不算，`does not support --json` 这类紧贴开关的否定也不算；但 `--quiet` does not print progress 这类描述仍算宣传了 `--quiet`），绝不裸跑 `--json`；未被否定的 JSON/`--output` 提及给部分分（`does not support --json` 这类否定提及不给分） |
| `exit-codes` | 用法错误明确失败且退出码有文档 | 12 | 坏开关非 0 退出（9）+ `--help` 写明退出码（3；写明未记录不得分） |
| `actionable-errors` | 错误信息告诉调用方下一步 | 8 | 报错指明问题/指向 `--help` |
| `no-ansi` | 非 TTY 时无 ANSI 转义码 | 8 | 所有探针（help、version、无效参数、fallback）的 stdout 与 stderr 均不含转义序列 |
| `headless` | 无头安全、无提问 | 8 | stdin 关闭时不挂起；提问式文本给部分分 |
| `stream-hygiene` | 帮助走 stdout、错误走 stderr | 4 | 帮助与报错的流向 |
| `speed` | 启动快（`--help` 1 秒内） | 4 | 计时探测；3 秒内部分分 |
| `noninteractive-switch` | 无人值守用法有文档 | 5 | 选项行有 `--yes`/`--no-input` 等，或非否定地声明从不弹提示/无需确认（写「没有免确认开关」不得分）；`--force`/`--no-pager` 部分分 |
| `color-control` | 颜色可关 | 3 | 写明 `--no-color` / `NO_COLOR`（写「NO_COLOR 被忽略」不得分） |
| `verbosity-control` | 输出量可控 | 3 | 宣传 `--quiet`/`--silent` 与 `--verbose` |
| `command-surface` | 命令面可发现 | 3 | 子命令带说明列出，或 Usage 行写清操作数 |
| `docs-discoverability` | 文档可发现 | 3 | 示例 + 环境变量/配置/文档链接等信号类别（`environment variables are ignored` 之类否定提及不给分） |
| `help-economy` | 帮助省 token | 3 | 默认 `--help` ≤ 约 4.5k 字符满分；每行都烧 agent 的 token |

> **分数只在同一评分口径内可比。** v2（v0.2.0 起）把原十六条规则
> 再平衡为 80 分，新增六条「宣传面」规则（20 分），成熟工具普遍比
> v1 低 5–15 分——是标尺变严，不是工具变差。JSON 带 `ruleset` 与
> `score_v1`；`--ruleset v1` 可复现旧分数（过渡期保留）。
> `--fail-under` 阈值请重新校准。

等级：**A** ≥ 90 · **B** ≥ 75 · **C** ≥ 60 · **D** ≥ 40 · **F** < 40。
等级只描述探测当下的自动化友好程度，别无他意。一个为人类打造的 TUI
完全可以是好工具、同时在这里得分不高——这是信息，不是冒犯。

### 实测分数

真实本地实测（Linux x86_64，2026-12-26，pipefit v0.2.0，评分口径
v2；附 v1 分数供过渡对比）。重点是规则本身，不是排名——低分只表示
「为人类优先设计」，其中好几个是极好的工具。

| CLI | v2 | 等级 | v1 |
|-----|---:|------|---:|
| `pipefit`（自检） | 100 | A | 100 |
| `fixtures/good-cli.sh`（模范 fixture） | 100 | A | 100 |
| `rg`（ripgrep 14.1.0） | 90 | A | 100 |
| `jq`（1.7） | 89 | B | 100 |
| `node`（v24.22.1） | 84 | B | 91 |
| `make`（GNU 4.3） | 82 | B | 91 |
| `curl`（8.5.0） | 79 | B | 91 |
| `grep`（GNU 3.11） | 79 | B | 85 |
| `tar`（GNU 1.35） | 78 | B | 85 |
| `ls`（GNU coreutils 9.4） | 76 | B | 85 |
| `awk`（GNU 5.2.1） | 76 | B | 85 |
| `ffmpeg` | 74 | C | 85 |
| `python3`（3.12.3） | 73 | C | 84 |
| `sed`（GNU 4.9） | 73 | C | 84 |
| `git`（2.43.0） | 70 | C | 84 |
| `gcc`（13.3.0） | 70 | C | 84 |
| `zip`（Info-ZIP） | 66 | C | 82 |
| `npm`（10.9.4） | 63 | C | 74 |
| `ssh` | 58 | D | 73 |
| `openssl` | 54 | D | 67 |
| `unzip` | 48 | D | 54 |
| `fixtures/bad-cli.sh`（故意做坏） | 30 | F | 35 |

复现：`pipefit probe rg jq node curl ls git`（排行榜）或
`pipefit probe <cli> --json`。v2 常见扣分：无 `--json`、退出码没
写进帮助、没有 `--yes`/无人值守说法、帮助写成手册（ripgrep 的
`--help` 有 71 KB——文档极好，但很烧上下文）。

## 机器可读输出与 CI 门禁

`--json` 输出单个 JSON 对象：工具名、版本、目标、分数、等级，以及
`checks` 数组（每条规则含 `id`、`name`、`score`、`max`、`status`、
`detail`、`fix`）和 `probes` 数组（参数、退出码、耗时、是否超时/截断）。
可以喂给 `jq`、看板，或你自己的门禁：

```sh
pipefit probe my-tool --json | jq '.score'
```

用 `--fail-under` 做 CI 门禁——分数低于阈值时 pipefit 以非 0 退出，
回归直接挂掉构建：

```sh
pipefit probe ./target/release/my-tool --fail-under 80
```

所有带值选项也接受 `--flag=value` 写法（`--fail-under=80`、
`--lang=zh` 等）；布尔开关不接受值（`--json=true` 是用法错误），
形似 flag 的参数绝不会被吞作选项值（`--badge --json` 是用法错误，
不会生成一个名为 `--json` 的徽章文件——真要这个文件名请写
`--badge=--json`），未知短选项是用法错误而不是体检目标，
多余参数绝不静默忽略。

也可以直接用 GitHub Action（[已上架 GitHub Marketplace](https://github.com/marketplace/actions/pipefit-is-your-cli-agent-friendly)）——自动下载并 SHA-256 校验预构建二进制、
体检、写 job summary、过闸：

```yaml
# .github/workflows/ci.yml
- uses: xiaoyuzhou21/pipefit@v0.2.32
  with:
    command: ./target/release/my-tool
    fail-under: "80"
    badge-path: badge.svg   # 可选
```

输出：`score`、`grade`、`json-path`。

本地 pre-commit 技能包钩子见 [docs/pre-commit.md](docs/pre-commit.md)；GitHub Actions / GitLab CI 全家桶模板见 [vetkit CI 模板包](https://github.com/xiaoyuzhou21/vetkit/tree/main/examples/ci)。`command` 可写多个 CLI 出
排行榜。与提交进仓库的基线报告对比防退步：

```sh
pipefit probe ./my-tool --json > pipefit-baseline.json   # 一次，提交它
pipefit probe ./my-tool --baseline pipefit-baseline.json --fail-on-regression
```

`--json --baseline <file>` 时 stdout 仍是单个 JSON 文档：diff
内嵌为 `baseline` 对象（`score`、`delta`、`regressed`、
`check_changes`）。

批量与修复建议：

```sh
pipefit probe git curl ls jq            # 排行榜
pipefit probe ./my-cli --fix --lang zh  # 中文报告 + 可复制修复片段
```

退出码：`0` = 正常/门禁通过；`1` = 检查或门禁失败（分数低于
`--fail-under`、skill 校验错误、verify 不一致）；`2` = 用法错误
（未知开关/命令）或目标无法启动（找不到二进制、不可执行等）。

## 徽章

生成一个自包含的 SVG 徽章，提交进仓库，或在 CI 里重新生成：

```sh
pipefit badge my-tool --out badge.svg
```

```markdown
![pipefit score](badge.svg)
```

徽章是静态文件——不依赖第三方服务、无追踪、离线和私有仓库都能用。

想要 shields.io 动态徽章：生成 endpoint JSON，提交或发布它
（如 GitHub Pages / gist），再让 shields 指向它：

```sh
pipefit badge my-tool --endpoint pipefit-endpoint.json
```

```markdown
![agent-friendly](https://img.shields.io/endpoint?url=https://example.com/pipefit-endpoint.json)
```

徽章规范（字段、颜色段、诚实用法）与真实自检示例：
[docs/skill-lint-rules.md](docs/skill-lint-rules.md) ·
[examples/badge/](examples/badge/)。徽章是生成时刻的快照，
不是实时证明——CI 里用 `--fail-under` 做门禁，两者并排链接。

## MCP server

`pipefit mcp` 通过 stdio（JSON-RPC，零依赖）把体检和 skill 校验
作为 MCP 工具提供，agent 可以先查一个 CLI 再决定怎么驱动它：

```json
{"mcpServers": {"pipefit": {"command": "pipefit", "args": ["mcp"]}}}
```

工具：`probe_cli`（`{command}` → 分数报告）、`skill_validate`
（`{dir}` → 校验摘要）、`describe_check`/`describe_simulate`/`describe_scan`
（技能/MCP 清单可见性，只读、密钥脱敏）。探测依然只跑安全探针——只查你信任的工具。

## Skill 文件夹：validate / fix / pack / verify

Agent skill 通常是一个文件夹：`SKILL.md`（YAML frontmatter：`name`、
`description`）加脚本和参考资料。pipefit 检查这个结构、确定性打包、
并验证结果：

```sh
# 检查 skill 文件夹：frontmatter 存在且格式正确、引用的文件都在、
# 打包文件里无绝对路径、无明显密钥痕迹。
pipefit skill validate ./my-skill
pipefit skill validate ./my-skill --strict   # CI 门禁：警告也算失败
pipefit skill validate skills/*              # 一次 lint 整个技能仓库

# 预览 frontmatter 机械修复 diff（dry-run 不落盘，有待修复项退出码 1）；
# 加 --apply 才写盘
pipefit skill fix ./my-skill
pipefit skill fix ./my-skill --apply

# 打包为确定性 ZIP，内嵌 MANIFEST.sha256 清单
# （同一输入文件夹 → 逐字节相同的归档）。
pipefit skill pack ./my-skill --out my-skill.zip

# 安装或分享前，按清单验证归档。
pipefit skill verify ./my-skill.zip
```

lint 规则是公开的版本化注册表——**skill-lint/1**，诊断编号
`PF-SKILL-*` 稳定不变（永不复用、永不改义）：
[docs/skill-lint-rules.md](docs/skill-lint-rules.md)。
`validate` 只读，适合在 CI 里对每次 skill 变更都跑一遍。
诊断分三级——`error` 严重、`warning` 警告、`info` 提示
（正文残留 TODO 等占位文字；info 永不失败）——每条诊断都带
修复建议与直达规则条目的文档链接（JSON 里是 `fix`/`fix_zh`/`docs`，
人类输出逐条打印在诊断下方；CLI 打分检查同理）。
警告默认放行；`--strict` 让警告也失败（退出码 1，JSON 里
`ok:false` 且 `"strict":true`），`pack --strict` 则拒绝打包
仍带警告的 skill。
文件名含控制字符、Windows 非法字符（`<>"|?*`）或 Windows 保留
设备名（`CON`、`NUL.txt`、`COM1`–`COM9`、上标形式
`COM¹`–`COM³` / `LPT¹`–`LPT³`、`CONIN$`、`CONOUT$` 等）在
validate、pack、verify 三处都是错误（`PF-SKILL-E070`）——文件名
里的换行会破坏逐行清单，Windows 非法名与保留名在那边根本解不开。
`skill fix` 只修 SKILL.md 的 frontmatter、正文逐字节不动：
超长 `description` 按句子边界截断并保留触发句（不编造文案），
缺触发语时用 skill 自己的名字拼一句待你改写的触发句，
frontmatter 重排为规范字段顺序，删重复键，`name` 与文件夹名对齐。
它永远先出 diff 预览（秘密脱敏），显式 `--apply` 才落盘；
`--json` 输出同一计划的机读版。没法不编造就修的（如 description
缺失）只报提示，绝不替你编。`SKILL.md` 是符号链接时直接拒绝
（`PF-SKILL-E013`），不跟随、不替换。

规则在真实技能包上表现如何？2026-12-28 基准用 pipefit 0.2.22
对 18 个 GitHub 仓的 201 个公开技能包跑了 `skill validate`：
通过率 72.1%、`--strict` 通过率 24.9%，并抓到一个校准误报
（散文式 `license:` 被当成引用文件不存在），v0.2.29 修复后
通过率变为 76.6%。方法、样本偏差、数据与复现脚本见
[docs/benchmark/](docs/benchmark/pipefit-benchmark-2026-12-28.zh-CN.md)
（[英文摘要](docs/benchmark/pipefit-benchmark-2026-12-28.en.md)）。

退出码全命令统一：`0` 通过/门禁过（可有警告/info）·
`1` 有问题或门禁未过 · `2` 用法错误（或 probe 目标无法启动）·
`3` 内部/IO 失败——pipefit 自身没能完成（输出写失败、
`--file`/基线/verify 包读失败、MCP stdout 断裂、意外内部
错误被捕获），不是对目标的判定，CI 里应与 1 分开告警。
`verify` 会复查 CRC 与清单哈希、拒绝路径穿越条目，并对任何哈希不符、
缺文件、或清单外多出的文件明确报错。

## describe：技能/MCP 清单可见性账单（原 descfit 并入）

技能触发靠 agent 用所有已装技能的 name+description 拼出的清单，而清单有硬预算（Claude Code 约上下文 1%、单条截断 1536 字符；Codex 约 2%、单条上限 1024 字符，2026-12 公开文档规则）。`describe` 做集合级模拟 + 丢失触发词 + MCP token 账单：

```sh
pipefit describe check                 # 一屏账单（双 agent）
pipefit describe check --path examples/describe-demo --lang zh
pipefit describe scan                  # 发现的技能 + MCP server
pipefit describe simulate --agent codex --context 200k
pipefit describe mcp                   # MCP 账单（估算；--probe 实测 tools/list）
pipefit describe stress ./my-skill --installed 15,30,60
```

选项 `--path/--mcp-config/--include-defaults/--agent/--context/--lang/--json/--no-fail`，退出码 0 干净或仅降级、1 有发现、2 用法错误，可进 CI。默认只读离线，配置里的 MCP 命令绝不执行（除非显式 `--probe`）；**密钥一律脱敏**，URL/command/参数/env/header 值永不打印，只报存在与计数。这是可见性模拟，不保证触发率。MCP 工具 `describe_check/describe_simulate/describe_scan` 随 `pipefit mcp` 提供（旧名 `descfit_*` 仍兼容）。

## 安全边界与信任

探测别人的二进制应该无聊且可预期。pipefit 刻意保守——下面说清它
到底做什么、不做什么。

**联网、上报、遥测：都没有。** pipefit 本身不发起任何网络连接、
不上传任何东西，没有遥测、统计或崩溃上报。它是零外部依赖的单
二进制，里面根本没有能「打电话回家」的 HTTP 客户端。整个安装过程
里唯一的网络流量，是你（或 `install.sh` / `install.ps1`）从 GitHub
下载 Release；报告、`--json` 输出和徽章都是你自己掌控的本地文件/
stdout。

**执行：只跑白名单探测。** 探测只运行 `--help`（回退 `-h`）、
`--version`（回退 `-V`）和一个故意写错的开关
（`--pipefit-invalid-flag-xyz`）——绝不运行被测工具的真实子命令，
绝不把文件路径或用户数据当参数传进去。探测时 stdin 关闭、stdout/
stderr 走管道、每个探针 3 秒硬超时（超时的进程会被杀掉，超时本身
作为判定依据报告）、捕获输出有上限（默认每流 256 KiB）、工作目录
是隔离的临时目录、分页器环境被中和（`PAGER`/`GIT_PAGER`/`MANPAGER`
设为 `cat`，`EDITOR`/`VISUAL` 设为 `false`），给帮助走分页器的工具
不会挂住探测。颜色设置刻意不动：工具往管道里打不打 ANSI 码，正是
`no-ansi` 检查要测的。

一个明说的例外：`pipefit describe mcp --probe` 会启动*你自己配置里*
的 MCP server 命令，向它发送 `initialize` + `tools/list` 来实测工具
定义账单。这只在你显式加 `--probe` 时发生——默认情况下 `describe`
绝不执行配置里的命令，远程（URL）server 也从不探测。

**改文件：不点名就不写。** `probe`、`skill validate`、
`skill verify`、`describe` 都不修改你的文件（探测用的系统临时目录
会创建并清理）。写盘只发生在你点名的地方：`skill fix` 默认是
dry-run diff，加 `--apply` 才写 `SKILL.md`（同目录临时文件 + rename，
且拒绝符号链接的 `SKILL.md`）；`skill pack --out`、`badge --out`、
`--badge`、`--endpoint` 只写你指定的那个输出文件。

**威胁模型。** pipefit 假设被测二进制、skill 文件夹和 MCP 配置都
可能不可信——但探测终究是真代码以你的权限运行。恶意二进制在
`--help` 里什么都能做；pipefit 限制的是*它要求对方做什么*，不沙箱
对方实际做什么。只探测你信任的二进制，最好在 CI、容器或虚拟机里。
同理，skill 校验是对已知危险模式的 lint，不是安全证明；打包的
`MANIFEST.sha256` 证明完整性，不证明可信。探测证据会引用被测工具
打印的原文——公开分享报告前先扫一眼。

**已知限制。** Unix 上每个探针在独立进程组中运行，超时时 pipefit
会杀掉整个进程组；但孙进程若调用 `setsid`（或以其他方式脱离进程
组），就能逃过这次清理：pipefit 仍会在有界超时内返回、不会挂死，
但脱组进程可能在 pipefit 返回后继续残留运行。分数和 lint 结论都是
附判定依据的启发式判断，不是终审裁决。

**发布完整性——有校验和，没有签名。** 每个 Release 都附
`SHA256SUMS.txt`，覆盖该页全部文件；安装前先校验
（`sha256sum -c SHA256SUMS.txt`，macOS 用
`shasum -a 256 -c SHA256SUMS.txt`）。`install.sh` / `install.ps1`
会自动校验、对不上就拒绝安装。明说：构建**没有代码签名**——macOS
App 没有 Apple Developer ID 签名与公证（只有 ad-hoc 签名），Windows
没有 Authenticode 签名，`SHA256SUMS.txt` 本身也没有 GPG/cosign
签名。校验和证明你拿到的文件与 Release 页一致，不独立证明发布者
身份。觉得这个门槛不够，就从源码构建（`cargo install pipefit`，
或克隆后 `cargo build --release`）。

**报告安全问题。** 请通过 GitHub 私有漏洞报告私下提交，见
[SECURITY.md](SECURITY.md)，不要开公开 issue。

如果某个二进制连白名单探测都嫌多，那就别测它——pipefit 是测量
工具，不是沙箱，它不对二进制在上述探测之外的行为做任何保证。

## FAQ

**我的工具得分低，是不是说明它很烂？**
不是。只说明它的界面先为交互式人类使用设计。很多广受喜爱的工具得分
也一般。每条规则的修复通常都很小（支持 `NO_COLOR`、加 `--json`、
错误走 stderr），而且这些改动对脚本和 CI 同样有益，不只是对 Agent。

**为什么不真跑子命令来实测 `--json` 输出？**
因为那意味着执行带副作用的任意操作。pipefit 检查的是文档承诺与安全
表面的实际行为。想要更深的契约测试，请跑你自己的测试套件，再用
`pipefit probe --fail-under` 把关表面检查。

**能测没装好的工具吗？**
直接给路径：`pipefit probe ./path/to/binary`，只要可执行就行。

**pipefit 会联网上报结果吗？**
不会。全部本地运行；`--json` 和徽章都是你自己掌控的文件/stdout。

**能加规则或对规则提异议吗？**
当然——规则本身就是这个产品，它就是用来被讨论的。见
[CONTRIBUTING.md](CONTRIBUTING.md)；每条检查都有一条对应的
good first issue 模板，带验收标准。

**为什么叫 "pipefit"？**
因为测的就是你的 CLI 能不能「装进管道」：输出进管道、输入来自管道、
全程没有人在环里。

## 同系列工具

pipefit 是一个 agent-first 小工具组合的一员：极小单二进制、处处 `--json`、
MIT、一条命令上手。共同标准见 [docs/agent-first.md](docs/agent-first.md)，
pipefit 用同一套规则体检自家兄弟项目，不搞特殊照顾。

- [unpackvet](https://github.com/xiaoyuzhou21/unpackvet)——解压前体检：
  在解开 ZIP/TAR 之前查路径穿越、zip bomb 与文件名编码问题。
- [enclofit](https://github.com/xiaoyuzhou21/enclofit)——参数化电子外壳
  生成器：JSON 进，单流形 STL 底盒+上盖与验收报告出。
- [sendvet](https://github.com/xiaoyuzhou21/sendvet)——发送 Office 文件
  （docx/xlsx/pptx）前，先查里面藏着什么。
- [allowvet](https://github.com/xiaoyuzhou21/allowvet)——跨 agent 放行
  规则审计：24 条危险动作语料模拟 Claude Code / Codex / Cursor 三家
  权限规则，判定差异与爆炸半径一并算清。

给 agent 用的 pipefit Skill 在
[skills/pipefit/SKILL.md](skills/pipefit/SKILL.md)。

## 参与贡献

欢迎 issue、规则提议和 PR——尤其欢迎 fork。从
[CONTRIBUTING.md](CONTRIBUTING.md) 开始。

## 许可证

MIT。见 [LICENSE](LICENSE)。
