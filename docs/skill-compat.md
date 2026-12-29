# Skill 兼容性测试：用例格式、skill.lock 与触发回归模拟 / Skill compatibility testing

pipefit 从「静态 lint」向「Skill 兼容性测试」走的第一步：可版本化的
触发测试用例、发布锁定文件、以及基于宿主清单可见性的离线触发回归
模拟。规范版本：用例 `pipefit-skill-tests/1`、锁定
`pipefit-skill-lock/1`、模拟器 `lexical/1`。

First step from static lint toward Skill compatibility testing:
versioned trigger test cases, a release lock file, and offline
trigger-regression simulation over host listing visibility.
Formats: cases `pipefit-skill-tests/1`, lock
`pipefit-skill-lock/1`, simulator `lexical/1`.

> **诚实边界 / Honest boundary**：模拟是离线词法模拟——先按宿主清单
> 规则（单条上限、总预算，见 [compatibility.md](compatibility.md)）
> 算出每个 skill 实际可见的描述文本，再算 prompt 与可见文本的词
> 重叠。它不运行 Claude Code、Codex 或任何模型，模拟通过率
> **不是**实测宿主触发率。它的用途是回归检测：描述改动、截断切掉
> 触发词、预算挤压让描述消失时，模拟率先掉下来。
>
> The simulation is offline and lexical: host listing rules
> (per-skill cap, total budget) decide what description text is
> visible, then prompt/listing token overlap is scored. It runs
> no host and no model; the simulated rate is **not** a measured
> trigger rate. Its job is regression detection.

## 用例格式 / Test case format (`pipefit-skill-tests/1`)

```yaml
format: pipefit-skill-tests/1   # 可选 optional
version: 1                      # 可选，必须为 1 optional, must be 1
cases:
  - id: csv-zh                  # 可选，默认 case-N optional
    prompt: "帮我检查这个 CSV"    # 必填 required
    expect_skill: csv-review    # 必填；none/null/~ = 期望不触发
    lang: zh                    # 可选，记入报告 optional
    host: both                  # 可选 claude-code|codex|both
  - prompt: "明天天气怎么样"
    expect_skill: none
```

- 也可以省略 `cases:` 头、直接写顶层列表。未知键、重复键、缺
  `prompt`/`expect_skill` 都是用法错误（退出码 2），不猜测。
- A bare top-level list is accepted. Unknown/duplicate keys and
  missing required fields are usage errors (exit 2), never guessed.
- 解析器是刻意的 YAML 子集（零依赖）：标量、引号转义与注释按宿主
  YAML 口径解码；锚点/别名/嵌套结构不在子集内。
- Deliberate YAML subset (zero dependencies): scalars, quoted
  escapes and comments decode the host-YAML way; anchors/aliases/
  nested structures are out of subset.

## 运行 / Running

```sh
pipefit skill test ./skills/csv-review ./skills/image-compress \
  --cases skill-tests.yaml            # 默认双宿主 both hosts
pipefit skill test skills/* --cases skill-tests.yaml --host codex
pipefit skill test skills/* --cases skill-tests.yaml --json > report.json
# 回归门禁：与上次报告比，任一 skill 模拟率下降即失败
pipefit skill test skills/* --cases skill-tests.yaml \
  --baseline report.json --fail-on-regression
```

- 每个用例在每个宿主上各跑一次；用例级 `host:` 可收窄。
- 预测规则（`lexical/1`）：prompt 分词（ASCII 词 + CJK 二元组），
  与「skill 名 + 宿主可见描述文本」求覆盖率；最高分 ≥ 0.15 且
  严格高于第二名才算预测触发，并列第一 = 歧义、预测不触发。
  被预算挤出清单（omitted）的 skill 宿主连名字都不展示，
  不计分、不能触发；name-only（描述被挤掉、名字还在）仍可
  按名字匹配。
- 报告含每用例期望/预测/分数/清单状态（visible / truncated /
  shortened / name-only / omitted），以及每（宿主, skill）模拟
  触发通过率——这就是兼容性矩阵的一行数据。
- 退出码：全过 0；有用例失败或回归门禁触发 1；用法错误 2；
  文件读写失败 3。
