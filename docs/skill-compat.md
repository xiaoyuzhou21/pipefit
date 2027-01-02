# Skill 兼容性测试：用例格式、skill.lock 与触发回归模拟 / Skill compatibility testing

pipefit 从「静态 lint」向「Skill 兼容性测试」走的第一步：可版本化的
触发测试用例、发布锁定文件、以及基于宿主清单可见性的离线触发回归
模拟。规范版本：用例 `pipefit-skill-tests/1`、锁定
`pipefit-skill-lock/1`、模拟器 `lexical/1`、真实宿主记录
`pipefit-host-run/1`。

First step from static lint toward Skill compatibility testing:
versioned trigger test cases, a release lock file, and offline
trigger-regression simulation over host listing visibility.
Formats: cases `pipefit-skill-tests/1`, lock
`pipefit-skill-lock/1`, simulator `lexical/1`, real host
records `pipefit-host-run/1`.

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
pipefit: 0.2.48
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
  有漂移退出码 1，无漂移 0。`allowed-tools` 的各种写法
  （空格/逗号分隔、内联列表含引号条目、YAML 块列表）按同一
  解析口径读，校验警告与 lock 记录不会因写法不同而漏报权限。
  frontmatter 的键本身带引号（`"allowed-tools": Bash`、
  `'name': demo`）在 YAML 里与裸键是同一字段，各命令同样
  按同一字段读，不会把权限藏在引号键后面。显式键
  （`? allowed-tools` 下一行 `: Bash`）与 flow mapping
  （`{name: demo, allowed-tools: Bash}`，可跨行）同理：
  宿主的 YAML 解析器读到的是同一份声明，校验警告与 lock
  记录按同一字段读，权限藏不进这两种写法后面；同一字段
  换写法重复出现仍算重复（PF-SKILL-E021），显式键缺
  `: value` 行、flow mapping 没闭合仍报 PF-SKILL-E020，
  不猜测。`skill fix` 不逐字段改写 flow mapping，会明确
  拒绝并请先改成块式 `key: value` 行。键前的 YAML 节点
  属性同理：锚点（`&a allowed-tools: Bash`）、标签
  （`!!str allowed-tools: Bash`、`! allowed-tools: Bash`、
  `!<tag:yaml.org,2002:str> allowed-tools: Bash`）或两者
  任意顺序组合、以及整个 flow mapping 前的属性
  （`&a {allowed-tools: Bash}`），宿主读到的都是同一字段，
  校验警告与 lock 记录同样按同一字段读；值前的标签
  （`name: !!str demo`、`allowed-tools: !!seq [Bash]`）
  不算值的一部分。锚点/别名作值仍报 PF-SKILL-E020——
  别名引用的内容不在支持子集内，不猜测。列表项前的属性
  同理不算工具：`- !!str Bash`、`[&a Bash]` 记录的都是
  `Bash`，属性本身不会被记进 lock 冒充授予的工具。YAML
  注释也不是内容：块列表项后的注释（`- Bash # shell`）、
  块标量头后的注释与缩进指示符（`allowed-tools: | # tools`、
  `|2`、`>-2`）、多行 flow mapping 里的注释行，都按宿主
  的读法处理，注释里的词不会被记成授予的工具，改注释
  也不算权限漂移；引号内与块标量正文里的 `#` 仍是字面
  内容。
  YAML null 也不是工具：`allowed-tools: ~`、`- null`、
  `[NULL, Read]` 什么都不记（null 标量报「存在但为空」，
  同 `[]`），带引号的 `"~"`/`"null"` 列表项是字符串、
  原样保留；单项引号 flow 条目（`["Bash # x"]`）与
  块列表里的同一条目一样只记一条，不拆开、不误报
  不受限 shell。映射或嵌套列表不是工具列表：
  `allowed-tools: {Bash: true}`、键下的块映射、
  `- name: Bash`、`[[Bash]]`、`- - Bash` 什么都不记，
  校验会警告其形状（PF-SKILL-W029）并提示改写成
  字符串或字符串列表，不会把标点拆成虚构的工具记进
  lock，也不会误报不受限 shell。布尔或数字条目也不是
  工具名：`allowed-tools: true`、`- 42`、`[1.5, Read]`
  里的布尔/数字什么都不记，校验会警告（PF-SKILL-W029）
  并提示工具名写成字符串；带引号的 `"true"`/`"42"` 或
  显式 `!!str` 标签是字符串、原样保留，`yes`/`no` 在
  YAML 1.2 里也是字符串，同样保留。必填的 `name`/
  `description` 同样必须是 YAML 字符串：`name: true`
  （哪怕文件夹就叫 `true`）、`name: [demo]`、列表或
  映射形态的 `description:`（哪怕折叠文本里有触发语）
  此前零发现通过，现在报 PF-SKILL-E023/E025 并提示
  改成纯文本或加引号；带引号、`!!str`、块标量与折叠
  纯文本写法是字符串，不受影响。可选字段同理按形状查：
  字符串字段写成布尔/数字/列表（`license: true`、
  `model: 42`）报 PF-SKILL-W029，规范字符串字段
  `compatibility` 写成非字符串报 PF-SKILL-E029；
  `metadata`/`hooks` 必须是映射（写成列表或纯字符串
  会警告），`tags`/`paths` 可为字符串或字符串列表，
  且列表条目也必须是字符串（`tags: [42, true]`、
  `paths: [[src]]`、`[~]` 会警告；引号条目按解码后
  的字符串判，`tags: ["42"]` 是标签 `42`）；
  布尔字段带引号（`user-invocable: "false"`）是字符串
  不是布尔值，同样警告——宿主可能忽略它、也可能把
  非空字符串当真。列表形态的 `license` 不再顺带误报
  「引用的文件不在包里」。`homepage`/`repository`/
  `shell` 写成空值（`repository: ""`、光秃秃的
  `homepage:`）同样警告「存在但为空」，空值或非字符串
  的来源也不算已声明来源——声称官方的 skill 不能靠
  一个空 `repository` 把仿冒警告（PF-SKILL-W046）堵住。
  「存在但为空」现覆盖全部已知可选字段：`author: ""`、
  `tags: []`/`[""]`、光秃秃的 `tags:`、`paths: []`/`[""]`、
  `metadata: {}`/`hooks: {}` 同样警告（PF-SKILL-W029），
  不再零发现通过。来源字段还要长得像来源：
  `repository: x`、`homepage: notaurl` 这类裸词同样警告，
  也不算已声明来源（https URL、`git@host:owner/repo`、
  `owner/repo` 简写才算）。`metadata` 是映射还不够：
  规范把它定义为字符串到字符串的映射，条目也必须是
  字符串——`count: 42`、`flag: true`、光秃秃的 `empty:`、
  列表或嵌套映射的值、数字键同样警告（PF-SKILL-W029），
  块与 flow 两种写法都查；带引号或 `!!str` 的值、
  多词纯文本（`note: 42 things`）是字符串，不受影响。
  `hooks` 的值本就是映射与列表，不查条目。
  The same holds for an explicit key (`? allowed-tools` with
  `: Bash` on the next line) and a flow mapping
  (`{name: demo, allowed-tools: Bash}`, possibly spanning
  lines): the host YAML parser reads the same declaration,
  so the lint warning and the lock record read the same
  field and a grant cannot hide behind either spelling.
  One field in two spellings is still a duplicate
  (PF-SKILL-E021); an explicit key without its `: value`
  line and an unclosed flow mapping still report
  PF-SKILL-E020, never a guess. `skill fix` refuses to
  rewrite a flow mapping field-by-field and asks for block
  `key: value` lines first.
  The same holds for YAML node properties before a key: an
  anchor (`&a allowed-tools: Bash`), a tag
  (`!!str allowed-tools: Bash`, `! allowed-tools: Bash`,
  `!<tag:yaml.org,2002:str> allowed-tools: Bash`), both in
  either order, and a property before the whole flow mapping
  (`&a {allowed-tools: Bash}`) all read as the same field
  the host loads, in the lint warning and the lock record
  alike; a tag before the value (`name: !!str demo`,
  `allowed-tools: !!seq [Bash]`) is not part of the value.
  An anchor/alias as the value still reports PF-SKILL-E020 —
  what an alias references is outside the supported subset,
  never a guess. A property before a list item is not a tool
  either: `- !!str Bash` and `[&a Bash]` both record `Bash`,
  never the property itself as a granted tool in the lock.
  A YAML comment is not content either: a comment after a
  block-list item (`- Bash # shell`), a comment or
  indentation indicator on a block-scalar header
  (`allowed-tools: | # tools`, `|2`, `>-2`), and a comment
  line inside a multi-line flow mapping all read the way the
  host reads them — comment words are never recorded as
  granted tools and editing a comment is not permission
  drift; a `#` inside quotes or block-scalar content stays
  literal.
  A YAML null is not a tool either: `allowed-tools: ~`,
  `- null`, and `[NULL, Read]` record nothing (a null
  scalar warns present-but-empty, like `[]`), while a
  quoted `"~"`/`"null"` list item is a string and stays;
  a lone quoted flow item (`["Bash # x"]`) records the
  same single entry as the block-list spelling, never
  split apart with a false unrestricted-shell warning.
  A mapping or nested list is not a tool list either:
  `allowed-tools: {Bash: true}`, a block mapping under
  the key, `- name: Bash`, `[[Bash]]` and `- - Bash`
  record nothing, and validate warns about the shape
  (PF-SKILL-W029) instead of splitting its punctuation
  into invented tools in the lock or raising a false
  unrestricted-shell warning. A boolean or number entry
  is not a tool name either: the boolean/number in
  `allowed-tools: true`, `- 42` and `[1.5, Read]` records
  nothing and validate warns (PF-SKILL-W029) to write tool
  names as strings; a quoted `"true"`/`"42"` or an
  explicit `!!str` tag is a string and stays, and so do
  `yes`/`no`, which are strings under YAML 1.2. The required
  `name`/`description` must be YAML strings too:
  `name: true` (even in a folder named `true`),
  `name: [demo]`, and a list/mapping `description:` (even
  when its folded text contains a trigger phrase) used to
  validate with zero findings and now report
  PF-SKILL-E023/E025, telling the author to write plain
  text or quote it; quoted, `!!str`-tagged, block-scalar
  and folded-plain spellings are strings and stay clean.
  Optional fields are shape-checked the same way: a string
  field written as a boolean/number/list (`license: true`,
  `model: 42`) warns PF-SKILL-W029, and the spec string
  field `compatibility` written as a non-string reports
  PF-SKILL-E029; `metadata`/`hooks` must be mappings (a
  list or plain string warns), `tags`/`paths` may be a
  string or a list of strings whose entries are strings
  too (`tags: [42, true]`, `paths: [[src]]` and `[~]`
  warn; a quoted entry is judged decoded, so
  `tags: ["42"]` is the tag `42`), and a quoted boolean field
  (`user-invocable: "false"`) is a string, not a boolean,
  and warns too — a host may ignore it or read a non-empty
  string as truthy. A list-shaped `license` no longer also
  reports a missing license file. An empty
  `homepage`/`repository`/`shell` (`repository: ""`, a bare
  `homepage:`) warns present-but-empty too, and an empty
  or non-string source does not count as a declared
  source — a skill claiming to be official cannot silence
  the impersonation warning (PF-SKILL-W046) with an empty
  `repository`. Present-but-empty now covers every known
  optional field: `author: ""`, `tags: []`/`[""]`, a bare
  `tags:`, `paths: []`/`[""]` and `metadata: {}`/`hooks: {}`
  warn too (PF-SKILL-W029) instead of passing silently.
  A source field must also be shaped like a source: a bare
  word (`repository: x`, `homepage: notaurl`) warns and does
  not count as a declared source either — an https URL, a
  `git@host:owner/repo` remote or `owner/repo` shorthand
  does. A mapping shape is not enough for `metadata`
  either: the spec defines it as a string-to-string map, so
  its entries must be strings too — `count: 42`,
  `flag: true`, a bare `empty:`, a list or nested-mapping
  value and a numeric key warn (PF-SKILL-W029) in both the
  block and flow spellings, while a quoted or `!!str`-
  tagged value and multi-word plain text (`note: 42
  things`) are strings and stay clean. `hooks` values are
  mappings and lists by design and are not entry-checked.
