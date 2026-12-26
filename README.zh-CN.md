[English](README.md) | 简体中文

# pipefit

**你的 CLI 对 Agent 友好吗？10 秒见分晓。**

[![CI](https://img.shields.io/github/actions/workflow/status/xiaoyuzhou21/pipefit/ci.yml?branch=main&label=CI)](https://github.com/xiaoyuzhou21/pipefit/actions)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![pipefit score](https://img.shields.io/badge/pipefit-self--checked-brightgreen.svg)](#徽章)

编码 Agent、CI 脚本、Shell 管线驱动 CLI 的方式都一样：没有 TTY、没有人
盯着、输出被管道送进解析器。很多优秀工具是先为终端前的人设计的——交互
式提问、彩色 spinner、往 stdout 打进度条、成功了却什么都不输出——这些
选择会悄悄弄坏自动化。

`pipefit` 检查一个 CLI 在「没人看着」时表现如何。它只跑一小组安全探测
（`--help`、`--version` 等），按公开的评分规则打分，并明确告诉你该修
什么。它还带 `pipefit skill`，用来校验/打包 Agent 的 skill 文件夹
（`SKILL.md` + 附带文件），分享前可以先校验、确定性打包、按哈希验证。

pipefit 是零外部依赖的单二进制——strip 后的 Linux x86_64 release
构建约 472 KiB（v0.1.0，2026-12-26 本地实测；其他平台略有差异）。

分数低不代表工具不好，只代表它「先为人类设计」——这完全没问题。
pipefit 只是把面向自动化的那一面变得可见、可测、好改进。

## 快速开始

从 [v0.1.0 Release](https://github.com/xiaoyuzhou21/pipefit/releases/tag/v0.1.0)
下载对应平台的预构建二进制，先用 Release 里的 `SHA256SUMS.txt` 校验
（`sha256sum -c SHA256SUMS.txt`，macOS 用 `shasum -a 256 -c SHA256SUMS.txt`），
解压后把 `pipefit`（Windows 为 `pipefit.exe`）放进 `PATH`：

| 平台 | 资产 |
|---|---|
| Linux x86_64 | `pipefit-v0.1.0-x86_64-unknown-linux-gnu.tar.gz` |
| Linux arm64 | `pipefit-v0.1.0-aarch64-unknown-linux-gnu.tar.gz` |
| macOS Apple Silicon（arm64） | `pipefit-v0.1.0-aarch64-apple-darwin.tar.gz` |
| macOS Intel（x86_64） | `pipefit-v0.1.0-x86_64-apple-darwin.tar.gz` |
| Windows x86_64 | `pipefit-v0.1.0-x86_64-pc-windows-msvc.zip` |

**从源码构建**（任何有 Rust 工具链的平台）：

```sh
git clone https://github.com/xiaoyuzhou21/pipefit
cd pipefit
cargo install --path .
```

pipefit 尚未发布到 crates.io，所以现在 `cargo install pipefit`
还不能用——请用上面的 Release 二进制或源码构建。

探测 `PATH` 上的任意 CLI（也可以直接给二进制路径）：

```sh
pipefit probe git
pipefit probe ./target/release/my-tool
```

输出示例（节选自本地真实运行 `pipefit probe git`）：

```text
pipefit probe: git  ->  84/100  (grade B)

[PASS]  15/15  Help is available (--help exits 0 with real content)
       `git --help` exit=Some(0), 2126 bytes of output
[PART]   4/5   Help documents usage, options and examples
       usage section: true, options listed: true, examples: false
       fix: Include a Usage line, an options list and at least one example in --help.
[FAIL]   0/15  Structured output is offered (--json or equivalent, per --help)
       no --json / structured output mentioned in --help
       fix: Add --json (or --output json) so agents parse data, not prose.
...
```

## 评分规则

满分 100，共十条检查。每条规则都只靠安全探测判定（见[安全边界](#安全边界)），
pipefit 绝不运行被测工具的真实子命令。规则是启发式的——每条结论都附
判定依据，你可以自己判断是否认同。

| ID | 规则 | 分值 | 判定方式 |
|----|------|-----:|----------|
| `help` | `--help` 可用：以 0 退出且有真实内容 | 15 | 运行 `--help`（回退 `-h`）；有内容但退出非 0 给部分分 |
| `help-quality` | 帮助写清用法、选项与示例 | 5 | 帮助文本含 usage 行、选项/开关列表和示例 |
| `version` | `--version` 可被机器校验：以 0 退出且带数字 | 10 | 运行 `--version`（回退 `-V`）；有数字但退出非 0 给部分分 |
| `structured-output` | 提供结构化输出（`--json` 或等价物） | 15 | 依据 `--help` 的记录判定——绝不对未知工具裸跑 `--json`；只提 JSON/`--output`/格式而无 `--json` 开关给部分分 |
| `exit-codes` | 用法错误明确失败（非 0 退出、无静默成功） | 15 | 传一个故意写错的开关（`--pipefit-invalid-flag-xyz`），期望非 0 退出 |
| `actionable-errors` | 错误信息告诉调用方下一步怎么办 | 10 | 写错开关的报错指明问题/指向 `--help`；有任意非空报错给部分分 |
| `no-ansi` | stdout 非 TTY 时无 ANSI 颜色/转义码 | 10 | 管道捕获的探测输出（help、version、报错）不含转义序列 |
| `headless` | 无头安全：stdin 关闭时探测能完成、无提问 | 10 | 无探测超时挂起；出现提问式文本但能完成给部分分 |
| `stream-hygiene` | 帮助走 stdout、错误走 stderr | 5 | 帮助文本落在 stdout；写错开关的报错落在 stderr |
| `speed` | 启动快（`--help` 在 1 秒内） | 5 | 计时 `--help` 探测；3 秒内给部分分 |

等级：**A** ≥ 90 · **B** ≥ 75 · **C** ≥ 60 · **D** ≥ 40 · **F** < 40。
等级只描述探测当下的自动化友好程度，别无他意。一个为人类打造的 TUI
完全可以是好工具、同时在这里得分不高——这是信息，不是冒犯。

### 实测分数

几个知名 CLI 用 pipefit 本身测得的分数。只列自愿参评、或我们本地探测
作示意的工具；重点是规则本身，不是排名。

| CLI | 分数 | 等级 | 扣分项 |
|-----|------:|------|--------|
| `pipefit`（自检） | 100 | A | — |
| `curl` | 91 | A | `--help` 无示例；帮助摘要未宣称 `--json` |
| `ls`（GNU coreutils） | 85 | B | 无 `--json` / 结构化输出 |
| `git` | 84 | B | 无 `--json`；`--help` 无示例 |
| `python3` | 84 | B | 无 `--json`；`--help` 无示例 |
| `fixtures/good-cli.sh`（模范 fixture） | 100 | A | — |
| `fixtures/bad-cli.sh`（故意做坏的 fixture） | 35 | F | 坏参数静默成功、管道里有 ANSI、无 `--version`、无 `--json` |

2026-12-26 在 Linux x86_64 本地用 v0.1.0 release 二进制实测；版本：git 2.43.0、
curl 8.5.0、GNU ls 9.4、Python 3.12.3。复现：`pipefit probe <cli> --json`。
分数只描述被探测的接口面——`git` 和 `python3` 是极好的工具，只是没提供 `--json`。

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

```yaml
# .github/workflows/ci.yml
- name: Check CLI is agent-friendly
  run: |
    cargo install --git https://github.com/xiaoyuzhou21/pipefit --tag v0.1.0 pipefit
    pipefit probe ./target/release/my-tool --fail-under 80 --json > pipefit.json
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

## Skill 文件夹：validate / pack / verify

Agent skill 通常是一个文件夹：`SKILL.md`（YAML frontmatter：`name`、
`description`）加脚本和参考资料。pipefit 检查这个结构、确定性打包、
并验证结果：

```sh
# 检查 skill 文件夹：frontmatter 存在且格式正确、引用的文件都在、
# 打包文件里无绝对路径、无明显密钥痕迹。
pipefit skill validate ./my-skill

# 打包为确定性 ZIP，内嵌 MANIFEST.sha256 清单
# （同一输入文件夹 → 逐字节相同的归档）。
pipefit skill pack ./my-skill --out my-skill.zip

# 安装或分享前，按清单验证归档。
pipefit skill verify ./my-skill.zip
```

`validate` 只读，适合在 CI 里对每次 skill 变更都跑一遍。
`verify` 会复查 CRC 与清单哈希、拒绝路径穿越条目，并对任何哈希不符、
缺文件、或清单外多出的文件明确报错。

## 安全边界

探测别人的二进制应该无聊且可预期。pipefit 刻意保守：

- **只跑白名单探测。** 只运行 `--help`（回退 `-h`）、`--version`
  （回退 `-V`）和一个故意写错的开关（`--pipefit-invalid-flag-xyz`）。绝不运行被测工具的真实子命令，绝不传
  文件路径或用户数据，绝不联网。
- **无 TTY、无 stdin。** 探测时 stdin 关闭、stdout/stderr 走管道——
  和 Agent/CI 制造的条件一致。等输入的工具只会超时并丢掉相应分数。
- **超时。** 每个探测有 3 秒硬超时；超时的进程会被杀掉，超时本身会
  作为判定依据报告（那是 `headless` 检查没过，不是 pipefit 卡住）。
- **输出上限。** 捕获输出有上限（默认每流 256 KiB），超出的部分截断
  并在判定依据里注明。
- **分页器中和环境。** `PAGER`、`GIT_PAGER`、`MANPAGER` 设为 `cat`
  （`EDITOR`/`VISUAL` 设为 `false`），给帮助走分页器的工具不会挂住
  探测——和 CI 环境的做法一致。颜色设置刻意不动：工具往管道里打不
  打 ANSI 码，正是 `no-ansi` 检查要测的。
- **已知限制——脱组孙进程。** Unix 上每个探针在独立进程组中运行，
  超时时 pipefit 会杀掉整个进程组。但孙进程若调用 `setsid`
  （或以其他方式脱离进程组），就能逃过这次清理：pipefit 仍会在
  有界超时内返回、不会挂死，但脱组进程可能在 pipefit 返回后继续
  残留运行。pipefit 不声称能回收故意脱离的进程。

如果某个二进制连这点探测都嫌多，那就别测它——pipefit 是测量工具，
不是沙箱，它不对二进制在上述探测之外的行为做任何保证。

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
- Enclofit——参数化外壳生成器，coming soon。

给 agent 用的 pipefit Skill 在
[skills/pipefit/SKILL.md](skills/pipefit/SKILL.md)。

## 参与贡献

欢迎 issue、规则提议和 PR——尤其欢迎 fork。从
[CONTRIBUTING.md](CONTRIBUTING.md) 开始。

## 许可证

MIT。见 [LICENSE](LICENSE)。