- Each case runs once per host (case-level `host:` narrows it).
  Prediction (`lexical/1`): prompt tokens (ASCII words + CJK
  bigrams) scored by coverage against name + host-visible
  description; top score ≥ 0.15 and strictly above the runner-up
  predicts a trigger, a tie predicts none. An omitted skill
  (squeezed out of the listing entirely) shows neither
  description nor name, so it scores zero and cannot trigger;
  a name-only skill may still match on its name. Reports carry
  per-case expect/predicted/score/listing status and per-(host,
  skill) simulated rates — one compatibility-matrix row each.
  Exit codes: 0 pass, 1 case failure or regression gate,
  2 usage, 3 IO.

`--context <200k|1m|unknown>` 按宿主上下文窗口算清单总预算，
用来模拟「skill 装多了之后谁的描述先被挤掉」。

`--context` sizes the listing budget by host context window, to
simulate whose description gets squeezed out as skills pile up.

## skill.lock 锁定文件 / Lock file (`pipefit-skill-lock/1`)

```sh
pipefit skill lock ./my-skill --cases skill-tests.yaml  # 生成
pipefit skill lock --check ./my-skill --cases skill-tests.yaml
```

```yaml
format: pipefit-skill-lock/1
name: csv-review
pipefit: 0.2.37
rules: skill-lint/1 + listing (2026-12 public docs) + sim lexical/1
platforms: [claude-code, codex]
allowed-tools: [Read]
cases-sha256: <用例文件哈希>
last-test: "cases=6 passed=6 hosts=claude-code,codex sim=lexical/1"
files:
  - path: SKILL.md
    sha256: <...>
    bytes: 318
```

- 锁定内容：全部文件哈希（排序、排除 `.git/` 与 skill.lock 本身）、
  规则版本、支持平台、`allowed-tools` 权限面、用例文件哈希、
  最近一次模拟测试摘要。无时间戳：同文件夹同选项逐字节相同，
  CI 里 lock 出现 diff 就意味着 skill 在锁定后变过。
- `--check` 报告漂移：`changed:` / `missing:` / `added:`，以及
  单独一行的 `allowed-tools` 权限变化（扩权不能藏在哈希变化里）。
  有漂移退出码 1，无漂移 0。
- `skill lock` 本身不因模拟用例失败而失败——失败如实记进
  `last-test`，不藏。
- 路径/name 若含 YAML 会误读的形态（` #` 注释尾、引号开头、
  首尾空格、控制字符），写 lock 时自动加引号转义，保证新写的
  lock 能通过自己的 `--check`；普通路径保持裸写，旧 lock 不变。
  `--check` 对重复路径、畸形 sha256、缺 bytes/name 的 lock
  直接报错，不静默放行。
- Locks every file hash (sorted, `.git/` and the lock itself
  excluded), rule versions, platforms, the `allowed-tools`
  permission surface, the cases-file hash, and the last simulated
  test summary. No timestamps: identical input, byte-identical
  lock. `--check` reports `changed:`/`missing:`/`added:` drift
  plus a dedicated `allowed-tools` line so permission widening
  cannot hide inside a hash change. Locking records test
  failures in `last-test` instead of hiding or blocking on them.
  Paths/names YAML would misread (` #` comment tails, leading
  quotes, surrounding spaces, control characters) are quoted on
  write so a fresh lock passes its own `--check`; plain paths
  stay plain and old locks are unchanged. A lock with duplicate
  paths, a malformed sha256, or missing bytes/name is rejected,
  never silently passed.

## 兼容性矩阵 / Compatibility matrix

矩阵骨架与填写方法见 [compatibility.md](compatibility.md) 的
「触发兼容性矩阵」一节：每行是（宿主, 模型, 语言）下的一次
`skill test --json` 结果。真实宿主/模型实测行与离线模拟行分开
标注，模拟数据不冒充实测。

Matrix skeleton and fill-in method: see the trigger
compatibility matrix section in
[compatibility.md](compatibility.md). Simulated rows and real
host/model rows are labelled separately; simulation never poses
as measurement.

## 示例 / Example

[examples/skill-compat/](../examples/skill-compat/)：两个 skill、
一份中英用例、一个已生成的 skill.lock，10/10 模拟用例通过。