- `skill lock` 本身不因模拟用例失败而失败——失败如实记进
  `last-test`，不藏。
- 来源锁定（可选字段，旧 lock 无此段照常解析）：`source-repository`
  / `source-commit` / `source-skill-path` 在 git 检出内自动探测
  （只读解析 `.git`，不执行 `git`；远程 URL 的 userinfo 会剥掉，
  带 token 的 remote 不会把凭据写进 lock），`source-version` 取
  frontmatter `version:`。`dependencies: [...]`、`network:
  none|optional|required`、`remote-resources:`（`url` + `sha256`
  逐条）是作者声明：手写进 lock 一次，重新 lock 时保留。
  `--check` 对当前能探测到的来源字段报漂移：仓库/路径/版本
  变了算漂移失败；commit 变了只提示不失败——lock 提交进自己
  仓库后 HEAD 必然前进，内容由文件哈希锁定，commit 只是来源
  记录。探测不到（如解压副本无 `.git`）不假报漂移、也不假称
  已验证。
  远程资源哈希只校验形状、永不联网抓取核对——pipefit 不联网。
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
  cannot hide inside a hash change. Every `allowed-tools`
  spelling (space/comma separated, inline list with quoted
  entries, YAML block list) is read through one parser, so
  lint warnings and the lock record cannot miss a permission
  because of how it was spelled. A quoted frontmatter key
  (`"allowed-tools": Bash`, `'name': demo`) is the same field
  as the bare key in YAML and is read that way on every
  surface. Locking records test
  failures in `last-test` instead of hiding or blocking on them.
  Source pinning (optional fields; old locks parse unchanged):
  `source-repository`/`source-commit`/`source-skill-path` are
  auto-detected inside a git checkout by parsing `.git` read-only
  (`git` is never executed; URL userinfo is stripped so a tokened
  remote cannot leak credentials into a committed lock), and
  `source-version` comes from frontmatter `version:`.
  `dependencies`, `network: none|optional|required`, and
  `remote-resources` (`url` + `sha256` each) are author
  declarations: hand-edit once, re-locking preserves them.
  `--check` reports drift on source fields detectable now:
  repository/path/version changes fail; a moved commit is a note,
  not a failure — a lock committed to its own repo can never
  contain the commit that adds it, and content is pinned by file
  hashes. Undetectable fields are neither false-flagged nor
  claimed verified. Remote hashes are shape-validated only
  and never fetched — pipefit does not use the network.
  Paths/names YAML would misread (` #` comment tails, leading
  quotes, surrounding spaces, control characters) are quoted on
  write so a fresh lock passes its own `--check`; plain paths
  stay plain and old locks are unchanged. A lock with duplicate
  paths, a malformed sha256, or missing bytes/name is rejected,
  never silently passed.

