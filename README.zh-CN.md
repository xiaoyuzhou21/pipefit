🌐 **语言 / Language: 简体中文 | [English](README.md)**

# pipefit

**pipefit 是 Claude Code 和 Codex Skill 的 CI 检查工具。**
技能静默不触发之前，先在 CI 里体检 SKILL.md。

[![CI](https://img.shields.io/github/actions/workflow/status/xiaoyuzhou21/pipefit/ci.yml?branch=main&label=CI)](https://github.com/xiaoyuzhou21/pipefit/actions)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Release](https://img.shields.io/github/v/release/xiaoyuzhou21/pipefit)](https://github.com/xiaoyuzhou21/pipefit/releases)
[![GitHub Marketplace](https://img.shields.io/badge/GitHub%20Marketplace-pipefit-blue?logo=github)](https://github.com/marketplace/actions/pipefit-is-your-cli-agent-friendly)
[![xiaoyuzhou21/pipefit MCP server](https://glama.ai/mcp/servers/xiaoyuzhou21/pipefit/badges/score.svg)](https://glama.ai/mcp/servers/xiaoyuzhou21/pipefit)

```sh
pipefit skill validate ./my-skill
```

放进 CI 只要一步：

```yaml
# .github/workflows/skill-ci.yml
jobs:
  skill-lint:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: xiaoyuzhou21/pipefit@v0.2.79
        with:
          skill-dir: ./my-skill
          lang: zh
          # fail-on-warning: "true"   # 警告也让 CI 失败
```

诊断默认以 PR 行内注释呈现（`annotations: "false"` 可关）。
要进 Code Scanning，用 `--format sarif` 生成 SARIF 2.1.0
报告，再用 `github/codeql-action/upload-sarif` 上传；完整
示例：[examples/skill-sarif.yml](examples/skill-sarif.yml)。
本地：`pipefit skill validate ./my-skill --format sarif`
（或 `--format github` 输出工作流命令注释）。

> 供应链要求严的团队：把 Action 固定到完整 commit SHA
> （`uses: xiaoyuzhou21/pipefit@<commit-sha>`），Release 资产除
> `SHA256SUMS.txt` 外再验构建证明——见
> [docs/security.md](docs/security.md)。

技能不触发比没技能更糟：frontmatter 写坏、description 没有
触发语、引用文件不存在、SKILL.md 太长吃光上下文预算——宿主
都是静默失效。pipefit 检查 frontmatter、触发描述、引用文件、
危险指令与上下文预算，诊断带稳定代码（`PF-SKILL-*`，
error/warning/info 三级，每条带修复建议与文档链接），再用
`pack`/`verify` 按哈希确定性分享。零依赖单二进制（strip 后
Linux x86_64 约 634 KiB，2026-12-28 实测），默认不联网
（显式 `--host-exec` 才调用本机宿主）、无遥测、默认只读。

**担心 Skill 投毒？** 安装第三方技能前先审计——锁定来源 commit、
检查危险指令、用 `skill.lock` 发现过审后换芯漂移：
[安装前 Skill 安全审计指南](docs/skill-supply-chain-safety.zh-CN.md)。

## 安装

推荐顺序：

1. **Release 包**（可校验）：到
   [Releases](https://github.com/xiaoyuzhou21/pipefit/releases)
   下载对应平台构建，用 `SHA256SUMS.txt` 校验
   （`sha256sum -c SHA256SUMS.txt`；macOS 用 `shasum -a 256 -c`），
   解压后把 `pipefit` 放进 PATH，运行 `pipefit --version` 验证。
   桌面 App 安装包（`.dmg` / `setup.exe` / `.deb` / AppImage，
   未签名）在同一 Release 页，说明见 [app/README.md](app/README.md)。
2. **crates.io**：`cargo install pipefit`
3. **源码**：`git clone https://github.com/xiaoyuzhou21/pipefit && cd pipefit && cargo install --path .`

<details>
<summary>一行脚本安装（次要方式——先读脚本再跑）</summary>

```sh
# macOS / Linux：自动识别系统、校验 SHA256、装到 ~/.local/bin，不用 sudo
curl -fsSL https://raw.githubusercontent.com/xiaoyuzhou21/pipefit/main/install.sh | sh
```

```powershell
# Windows PowerShell
irm https://raw.githubusercontent.com/xiaoyuzhou21/pipefit/main/install.ps1 | iex
```

`curl | sh` 是执行远程代码；对安全工具不该是首选。脚本很短，
先打开 [install.sh](install.sh) 看完，或用上面的 Release 包。

</details>

**让 AI 帮你装**——把这一句话复制给你的 AI agent：

> 请帮我安装 pipefit：从 https://github.com/xiaoyuzhou21/pipefit 的最新 Release 下载适合我系统的版本，校验 SHA256，装到 PATH 并运行 `pipefit --version` 验证，装好告诉我怎么用（一句话：体检 Claude Code / Codex 技能包：`pipefit skill validate ./my-skill`）。

## Skill CI 检查：validate / fix / pack / verify

Agent skill 通常是一个文件夹：`SKILL.md`（YAML frontmatter：`name`、
`description`）加脚本和参考资料。pipefit 检查这个结构、确定性打包、
并验证结果：

```sh
# 检查 skill 文件夹：frontmatter 存在且格式正确、引用的文件都在、
# 打包文件里无绝对路径、无明显密钥痕迹。
pipefit skill validate ./my-skill
pipefit skill validate ./my-skill --strict   # CI 门禁：警告也算失败
pipefit skill validate skills/*              # 一次 lint 整个技能仓库
pipefit skill audit ./my-skill               # 安装前审计：严格门禁 + skill.lock 漂移/来源钉

# 预览 frontmatter 机械修复 diff（dry-run 不落盘，有待修复项退出码 1）；
# 加 --apply 才写盘
pipefit skill fix ./my-skill
pipefit skill fix ./my-skill --apply

# 打包为确定性 ZIP，内嵌 MANIFEST.sha256 清单
# （同一输入文件夹 → 逐字节相同的归档）。
pipefit skill pack ./my-skill --out my-skill.zip

# 安装或分享前，按清单验证归档。
pipefit skill verify ./my-skill.zip

# 触发回归模拟测试 + 发布锁定（离线词法模拟，基于宿主可见清单；
# 不是实测触发率）
pipefit skill test ./my-skill --cases skill-tests.yaml
# 真实宿主实测记录与模拟对比：偏差报告
# （agree / sim-overpredict / sim-underpredict / wrong-skill）
pipefit skill test ./my-skill --cases skill-tests.yaml --record host-run.yaml
pipefit skill test ./my-skill --cases skill-tests.yaml --host-run host-run.yaml
# 自动宿主回归：pipefit 亲自调用本机已登录的 codex/claude 逐条真跑
# （显式 opt-in，每条用例/每次重复全新隔离临时工作区，可能消耗
# 宿主额度；宿主缺失/未登录退出 3）
pipefit skill test ./my-skill --cases skill-tests.yaml --host-exec codex --host-out host-run.yaml
pipefit skill lock ./my-skill --cases skill-tests.yaml
# 一键接入：Action（static|sim|host）+ 用例 + lock + pre-commit
# + SARIF 接线；已有文件永不覆盖（--force 才覆盖）。
pipefit init --mode sim
pipefit skill lock --check ./my-skill
```

lint 规则是公开的版本化注册表——**skill-lint/1**，诊断编号
`PF-SKILL-*` 稳定不变（永不复用、永不改义）：
[docs/skill-lint-rules.md](docs/skill-lint-rules.md)。
`validate` 只读，适合在 CI 里对每次 skill 变更都跑一遍。
诊断分三级——`error` 严重、`warning` 警告、`info` 提示
（正文残留 TODO 等占位文字；info 永不失败）——每条诊断都带
修复建议、直达规则条目的文档链接与规则来源（JSON 里是
`fix`/`fix_zh`/`docs`/`source`——来源分 spec/host-doc/advisory，
作者建议不冒充官方标准；人类输出逐条打印在诊断下方）。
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

团队审过的诊断写进仓库根目录 `pipefit.toml`：抑制一条规则
或调整它的严重度，必须带理由，可设过期日——过期后诊断自动
重现并提醒。被抑制的诊断在人类/JSON/SARIF/GitHub 注释四种
报告里都还在，只是不计入门禁；关乎加载与安全的编号（秘密、
符号链接、缺 SKILL.md）根本不能被抑制。`validate`/`pack`
自动向上发现最近的 `pipefit.toml`（`--config`/`--no-config`
可覆盖）：[docs/team-config.md](docs/team-config.md)。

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


- 规则注册表（skill-lint/1）：[docs/skill-lint-rules.md](docs/skill-lint-rules.md)
- 每条规则来自哪个宿主/规范：[docs/compatibility.md](docs/compatibility.md)
- 触发测试用例、skill.lock、兼容性矩阵：[docs/skill-compat.md](docs/skill-compat.md) · 示例：[examples/skill-compat/](examples/skill-compat/)
- 五个故意写坏的技能包与 pipefit 的报告：[examples/broken-skills/](examples/broken-skills/)
- 合格样本：[examples/sample-skill/](examples/sample-skill/) · CI 模板：[examples/skill-ci.yml](examples/skill-ci.yml) · pre-commit：[docs/pre-commit.md](docs/pre-commit.md)
- 团队配置 `pipefit.toml`（规则抑制/严重度带理由与过期日、团队严格门禁）：[docs/team-config.md](docs/team-config.md) · 示例：[examples/team-config/](examples/team-config/)
- pre-commit 钩子：[examples/pre-commit-config.yaml](examples/pre-commit-config.yaml) · 编辑器（VS Code tasks/problemMatcher、Neovim、JetBrains）：[examples/editor/](examples/editor/)
- 真实基准（201 个公开技能包）：[docs/benchmark/](docs/benchmark/pipefit-benchmark-2026-12-28.zh-CN.md)

## 次要能力：Agent Automation Readiness（`probe`）

`pipefit probe <命令>` 检查一个 CLI 的自动化接口面
（`--help`、`--version`、`--json`、退出码、无头行为）是否适合
agent 与脚本调用，16 项检查 0–100 分，只用安全探测。这是
**自动化就绪度，不是软件质量分**：为人类交互设计的优秀工具
得分不高完全正常。评分规则、JSON/CI 门禁与徽章：
[docs/probe.md](docs/probe.md)。

## 次要能力：MCP 与 describe

`pipefit mcp` 把技能校验（与 probe）做成 MCP 工具；
`pipefit describe` 离线模拟 agent 实际看到的技能/MCP 清单
（截断、触发词丢失、token 账单），秘密恒脱敏。细节：
[docs/mcp.md](docs/mcp.md)。

## 安全边界与信任

不上传、无遥测。`skill validate` 只读、从不执行技能内容；
probe 只跑白名单 `--help`/`--version`/一个无效参数并带超时。
唯一例外是显式 `skill test --host-exec`：在独占创建、任何退出路径都清理、每条用例/每次重复全新的隔离临时工作区调用
你本机已登录的 Claude Code/Codex 逐条真跑用例（可能消耗宿主
额度、宿主可能联网/调用工具）——是测量工具，不是沙箱。Release 完整性：
`SHA256SUMS.txt` + 构建证明 + SBOM；构建未做代码签名（如实
说明）。完整威胁模型、已知限制与校验命令：
[docs/security.md](docs/security.md) · 报告渠道：
[SECURITY.md](SECURITY.md)。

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
不会上报。默认全部本地运行；只有显式 `--host-exec` 会调用你本机宿主，宿主自身是否联网由宿主决定。`--json` 和徽章都是你自己掌控的文件/stdout。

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
- [真实宿主回归](docs/host-regression.md) · [版本与兼容策略](docs/versioning.md)
