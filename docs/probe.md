# Agent Automation Readiness（次要能力 / secondary）

> pipefit 的主业是 Claude Code / Codex Skill 的 CI 检查（见
> [README](../README.md)）。本页是次要能力 `pipefit probe`：
> **Agent Automation Readiness**——检查一个 CLI 的自动化接口面
> （`--help`/`--version`/`--json`/退出码/无头行为等）是否适合
> agent 与脚本调用。分数**不代表软件整体质量**：为人类交互
> 设计的优秀工具完全可以得分不高，这不是贬低，只是接口面不同。
>
> pipefit's main job is CI linting for Claude Code / Codex skills
> (see [README](../README.md)). This page covers the secondary
> `pipefit probe`: **Agent Automation Readiness** — how suitable a
> CLI's automation surface is for agents and scripts. The score is
> **not a verdict on overall software quality**; an excellent
> human-first interactive tool may score modestly, and that is fine.

## Probe quick start

Download the prebuilt binary for your platform from the
[v0.2.47 release](https://github.com/xiaoyuzhou21/pipefit/releases/tag/v0.2.47),
verify it against the release's `SHA256SUMS.txt`
(`sha256sum -c SHA256SUMS.txt`, or `shasum -a 256 -c SHA256SUMS.txt` on
macOS), unpack it, and put `pipefit` (`pipefit.exe` on Windows) on your
`PATH`:

| Platform | Asset |
|---|---|
| Linux x86_64 | `pipefit-v0.2.47-x86_64-unknown-linux-gnu.tar.gz` |
| Linux arm64 | `pipefit-v0.2.47-aarch64-unknown-linux-gnu.tar.gz` |
| macOS Apple Silicon (arm64) | `pipefit-v0.2.47-aarch64-apple-darwin.tar.gz` |
| macOS Intel (x86_64) | `pipefit-v0.2.47-x86_64-apple-darwin.tar.gz` |
| Windows x86_64 | `pipefit-v0.2.47-x86_64-pc-windows-msvc.zip` |

**From source** (any platform with a Rust toolchain):

```sh
git clone https://github.com/xiaoyuzhou21/pipefit
cd pipefit
cargo install --path .
```

pipefit is also on [crates.io](https://crates.io/crates/pipefit):
`cargo install pipefit` works too.

Probe any CLI on your `PATH` (or pass a path to a binary):

```sh
pipefit probe git
pipefit probe ./target/release/my-tool
```

Example output (trimmed from a real local run, `pipefit probe git`):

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

Probe many at once for a leaderboard, diff against last time, or get
copy-pasteable fixes. The interface follows your locale by default
(`LC_ALL` > `LC_MESSAGES` > `LANG`; containing `zh` means Chinese
help/reports/errors), and `--lang zh|en` anywhere overrides it.
JSON field names always stay English:

```sh
pipefit probe git curl ls jq          # leaderboard, best first
pipefit probe ./my-cli --baseline last.json --fail-on-regression
pipefit probe ./my-cli --fix --lang zh
```

## Scoring rubric

100 points across sixteen checks (**ruleset v2**, since v0.2.0).
Every rule is checked from safe probes only (see [Safety & trust](security.md));
pipefit never runs your tool's real subcommands. Rules are
heuristics — each finding comes with the evidence it was based on,
so you can judge for yourself.

> **Scores are only comparable within one ruleset.** v2 rebalanced
> the original ten checks to 80 points and added six
> advertised-surface checks (20 points), so mature tools typically
> score 5–15 points lower than under v1 — the rubric got stricter,
> the tools didn't get worse. JSON carries `ruleset` and
> `score_v1`; `--ruleset v1` reproduces the old score for one
> transition cycle. Recalibrate `--fail-under` thresholds.

| ID | Rule | Points | How it's checked |
|----|------|-------:|------------------|
| `help` | `--help` exits 0 with real content | 12 | Runs `--help` (fallback `-h`); partial if content prints but exit is non-zero |
| `help-quality` | Help documents usage, options, examples | 4 | Help text contains a usage line, options, and an example (denials like `no examples are provided` earn nothing) |
| `version` | `--version` machine-checkable | 8 | Exit 0 (4) + parseable semver (2) + on stdout (2) |
| `structured-output` | Structured output offered (`--json`/`--jsonl`/`--ndjson`) | 12 | Judged from `--help` advertising a whole flag token (`--jsonpath` doesn't count, and neither does a denial attached to the flag like `does not support --json`; a description like `--quiet` does not print progress still advertises `--quiet`) — pipefit never executes a bare `--json`; partial for a non-denied mention of JSON/`--output` (a denial like `does not support --json` earns nothing) |
| `exit-codes` | Invalid usage fails loudly; codes documented | 12 | Invalid flag must exit non-zero (9); exit codes documented in `--help` (3; saying they are not documented earns nothing) |
| `actionable-errors` | Errors say what to do next | 8 | Invalid-flag message names the problem / points at `--help` |
| `no-ansi` | No ANSI codes when stdout is not a TTY | 8 | No escape sequences on stdout or stderr of any probe (help, version, invalid flag, fallbacks) |
| `headless` | Headless-safe, no prompts | 8 | No probe hangs with stdin closed; partial if prompt-like text appears |
| `stream-hygiene` | Help to stdout, errors to stderr | 4 | Stream placement of help and error output |
| `speed` | Starts fast (`--help` under 1s) | 4 | Timed `--help` probe; partial under 3s |
| `noninteractive-switch` | Unattended use documented | 5 | `--yes`/`--no-input`/... on an option line, or a non-denied "never prompts" / "no confirmation needed" statement ("no confirmation flag" earns nothing); partial for `--force`/`--no-pager` |
| `color-control` | Color can be turned off | 3 | `--no-color` / `NO_COLOR` documented (a denial like `NO_COLOR is ignored` earns nothing) |
| `verbosity-control` | Output volume controllable | 3 | `--quiet`/`--silent` and `--verbose` advertised |
| `command-surface` | Command surface discoverable | 3 | Subcommands listed with descriptions, or usage line shows the operand |
| `docs-discoverability` | Docs discoverable | 3 | Examples + environment/config/docs-link signal classes (denied mentions like `environment variables are ignored` earn nothing) |
| `help-economy` | Help is token-lean | 3 | Default `--help` ≤ ~4.5k chars full marks; agents pay tokens per line |

Grades: **A** ≥ 90 · **B** ≥ 75 · **C** ≥ 60 · **D** ≥ 40 · **F** < 40.
Grades describe automation-friendliness at probe time, nothing more.
A human-first TUI can be a wonderful tool and still grade low here —
that's information, not an insult.

### Measured scores

Real local measurements (Linux x86_64, 2026-12-26, pipefit v0.2.0,
ruleset v2; v1 score alongside for transition). The point is the
rubric, not a ranking — a low score means "designed for humans
first", and several of these are superb tools.

| CLI | v2 | Grade | v1 |
|-----|---:|-------|---:|
| `pipefit` (self-check) | 100 | A | 100 |
| `fixtures/good-cli.sh` (reference fixture) | 100 | A | 100 |
| `rg` (ripgrep 14.1.0) | 90 | A | 100 |
| `jq` (1.7) | 89 | B | 100 |
| `node` (v24.22.1) | 84 | B | 91 |
| `make` (GNU 4.3) | 82 | B | 91 |
| `curl` (8.5.0) | 79 | B | 91 |
| `grep` (GNU 3.11) | 79 | B | 85 |
| `tar` (GNU 1.35) | 78 | B | 85 |
| `ls` (GNU coreutils 9.4) | 76 | B | 85 |
| `awk` (GNU 5.2.1) | 76 | B | 85 |
| `ffmpeg` | 74 | C | 85 |
| `python3` (3.12.3) | 73 | C | 84 |
| `sed` (GNU 4.9) | 73 | C | 84 |
| `git` (2.43.0) | 70 | C | 84 |
| `gcc` (13.3.0) | 70 | C | 84 |
| `zip` (Info-ZIP) | 66 | C | 82 |
| `npm` (10.9.4) | 63 | C | 74 |
| `ssh` | 58 | D | 73 |
| `openssl` | 54 | D | 67 |
| `unzip` | 48 | D | 54 |
| `fixtures/bad-cli.sh` (deliberately broken) | 30 | F | 35 |

Reproduce with `pipefit probe rg jq node curl ls git` (leaderboard)
or `pipefit probe <cli> --json`. Common v2 point losses: no `--json`,
exit codes undocumented, no `--yes`/non-interactive story, and
manual-sized `--help` (ripgrep's is 71 KB — great docs, expensive
context).

## Machine-readable output and CI gates

`--json` prints one JSON object: tool, version, target, score, grade, a
`checks` array (per-rule `id`, `name`, `score`, `max`, `status`, `detail`,
`fix`) and a `probes` array (args, exit code, elapsed ms, timeout/truncation). Pipe it into `jq`, a dashboard, or your own gate:

```sh
pipefit probe my-tool --json | jq '.score'
```

Use `--fail-under` as a CI gate — pipefit exits non-zero when the score is
below the threshold, so regressions fail the build:

```sh
pipefit probe ./target/release/my-tool --fail-under 80
```

Every value option also accepts the `--flag=value` form
(`--fail-under=80`, `--lang=zh`, …); boolean switches reject a value
(`--json=true` is a usage error), a flag-like token is never swallowed
as an option value (`--badge --json` is a usage error, not a badge
file named `--json` — write `--badge=--json` if you really mean that
filename), unknown short flags are usage errors rather than probe
targets, and extra arguments are never silently ignored.

Or use the GitHub Action ([on the GitHub Marketplace](https://github.com/marketplace/actions/pipefit-is-your-cli-automation-ready)) — it downloads and SHA-256-verifies the
prebuilt binary, probes, writes a job summary, and gates:

```yaml
# .github/workflows/ci.yml
- uses: xiaoyuzhou21/pipefit@v0.2.47
  with:
    command: ./target/release/my-tool
    fail-under: "80"
    badge-path: badge.svg   # optional
```

Outputs: `score`, `grade`, `json-path`.

Local pre-commit hook for skill packs: [docs/pre-commit.md](pre-commit.md). GitHub Actions / GitLab CI templates for the whole vet family: [guardvet CI template pack](https://github.com/xiaoyuzhou21/guardvet/tree/main/examples/ci). `command` may list several
CLIs for a leaderboard. Track regressions against a committed
baseline report:

```sh
pipefit probe ./my-tool --json > pipefit-baseline.json   # once, commit it
pipefit probe ./my-tool --baseline pipefit-baseline.json --fail-on-regression
```

With `--json --baseline <file>`, stdout stays a single JSON
document: the diff is embedded as a `baseline` object
(`score`, `delta`, `regressed`, `check_changes`).

Exit codes: `0` = OK / gate passed; `1` = check or gate failed
(score below `--fail-under`, skill validation errors, verify mismatch);
`2` = usage error (unknown flag/command) or the target could not be
started (binary not found, not executable, …).

## Badge

Generate a self-contained SVG badge with your score and commit it, or
regenerate it in CI:

```sh
pipefit badge my-tool --out badge.svg
```

```markdown
![pipefit score](badge.svg)
```

The badge is a static file — no third-party service, no tracking, works
offline and in private repos.

Prefer a dynamic shields.io badge? Generate an endpoint JSON, commit
or publish it (e.g. to GitHub Pages / a gist), and point shields at it:

```sh
pipefit badge my-tool --endpoint pipefit-endpoint.json
```

```markdown
![automation-ready](https://img.shields.io/endpoint?url=https://example.com/pipefit-endpoint.json)
```

Badge spec (fields, color bands, honest-use notes) and a real
self-probe example: [docs/skill-lint-rules.md](skill-lint-rules.md)
· [examples/badge/](../examples/badge/). A badge is a snapshot from
generation time, not live proof — gate in CI with `--fail-under`
and link both.


---

## 快速开始

从 [v0.2.47 Release](https://github.com/xiaoyuzhou21/pipefit/releases/tag/v0.2.47)
下载对应平台的预构建二进制，先用 Release 里的 `SHA256SUMS.txt` 校验
（`sha256sum -c SHA256SUMS.txt`，macOS 用 `shasum -a 256 -c SHA256SUMS.txt`），
解压后把 `pipefit`（Windows 为 `pipefit.exe`）放进 `PATH`：

| 平台 | 资产 |
|---|---|
| Linux x86_64 | `pipefit-v0.2.47-x86_64-unknown-linux-gnu.tar.gz` |
| Linux arm64 | `pipefit-v0.2.47-aarch64-unknown-linux-gnu.tar.gz` |
| macOS Apple Silicon（arm64） | `pipefit-v0.2.47-aarch64-apple-darwin.tar.gz` |
| macOS Intel（x86_64） | `pipefit-v0.2.47-x86_64-apple-darwin.tar.gz` |
| Windows x86_64 | `pipefit-v0.2.47-x86_64-pc-windows-msvc.zip` |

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

满分 100，共十六条检查（评分口径 v2，v0.2.0 起）。每条规则都只靠安全探测判定（见[安全边界与信任](security.md)），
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
- uses: xiaoyuzhou21/pipefit@v0.2.47
  with:
    command: ./target/release/my-tool
    fail-under: "80"
    badge-path: badge.svg   # 可选
```

输出：`score`、`grade`、`json-path`。

本地 pre-commit 技能包钩子见 [docs/pre-commit.md](pre-commit.md)；GitHub Actions / GitLab CI 全家桶模板见 [guardvet 守验 CI 模板包](https://github.com/xiaoyuzhou21/guardvet/tree/main/examples/ci)。`command` 可写多个 CLI 出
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
[docs/skill-lint-rules.md](skill-lint-rules.md) ·
[examples/badge/](../examples/badge/)。徽章是生成时刻的快照，
不是实时证明——CI 里用 `--fail-under` 做门禁，两者并排链接。