### 审计钉与回归新鲜度 / Audit pin & regression freshness

```sh
# 钉宿主/模型/权限/网络 + 真实回归摘要（host-run 记录汇总）
pipefit skill lock ./my-skill --cases skill-tests.yaml \
  --regression host-run.yaml --permission-mode read-only \
  --network-mode offline
# 查漂移：规则变化、agent/model 不符、回归证据过期都失败（退出 1）
pipefit skill lock --check ./my-skill --agent codex \
  --model <model> --max-regression-age-days 30
```

lock 审计段记录 pipefit 版本、规则版本、用例哈希、agent/model
（及版本）、权限/网络模式、运行环境（os/arch）与回归摘要
（宿主/版本/模型/日期/runs/passed/记录文件哈希/结果哈希）。
`--check`：规则变化算漂移，pipefit 版本变化只提示；给了
`--agent/--model/--agent-version` 期望时 lock 没记录或不符都
算漂移；给了 `--max-regression-age-days` 时回归缺失、无日期、
未来日期或超龄都算漂移。声明字段重新 lock 时保留；旧 lock
无审计段照常解析。回归摘要是记录汇总、不是重跑宿主——pipefit
不验证那次运行真的发生过，只校验形状与新鲜度。

The audit block pins pipefit/rules versions, cases hash,
agent/model (+versions), permission/network modes, environment
(os/arch) and a regression summary (host/version/model/date/
runs/passed/record-file hash/result hash). `--check` fails on
rules drift, on agent/model mismatch when expectations are
given, and on missing/undated/future/stale regression evidence
when a max age is required; a pipefit version change alone is a
note. Declared fields survive re-locking; old locks parse
unchanged. The regression summary summarizes a record, it does
not re-run the host.

## 一键接入 / One-command init

```sh
pipefit init                 # static：只静态检查
pipefit init --mode sim      # 静态 + 离线模拟
pipefit init --mode host     # 真实宿主回归（生成即禁用，仅自托管）
pipefit skill test ./skills/my-skill --cases skill-tests.yaml
```

生成 `.github/workflows/pipefit.yml`（含 SARIF 上传接线）、
`skill-tests.yaml`、`.pre-commit-config.yaml`、`pipefit.toml`
与探测到的 skill 的 `skill.lock`。已有文件默认跳过不覆盖，
`--force` 才覆盖；多 skill 仓库 workflow 用 matrix 全覆盖。
host 模式涉及登录状态、模型额度与本机工具权限，生成的工作流
默认禁用，只应在自托管 runner 上手动启用，普通公共 CI 不要跑。

Generates the workflow (SARIF upload wired), cases, pre-commit,
team config and the detected skill's `skill.lock`; existing
files are skipped unless `--force`. Host mode ships disabled —
enable it only on a self-hosted runner, never in public CI.

## 真实宿主记录与偏差对比 / Host-run records & deviation (`pipefit-host-run/1`)

模拟的校准靠真实数据：把 skill 装进真实宿主、原样发送用例
prompt、逐条记录实际触发结果，再与模拟预测对比。记录格式
（宿主/宿主版本/模型[/模型版本]/日期/用例[/prompt/期望]/
实际触发[/工具调用/结果是否符合预期]，必填缺一报错）、采集
规程与偏差分类（`agree` / `sim-overpredict` /
`sim-underpredict` / `wrong-skill`）见
[compatibility.md](compatibility.md) 的「真实宿主记录格式」
一节；模板在
[examples/skill-compat/host-run.template.yaml](../examples/skill-compat/host-run.template.yaml)
（模板全注释，照抄运行会报错，不会被误当实测数据）。

```sh
# 先生成填空骨架（模板不是数据，未填占位会被解析器拒绝）
pipefit skill test ./skills/* --cases skill-tests.yaml \
  --record host-run.yaml
pipefit skill test ./skills/* --cases skill-tests.yaml \
  --host-run host-run.yaml            # 偏差报告（默认只报告）
pipefit skill test ./skills/* --cases skill-tests.yaml \
  --host-run host-run.yaml --fail-on-deviation   # CI 门禁
# 记录也可 JSON 导入：--host-run host-run.json（同一套校验）
```

- 偏差 = 模拟预测 vs 宿主实测；宿主是否符合用例期望另记
  `host_pass`。JSON 报告的 `host_run` 对象带逐行记录与四类
  计数，来源标明 host-run，与模拟行分开。
- 记录中本次模拟没有的（用例， 宿主）标 `unmatched` 保留，
  不静默丢弃；积累文件可以包含本次没跑的用例。
- 默认 pipefit 不运行宿主、不产生实测数据；没有真实运行证据
  就没有 host-run 行，不编造。显式 `--host-exec` 时 pipefit
  亲自调用本机宿主生成记录（见下节），来源标明 host-exec。

Calibration needs real data: install the skills into a real
host, send case prompts verbatim, record what actually
triggered, then compare against the simulation. Record format
(host / host version / model / date / case / actual skill —
any missing field is an error), collection protocol, and
deviation classes (`agree` / `sim-overpredict` /
`sim-underpredict` / `wrong-skill`) are in
[compatibility.md](compatibility.md); the template is
[examples/skill-compat/host-run.template.yaml](../examples/skill-compat/host-run.template.yaml)
(fully commented, so running it as-is errors instead of posing
as measurement). Deviation is sim-vs-host; `host_pass` tracks
host-vs-expectation separately. The JSON `host_run` object
carries per-record rows and class counts, labelled host-run,
separate from simulated rows. Unmatched (case, host) records
are reported, never dropped. By default pipefit runs no host
and produces no measured data; without real run evidence there
are no host-run rows, and none are invented. Explicit
`--host-exec` (next section) drives the local host itself and
labels its rows host-exec.

## 自动宿主回归 / Automatic host regression (`--host-exec`)

`--host-exec claude-code|codex` 让 pipefit 亲自调用本机已安装、
已登录的宿主 CLI，逐条用例开新会话真跑，生成
`pipefit-host-run/1` 记录并直接输出模拟-真实偏差。这是全工具
唯一会运行真实宿主的路径，显式 opt-in，默认绝不触发；可能
消耗宿主模型额度，宿主也可能调用工具。

```sh
pipefit skill test ./skills/* --cases skill-tests.yaml \
  --host-exec codex --host-out host-run.yaml
pipefit skill test ./skills/* --cases skill-tests.yaml \
  --host-exec claude-code --host-model <id> --host-timeout 300
# 自备宿主/包装脚本：命令模板（{prompt} {cwd} {case_id} {model}，
# 无 {prompt} 时 prompt 追加为最后一个参数；不经 shell）
pipefit skill test ./my-skill --cases skill-tests.yaml \
  --host-exec codex --host-cmd '/opt/my-host run {prompt}'
```

- 隔离：每条用例/每次重复（`--host-repeat`）都在全新的临时
  工作区运行，隔离 HOME（`--host-isolated-home`）也每条全新，
  上一条用例写下的 `AGENTS.md`/`CLAUDE.md`、hooks 或对已装
  skill 的改删绝不污染下一条测量（独占创建、Unix 0700，预埋的
  symlink/目录绝不跟随复用；任何退出路径——含模板无效、宿主
  启动失败——都清理，宿主留下的只读文件也不挡清理），skill 复制进项目本地发现目录
  （Codex `.agents/skills/`、Claude Code `.claude/skills/`），
  原件不动（拷贝与打包同上限：1000 文件 / 50 MiB 总计 /
  10 MiB 单文件，另有深度上限；符号链接与特殊文件直接报错
  退出 3，绝不静默跳过装出残缺 skill）；stdin 关闭；单条超时（默认 180 秒）杀进程树（Unix 进程组 / Windows `taskkill /T`）；
  输出每流上限 1 MiB 并在记录 note 标注截断；Codex 固定
  `exec --json --ephemeral --ignore-user-config --ignore-rules
  -s read-only -- <prompt>`，Claude Code 用 `-p --output-format
  stream-json --verbose` 且不加任何权限绕过参数；以 `-` 开头的
  prompt 不会被宿主当 flag 解析（Codex 靠 `--` 结束选项解析，
  Claude Code 改用单参数 `--print=<prompt>` 绑定）。HOME 默认继承（保住宿主
  登录态）；`--host-isolated-home` 改临时 HOME，鉴权靠环境变量
  API key。隔离不只改 `HOME`：Windows 的 `USERPROFILE`/
  `APPDATA`/`LOCALAPPDATA` 与 `XDG_CONFIG_HOME` 等 XDG 目录
  一并重定向到临时 HOME 下，否则宿主仍会读到真实用户目录里的
  skill/hooks/登录态；环境变量隔不了的（如 macOS 钥匙串里
  可能存放的凭据）不在隔离范围内。`--host-bin` 指定宿主二进制路径（与 `--host-cmd`
  模板不能同用，模板已定义整条命令，同用直接退出 2 而非静默
  忽略；`--host-model` 与模板同用时模板须含 `{model}`，否则
  模型没传给宿主却会写进记录，同样退出 2。占位符单遍展开，
  prompt 里字面的 `{cwd}` 等文本原样到达宿主、不二次改写；
  模板里反斜杠只转义空白/引号/反斜杠本身，`C:\Users\me\claude.cmd`
  这类 Windows 路径的分隔符原样保留，不会被吃掉；Windows 上
  裸名宿主（默认 `claude`/`codex`）按 PATH+PATHEXT 解析，npm
  装的 `claude.cmd`/`codex.cmd` shim 能直接找到（CLI 探测与
  MCP `npx` 同样），当前目录与相对 PATH 项不搜，工作区里预埋的
  同名 shim 不会冒充真宿主；模板是
  `python3 host.py {prompt}`、`node cli.js {prompt}`、
  `python3 -m myhost {prompt}` 这类解释器+脚本时，版本探测问的
  是脚本本身，记录里的 `host_version` 是宿主的版本、不是
  Python/Node 的版本）。
- 判定：`actual_skill` 只认宿主事件流证据——Skill 工具调用、
  显式 skill 字段、或宿主真正打开/读出 `skills/<名>/SKILL.md` 内容（命令里只是 `ls`/`grep`/`echo` 提到该路径不算触发，只有 `cat`/`head` 等读文件命令才算）；无证据
  记 `none`，判定依据写进记录 note。工具调用、宿主版本、模型
  （宿主未报告且未给 `--host-model` 时如实记 unknown）一并入账。
  自定义模板宿主须输出 Claude stream-json、Codex `--json`
  JSONL，或纯文本协议行 `actual_skill: <名|none>` /
  `tool_call: <名>` / `model: <id>`。
- 退出码：实际触发≠期望退出 1（模拟预测对了也不放行）；
  `--fail-on-deviation` 另对模拟-真实偏差把关；宿主缺失、
  未登录、超时、宿主报错退出 3（环境失败，非触发判定），
  中英报错且绝不生成伪记录。Codex 先查 `login status` 快速
  失败（未登录时 `codex exec` 可能挂起）。`--host-out` 写出的
  记录可直接用 `--host-run` 回读对比：写盘前先自检往返解析
  与实测逐条相等（名为 `none` 的 skill、含逗号的工具名都
  不会被改义），且原子写盘（同目录临时文件+重命名），
  中途失败不会截断旧证据文件。

`--host-exec claude-code|codex` makes pipefit drive your locally
installed, logged-in host CLI itself: one fresh session per
case in a fresh isolated temp workspace per case/attempt
(and a fresh isolated HOME per case when requested, so one
case's `AGENTS.md`/hooks or edits to an installed skill can
never contaminate the next measurement; created exclusively,
0700 on Unix — a pre-planted symlink/directory is never
followed or reused — and removed on every exit path,
including a bad template or a host that fails to start;
read-only leftovers do not block cleanup; skills copied into the
project-local discovery dir under the same limits as packing —
1000 files / 50 MiB total / 10 MiB per file, plus a depth cap;
a symlink or special file is an exit-3 error, never a silent
skip that would install an incomplete skill — originals
untouched, stdin closed,
per-case timeout with process-tree kill (Unix process group / Windows `taskkill /T`), 1 MiB/stream output
cap noted in the record). Codex is pinned to `exec --json
--ephemeral --ignore-user-config --ignore-rules -s read-only
-- <prompt>`; Claude Code runs `-p --output-format stream-json
--verbose` with no permission-bypass flags. A prompt starting
with `-` is never parsed as a host flag (Codex: `--` ends
option parsing; Claude Code: bound into `--print=<prompt>`). HOME is inherited by default
so the host login keeps working; `--host-isolated-home` swaps
in a temp HOME (auth via environment API keys). Isolation is
not `HOME` alone: Windows `USERPROFILE`/`APPDATA`/
`LOCALAPPDATA` and the `XDG_*_HOME` directories are redirected
under the temp home too, or the host would still read skills,
hooks, and login state from the real profile; what environment
variables cannot isolate (e.g. credentials a host keeps in the
macOS Keychain) stays outside the isolation. This is the
only path that runs a real host, it is explicit opt-in, and it
may spend host model quota. `actual_skill` is claimed only
from host event evidence (Skill tool invocation, explicit
skill field, or the host actually reading `skills/<name>/SKILL.md` — a command that merely lists, searches, or echoes that path (`ls`/`grep`/`echo`) is not a trigger, only a file-reading command such as `cat`/`head` counts);
no evidence records `none` with the basis in the note. A custom
`--host-cmd` template (placeholders `{prompt}` `{cwd}`
`{case_id}` `{model}`, no shell; expansion is single-pass, so
placeholder-looking text inside the prompt reaches the host
verbatim; a backslash in the template escapes only whitespace,
quotes, or itself, so Windows paths like
`C:\Users\me\claude.cmd` keep their separators. On Windows a
bare host name (the default `claude`/`codex`) is resolved
through PATH+PATHEXT, so the npm-installed `claude.cmd` /
`codex.cmd` shims are found (same for CLI probing and MCP
`npx`); the current directory and relative PATH entries are
never searched, so a same-named shim planted in the workspace
cannot impersonate the real host. When the
template launches a script through an interpreter
(`python3 host.py {prompt}`, `node cli.js {prompt}`,
`python3 -m myhost {prompt}`), the version probe asks the
script itself, so the recorded `host_version` is the host's
version, not Python's or Node's.
`--host-bin` cannot combine with `--host-cmd`, and
`--host-model` with a template requires a `{model}` placeholder
-- both are usage errors (exit 2), never silently ignored) must
print Claude stream-json,
Codex `--json` JSONL, or the plain `actual_skill:` /
`tool_call:` / `model:` lines. Exit codes: actual != expected
exits 1; `--fail-on-deviation` also gates sim-vs-host
deviation; missing host / not logged in / timeout / host error
exits 3 (environment failure, not a trigger verdict) with a
bilingual message and no fabricated record. `--host-out`
records round-trip through `--host-run`: before writing, the
rendered file is parsed back and must equal the observed
records exactly (a skill literally named `none`, tool names
with commas — nothing is reinterpreted), and the write is
atomic (temp file in the same directory + rename), so a
mid-write failure never truncates the previous evidence file.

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
