# Changelog

All notable changes to pipefit are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

Rubric changes that move scores are called out explicitly under
`### Changed`, since a score is only comparable within the same rubric
version.

## [0.2.79] - 2027-01-02

### Fixed / 修复

- `metadata` entries must be strings, not just the field a
  mapping. The spec defines `metadata` as a
  string-to-string map, but the shape check stopped at
  "a mapping": `count: 42`, `flag: true`, a bare
  `empty:`, a list or nested-mapping value and a numeric
  key all validated with zero findings while the host
  loads a number, boolean, null, list or mapping where
  it expects strings — the same hole the `tags`/`paths`
  list entries closed in 0.2.75, one level inside the
  mapping field. `skill validate` now warns
  PF-SKILL-W029 for a non-string `metadata` entry in
  both the block and flow spellings; quoted or
  `!!str`-tagged values and multi-word plain text
  (`note: 42 things`) are strings and stay clean, and
  `hooks` values (mappings/lists by design) are not
  entry-checked. How to use: invocation is unchanged;
  if validate flags a `metadata` entry, quote the value
  (e.g. `metadata: {version: "1.0"}`) and re-run
  `pipefit skill validate`.
  `metadata` 条目必须是字符串，不只是字段是映射。
  规范把 `metadata` 定义为字符串到字符串的映射，但
  此前形状检查只查到「是映射」：`count: 42`、
  `flag: true`、光秃秃的 `empty:`、列表或嵌套映射的
  值、数字键全部零发现通过，宿主却在期望字符串的
  位置读到数字、布尔、空值、列表或映射——正是
  0.2.75 关掉的 `tags`/`paths` 列表条目漏洞，深入
  映射字段一层。现在 `skill validate` 对块与 flow
  两种写法的非字符串 `metadata` 条目警告
  PF-SKILL-W029；带引号或 `!!str` 的值、多词纯文本
  （`note: 42 things`）是字符串，不受影响；`hooks`
  的值本就是映射与列表，不查条目。用法不变：被标出
  的 `metadata` 条目给值加引号（如
  `metadata: {version: "1.0"}`），再跑
  `pipefit skill validate`。

## [0.2.78] - 2027-01-02

### Fixed / 修复

- A source field must be shaped like a source.
  `repository: x` and `homepage: notaurl` validated with
  zero findings, and the garbage value counted as a
  declared source for PF-SKILL-W046, so a skill claiming
  to be official silenced the impersonation warning with
  a value nobody can verify against — the same hole the
  empty and boolean spellings closed in 0.2.76, one
  spelling further along. `skill validate` now warns
  PF-SKILL-W029 when `homepage`/`repository` is not an
  https URL (repository also accepts a
  `git@host:owner/repo` remote or `owner/repo`
  shorthand), and only a verifiably-shaped value counts
  as a declared source. How to use: invocation is
  unchanged; if validate flags a source field, write the
  real URL or remove the field, and re-run
  `pipefit skill validate`.
  来源字段必须长得像来源。此前 `repository: x`、
  `homepage: notaurl` 零发现通过，且这个垃圾值还算作
  PF-SKILL-W046 的已声明来源——声称官方的 skill 能靠
  一个没人能核实的值把仿冒警告堵住，正是 0.2.76 关掉
  的空值/布尔拼写漏洞的下一拼写。现在 `skill validate`
  对不是 https URL 的 `homepage`/`repository` 警告
  PF-SKILL-W029（repository 也接受
  `git@host:owner/repo` 远程与 `owner/repo` 简写），
  且只有长得像来源的值才算已声明来源。用法不变：
  被标出的来源字段改成真实 URL 或删掉，再跑
  `pipefit skill validate`。

## [0.2.77] - 2027-01-02

### Fixed / 修复

- Present-but-empty now covers every known optional
  frontmatter field. The check covered the plain string
  fields, but `author: ""` (or a bare `author:`),
  `tags: ""`/`[]`/`[""]`/a bare `tags:`, `paths: ""`/`[]`/
  `[""]` and `metadata: {}`/`hooks: {}` all validated with
  zero findings, while `allowed-tools: []` and a bare
  `metadata:` already warned — the same empty declaration
  passed or warned depending on spelling. `skill validate`
  now warns PF-SKILL-W029 present-but-empty for all of
  them, including an empty entry inside `tags`/`paths`.
  How to use: nothing changes in invocation; if validate
  flags an empty field, fill it in or remove it, and
  re-run `pipefit skill validate`.
  「存在但为空」现覆盖全部已知可选 frontmatter 字段。
  此前该检查只覆盖普通字符串字段，`author: ""`（或光秃
  秃的 `author:`）、`tags: ""`/`[]`/`[""]`/光秃秃的
  `tags:`、`paths: ""`/`[]`/`[""]`、`metadata: {}`/
  `hooks: {}` 全都零发现通过，而 `allowed-tools: []` 和
  光秃秃的 `metadata:` 早已警告——同一个空声明换个拼写
  就能过。现在 `skill validate` 对这些全部警告
  PF-SKILL-W029「存在但为空」，`tags`/`paths` 里的空
  条目也算。用法不变：被标出的空字段填上或删掉，再跑
  `pipefit skill validate`。

## [0.2.76] - 2027-01-02

### Fixed / 修复

- Empty `homepage`/`repository`/`shell` no longer validate
  silently, and an empty source no longer silences the
  official-claim warning. Those three fields got the
  YAML-shape check but not the present-but-empty check
  every other known string field has, so
  `repository: ""`, a bare `homepage:` and `shell: ''`
  all passed with zero findings. Worse, the empty value
  counted as a declared source for PF-SKILL-W046: a skill
  whose description claims to be official silenced the
  impersonation warning with a source nobody can verify
  against (a boolean `repository: true` did the same).
  `skill validate` now warns PF-SKILL-W029
  present-but-empty for the three fields, and W046 only
  accepts a non-empty string `repository`/`homepage` as a
  declared source. How to use: nothing changes in
  invocation; if validate flags an empty field, fill it
  in or remove it, and re-run `pipefit skill validate`.
  空的 `homepage`/`repository`/`shell` 不再静默通过，
  空来源也不再让「声称官方」警告闭嘴。这三个字段此前
  只有 YAML 形状检查、没有其他已知字符串字段都有的
  「存在但为空」检查，所以 `repository: ""`、光秃秃的
  `homepage:` 和 `shell: ''` 全都零发现通过。更糟的是
  空值还被算作 PF-SKILL-W046 的已声明来源：description
  声称官方的 skill 用一个谁都核实不了的来源就把仿冒
  警告堵住了（布尔值 `repository: true` 同样可以）。
  现在 `skill validate` 对这三个字段的空值报
  PF-SKILL-W029「存在但为空」，W046 也只认非空字符串
  的 `repository`/`homepage` 为已声明来源。怎么用：
  调用方式不变；如果 validate 指出空字段，填上或删掉
  后重新跑 `pipefit skill validate`。

## [0.2.75] - 2027-01-02

### Fixed / 修复

- `tags`/`paths` list entries must now be strings, not
  just the field a list. `tags: [42, true]`,
  `paths: [42, true]`, `paths: [[src]]` and `[~]` all
  validated with zero findings on their decoded spellings
  (a valid-looking tag, a plausible glob), while the host
  loads a number, a boolean, a nested list or a null where
  it expects strings — the entry-level hole `allowed-tools`
  closed earlier, left open on the other two list fields.
  `skill validate` now warns PF-SKILL-W029 once per field
  for a non-string entry (boolean, number, null, nested
  list, mapping, alias or explicit non-string tag, in flow
  or block form) and skips the spelling checks that judged
  fiction. Quoted and `!!str` entries are strings and are
  judged decoded, so `tags: ["42"]` is the tag `42` (it
  used to warn about a tag spelled `"42"`); the
  plain-string forms stay as they were. How to use:
  nothing changes in invocation; if validate flags an
  entry, write it as a string (quote it if you really
  meant the string) and re-run `pipefit skill validate`.
  `tags`/`paths` 的列表条目现在也必须是字符串，不再
  只查字段本身是列表。`tags: [42, true]`、
  `paths: [42, true]`、`paths: [[src]]` 和 `[~]` 此前
  全凭解码后的拼写（像合法标签、像 glob）零发现通过，
  而宿主在期望字符串的位置读到的是数字、布尔、嵌套
  列表或空值——就是 `allowed-tools` 条目早已堵上、
  却在这两个列表字段上留着的那个洞。现在
  `skill validate` 对非字符串条目（布尔、数字、空值、
  嵌套列表、映射、别名或显式非字符串标签，流式或
  块式都算）每字段报一次 PF-SKILL-W029，并跳过评判
  虚构文本的拼写检查。带引号和 `!!str` 的条目是
  字符串、按解码后判，所以 `tags: ["42"]` 是标签
  `42`（此前会警告一个拼成 `"42"` 的标签）；纯字符串
  形态保持不变。怎么用：调用方式不变；如果 validate
  指出某条目，把它写成字符串（真要字符串就加引号）
  后重新跑 `pipefit skill validate`。

## [0.2.74] - 2027-01-02

### Fixed / 修复

- Optional frontmatter fields are now checked for the YAML
  shape hosts actually load, not just their decoded
  spelling — the same hole v0.2.73 closed for the required
  `name`/`description`. `license: true`,
  `compatibility: 42`, `model: 42`, `metadata: [a, b]`,
  `tags: true`, `hooks: hello` and a quoted
  `user-invocable: "false"` all validated with zero
  findings, while the host loads a boolean/number/list (or
  the string "false") where it expects a string, a mapping
  or a boolean. `skill validate` now warns PF-SKILL-W029
  for a string field written as a boolean/number/null/
  list/mapping (`license`, `version`, `author`, `model`,
  `agent`, `argument-hint`, `when_to_use`, `homepage`,
  `repository`, `shell`, `context`), for `tags`/`paths`
  written as anything but a string or list of strings, for
  `metadata`/`hooks` that are not mappings, and for a
  quoted/`!!str`/block-scalar boolean field
  (`disable-model-invocation`, `user-invocable`) whose
  string value a host may ignore or read as truthy; the
  spec string field `compatibility` written as a
  non-string reports PF-SKILL-E029 like the length cap.
  Spelling checks that judged fiction are skipped, so a
  list-shaped `license: [docs/LICENSE.md]` no longer also
  reports a missing license file (E030). Legitimate shapes
  stay clean: quoted strings, list `tags`/`paths`,
  block/flow `metadata`/`hooks` mappings, bare and
  folded-plain booleans. How to use: nothing changes in
  invocation; if validate flags a field's shape, rewrite
  it in the expected shape (drop the quotes on boolean
  fields) and re-run `pipefit skill validate`.
  可选 frontmatter 字段现在按宿主实际加载的 YAML 形状
  检查，不再只看解码后的拼写——就是 v0.2.73 为必填的
  `name`/`description` 堵上的那个洞。`license: true`、
  `compatibility: 42`、`model: 42`、`metadata: [a, b]`、
  `tags: true`、`hooks: hello` 和带引号的
  `user-invocable: "false"` 此前全都零发现通过，而宿主
  在期望字符串、映射或布尔值的位置读到的是布尔/数字/
  列表（或字符串 "false"）。现在 `skill validate` 对
  写成布尔/数字/null/列表/映射的字符串字段
  （`license`、`version`、`author`、`model`、`agent`、
  `argument-hint`、`when_to_use`、`homepage`、
  `repository`、`shell`、`context`）、写成字符串或
  字符串列表以外形状的 `tags`/`paths`、不是映射的
  `metadata`/`hooks`，以及带引号/`!!str`/块标量的
  布尔字段（`disable-model-invocation`、
  `user-invocable`，其字符串值可能被宿主忽略或当真）
  报 PF-SKILL-W029；规范字符串字段 `compatibility`
  写成非字符串报 PF-SKILL-E029，与长度上限同级。
  评判虚构文本的拼写检查会跳过，所以列表形态的
  `license: [docs/LICENSE.md]` 不再顺带误报「引用的
  文件不在包里」（E030）。合法形状照常通过：带引号的
  字符串、列表形态的 `tags`/`paths`、块/流式
  `metadata`/`hooks` 映射、裸布尔与折叠纯文本布尔。
  怎么用：调用方式不变；如果 validate 指出某字段形状
  不对，按期望形状改写（布尔字段去掉引号）后重新跑
  `pipefit skill validate`。

## [0.2.73] - 2027-01-02

### Fixed / 修复

- `name` and `description` must now be YAML strings, not
  just spellings that look like text. Both are strings in
  the Agent Skills spec, but only the decoded spelling was
  checked: `name: true` in a folder named `true`,
  `name: 42`, `name: [demo]`, and a list or mapping
  `description:` whose folded text contains a trigger
  phrase all validated with zero findings, while the host
  loads a boolean/number/list/mapping where it expects a
  string and may refuse the skill or never trigger it.
  `skill validate` now reports PF-SKILL-E023/E025 for a
  boolean, number, null, list or mapping in either field
  and skips the spelling checks (folder match, trigger
  phrase) that were judging fiction. Legitimate spellings
  are untouched: quoted (`name: "true"`), `!!str`-tagged,
  block-scalar and folded-plain values are strings and
  stay clean, and `yes`/`no` are strings under YAML 1.2.
  How to use: nothing changes in invocation; if your
  skill writes a non-string `name`/`description`, write
  it as plain text (or quote it) and re-run
  `pipefit skill validate`.
  `name` 与 `description` 现在必须是 YAML 字符串，
  不能只是看起来像文本的拼写。两者在 Agent Skills
  规范里都是字符串，但此前只查解码后的拼写：
  文件夹就叫 `true` 时的 `name: true`、`name: 42`、
  `name: [demo]`，以及折叠文本里带触发语的列表/映射
  形态 `description:`，全都零发现通过，而宿主在期望
  字符串的位置读到的是布尔/数字/列表/映射，可能拒绝
  加载或永不触发。现在 `skill validate` 对两个字段
  里的布尔、数字、null、列表或映射报
  PF-SKILL-E023/E025，并跳过那些在评判虚构文本的
  拼写检查（文件夹匹配、触发语）。合法写法不受影响：
  带引号（`name: "true"`）、`!!str` 标签、块标量与
  折叠纯文本都是字符串、照常通过，`yes`/`no` 在
  YAML 1.2 里也是字符串。怎么用：调用方式不变；
  如果你的 skill 把 `name`/`description` 写成了非
  字符串，改成纯文本（或加引号）后重新跑
  `pipefit skill validate`。

## [0.2.72] - 2027-01-01

### Fixed / 修复

- A YAML boolean or number in `allowed-tools` is no longer
  recorded as a granted tool. The hosts expect a string or
  a list of strings, but `allowed-tools: true` pinned
  `true` in `skill.lock`, `- 42` pinned `42`, and
  `[1.5, Read]` pinned `1.5` next to `Read` — a permission
  surface the skill never declared, with no warning. An
  unquoted boolean/number entry now records nothing, and
  `skill validate` warns that it is not a tool name
  (PF-SKILL-W029), telling the author to write tool names
  as strings. Legitimate spellings are untouched: a
  quoted `"true"`/`"42"` item or an explicit `!!str` tag
  is a string and stays, and so do `yes`/`no` (strings
  under YAML 1.2) and a version-like `1.2.3`. How to use:
  nothing changes in invocation; if your skill writes a
  boolean or number in `allowed-tools`, replace it with
  the tool name you meant (or quote it) and re-run
  `pipefit skill lock` once.
  `allowed-tools` 里的 YAML 布尔或数字不再被记成授予的
  工具。宿主期望的是字符串或字符串列表，但
  `allowed-tools: true` 此前把 `true` 记进 skill.lock，
  `- 42` 记成 `42`，`[1.5, Read]` 把 `1.5` 和 `Read`
  一起记下——一份 skill 从未声明的权限面，还没有任何
  警告。现在未加引号的布尔/数字条目什么都不记，
  `skill validate` 会警告它不是工具名
  （PF-SKILL-W029），并提示工具名写成字符串。合法写法
  不受影响：带引号的 `"true"`/`"42"` 条目或显式
  `!!str` 标签是字符串、原样保留，`yes`/`no`（YAML 1.2
  里是字符串）和版本样的 `1.2.3` 也一样。怎么用：调用
  方式不变；如果你的 skill 在 `allowed-tools` 里写了
  布尔或数字，换成你真正想写的工具名（或加引号）后
  重新跑一次 `pipefit skill lock`。

## [0.2.71] - 2027-01-01

### Fixed / 修复

- A mapping or nested list in `allowed-tools` is no longer
  split into invented tools. The hosts expect a string or a
  list of strings, but `allowed-tools: {Bash: true}`
  recorded `{Bash:` and `true` in `skill.lock`, a block
  mapping under the key and `- name: Bash` recorded `name:`
  and `Bash` (with a false unrestricted-shell warning), and
  `[[Bash]]` / `- - Bash` recorded the inner `Bash` as a
  granted entry — a permission surface the skill never
  declared. Such a declaration now records nothing, and
  `skill validate` warns that it is a mapping or nested
  list, not a tool list (PF-SKILL-W029), telling the author
  to write a string or a list of strings. Legitimate
  spellings are untouched: the plain flow list, a scoped
  `Bash(git:*)`, a quoted `"name: Bash"` item, and an empty
  item before a real one all record as before. How to use:
  nothing changes in invocation; if your skill writes
  `allowed-tools` as a mapping or nested list, rewrite it
  as e.g. `allowed-tools: [Read]` and re-run
  `pipefit skill lock` once.
  `allowed-tools` 里的映射或嵌套列表不再被拆成虚构的
  工具。宿主期望的是字符串或字符串列表，但
  `allowed-tools: {Bash: true}` 此前把 `{Bash:` 和
  `true` 记进 skill.lock，键下的块映射与 `- name: Bash`
  记成 `name:` 和 `Bash`（还误报不受限 shell 警告），
  `[[Bash]]` / `- - Bash` 把内层 `Bash` 记成授予的
  条目——一份 skill 从未声明的权限面。现在这类声明
  什么都不记，`skill validate` 会警告它是映射或嵌套
  列表、不是工具列表（PF-SKILL-W029），并提示改写成
  字符串或字符串列表。合法写法不受影响：普通 flow
  列表、带范围的 `Bash(git:*)`、带引号的
  `"name: Bash"` 条目、真实条目前的空条目，记录都和
  以前一样。怎么用：调用方式不变；如果你的 skill 把
  `allowed-tools` 写成了映射或嵌套列表，改成如
  `allowed-tools: [Read]` 后重新跑一次
  `pipefit skill lock`。

## [0.2.70] - 2027-01-01

### Fixed / 修复

- A YAML null in `allowed-tools` is no longer recorded as a
  granted tool, and a lone quoted flow item reads the same
  as the same entry in a block list. `allowed-tools: ~`,
  `- null`, and `[NULL, Read]` recorded `~`/`null`/`NULL`
  itself in `skill.lock` — a permission surface the skill
  never declared — while an empty item recorded nothing;
  null spellings now record nothing, and a null scalar
  warns present-but-empty like `[]`. A quoted `"~"`/`"null"`
  list item is a string the author wrote and stays. And
  `allowed-tools: ["Bash # x"]` was decoded as a scalar and
  split into `Bash`, `#`, `x` with a false
  unrestricted-shell warning, while `- "Bash # x"` in a
  block list stayed one entry; one YAML value now records
  one permission surface in every spelling. How to use:
  nothing changes in invocation; re-run
  `pipefit skill lock` once if your skill writes a null or
  a single quoted flow item in `allowed-tools`.
  `allowed-tools` 里的 YAML null 不再被记成授予的工具，
  单项引号 flow 条目与块列表里的同一条目读法一致。
  `allowed-tools: ~`、`- null`、`[NULL, Read]` 此前把
  `~`/`null`/`NULL` 本身记进 skill.lock——一份 skill 从未
  声明的权限面——而空条目什么都不记；现在 null 写法
  什么都不记，null 标量像 `[]` 一样报「存在但为空」。
  带引号的 `"~"`/`"null"` 列表项是作者写的字符串，
  原样保留。`allowed-tools: ["Bash # x"]` 此前被当标量
  解码、拆成 `Bash`、`#`、`x` 并误报不受限 shell 警告，
  而块列表里的 `- "Bash # x"` 是一条；现在同一 YAML 值
  在各种写法下只记同一份权限面。怎么用：调用方式不变；
  如果你的 skill 在 `allowed-tools` 里写了 null 或单项
  引号 flow 条目，重新跑一次 `pipefit skill lock`。

## [0.2.69] - 2027-01-01

### Fixed / 修复

- A YAML comment in frontmatter is no longer recorded as
  content. A comment after a block-list item
  (`- Bash # shell`) recorded `#` and `shell` as granted
  tools in `skill.lock`; a comment or indentation indicator
  on a block-scalar header (`allowed-tools: | # tools`,
  `|2`, `>-2`) recorded `|`/`|2`/`>-2` itself as a tool; a
  comment line inside a multi-line flow mapping swallowed
  the next field's key, so the description read as missing;
  and `[Bash,#note` continuing on the next line recorded
  `#note` as a tool. All of these now read the way the host
  YAML parser reads them, in validate, the permission/body
  cross-check, the lock record and skill test alike, so
  editing a comment is no longer permission drift. A `#`
  inside quotes (`- "Bash # x" # real`), glued to a word
  (`Bash#x`), or in block-scalar content stays literal.
  How to use: nothing changes in invocation; re-run
  `pipefit skill lock` once if your skill comments its
  `allowed-tools` list or block-scalar header so the lock
  records only the real tools.
  frontmatter 里的 YAML 注释不再被记成内容。块列表项后
  的注释（`- Bash # shell`）此前把 `#` 和 `shell` 记成
  skill.lock 里授予的工具；块标量头后的注释或缩进指示符
  （`allowed-tools: | # tools`、`|2`、`>-2`）把 `|`/`|2`/
  `>-2` 本身记成工具；多行 flow mapping 里的注释行会吞掉
  下一字段的键，让 description 读成缺失；`[Bash,#note`
  跨行续写把 `#note` 记成工具。现在这些写法在校验、
  权限/正文交叉检查、lock 记录、skill test 里都按宿主
  YAML 解析器的读法处理，改注释不再算权限漂移。引号内
  （`- "Bash # x" # real`）、粘在词上（`Bash#x`）、块标量
  正文里的 `#` 仍是字面内容。怎么用：调用方式不变；
  如果你的 skill 给 `allowed-tools` 列表或块标量头写了
  注释，重新跑一次 `pipefit skill lock`，让 lock 只记
  真实工具。

## [0.2.68] - 2027-01-01

### Fixed / 修复

- A YAML node property before an `allowed-tools` list item is
  no longer recorded as a granted tool. `- !!str Bash`,
  `[&a Bash]`, `- &a !!str Bash(git *)` and verbatim tags
  (`[!<tag:yaml.org,2002:str> Bash]`) are the same declaration
  as the bare item to a host YAML parser, but pipefit split
  the value on whitespace and recorded the property itself —
  `skill.lock` pinned `allowed-tools: [!!str, Bash]`, a
  permission surface the skill never declared, and drift
  checks compared against that fiction. The shared
  `allowed-tools` parser (validate warning, permission/body
  cross-check, lock recording, skill test) now strips node
  properties before each entry, in block lists, flow lists
  and the space/comma form alike; a quoted `"!!str"` entry
  and a lone `!!str` stay as written. How to use: nothing
  changes in invocation; re-run `pipefit skill lock` once if
  your skill spells a list item with a property so the lock
  records only the real tools.
  `allowed-tools` 列表项前的 YAML 节点属性不再被记成授予的
  工具。`- !!str Bash`、`[&a Bash]`、
  `- &a !!str Bash(git *)`、verbatim 标签
  （`[!<tag:yaml.org,2002:str> Bash]`）在宿主 YAML 解析器
  里与裸条目是同一份声明，但 pipefit 此前按空白切分值，
  把属性本身也记了进去——skill.lock 钉的是
  `allowed-tools: [!!str, Bash]`，一个 skill 从未声明的
  权限面，漂移检查也拿它当真。现在共用的 `allowed-tools`
  解析器（校验警告、权限/正文交叉检查、lock 记录、skill
  test）在块列表、flow 列表、空格/逗号写法里都会剥掉每个
  条目前的属性；引号里的 `"!!str"` 条目和孤立的 `!!str`
  保持原样。怎么用：调用方式不变；如果你的 skill 列表项
  带属性，重新跑一次 `pipefit skill lock`，让 lock 只记
  真实工具。

## [0.2.67] - 2027-01-01

### Fixed / 修复

- YAML node properties before a key can no longer hide a
  frontmatter field. An anchor (`&a allowed-tools: Bash`), a
  tag (`!!str allowed-tools: Bash`, `! allowed-tools: Bash`,
  `!<tag:yaml.org,2002:str> allowed-tools: Bash`), both in
  either order, a property before a quoted or explicit key,
  inside a flow mapping, or before the whole flow mapping
  (`&a {allowed-tools: Bash}`) are the same declaration as
  the bare spelling to a host YAML parser — the host grants
  the shell either way — but pipefit read the property as
  part of an unknown field name: no unrestricted-shell
  warning (PF-SKILL-W029), no permission/body cross-check,
  `skill.lock` recorded no tools, and an anchored `name`
  reported missing (PF-SKILL-E023). Every surface (validate,
  audit, lock, describe, init, fix) now strips node
  properties before the key and lands the same field; one
  field in two spellings is a duplicate (PF-SKILL-E021). A
  tag before the value (`name: !!str demo`,
  `allowed-tools: !!seq [Bash]`) is no longer read as part
  of the value. An anchor/alias as the value
  (`allowed-tools: &a Bash`, `allowed-tools: *b`, merge key
  `<<: *b`) still reports PF-SKILL-E020, because what an
  alias references is outside the supported subset. How to
  use: nothing changes in invocation; re-run
  `pipefit skill lock` once if your skill spells
  `allowed-tools` with a property before the key so the
  lock records its tools.
  键前的 YAML 节点属性不能再藏 frontmatter 字段。锚点
  （`&a allowed-tools: Bash`）、标签
  （`!!str allowed-tools: Bash`、`! allowed-tools: Bash`、
  `!<tag:yaml.org,2002:str> allowed-tools: Bash`）、两者
  任意顺序组合、引号键/显式键/flow mapping 内或整个
  flow mapping 前（`&a {allowed-tools: Bash}`）的属性，
  在宿主 YAML 解析器里与裸写法是同一份声明——宿主照样
  授予 shell——但 pipefit 此前把属性读成未知字段名的一
  部分：不报不受限 shell 警告（PF-SKILL-W029）、不做
  权限/正文交叉检查、skill.lock 不记工具、带锚点的
  `name` 还误报缺失（PF-SKILL-E023）。现在所有入口
  （validate、audit、lock、describe、init、fix）都会剥掉
  键前属性、按同一字段读；同一字段换写法重复仍算重复
  （PF-SKILL-E021）。值前的标签（`name: !!str demo`、
  `allowed-tools: !!seq [Bash]`）不再算值的一部分。
  锚点/别名作值（`allowed-tools: &a Bash`、
  `allowed-tools: *b`、合并键 `<<: *b`）仍报
  PF-SKILL-E020，因为别名引用的内容不在支持子集内。
  怎么用：调用方式不变；如果你的 skill 把
  `allowed-tools` 写成了键前带属性的形式，重跑一次
  `pipefit skill lock` 让 lock 记上工具。

## [0.2.66] - 2027-01-01

### Fixed / 修复

- An explicit key or a flow mapping can no longer hide a
  frontmatter field. `? allowed-tools` with `: Bash` on the
  next line, and `{name: demo, allowed-tools: Bash}` (possibly
  spanning lines), are the same declaration as the block
  spelling to a host YAML parser — the host grants the shell
  either way — but pipefit read the explicit key as malformed
  with its value as an unknown empty field, and the whole
  flow mapping as one unknown field: no unrestricted-shell
  warning (PF-SKILL-W029), no permission/body cross-check,
  `skill.lock` recorded no tools, and a flow-mapping `name`
  reported missing (PF-SKILL-E023) on a skill the host loads
  fine. Every surface (validate, audit, lock, describe, init)
  now reads frontmatter through one shared parser that lands
  explicit keys and flow mappings as the same fields; one
  field in two spellings is a duplicate (PF-SKILL-E021), and
  an explicit key without its `: value` line or an unclosed
  flow mapping still reports PF-SKILL-E020 instead of being
  guessed at. `skill fix` refuses to rewrite a flow mapping
  field-by-field and asks for block `key: value` lines first,
  rather than writing a second copy of an edited field. How
  to use: nothing changes in invocation; re-run
  `pipefit skill lock` once if your skill spells
  `allowed-tools` either of these ways so the lock records
  its tools.
  显式键与 flow mapping 不能再藏 frontmatter 字段。
  `? allowed-tools` 下一行 `: Bash`，以及
  `{name: demo, allowed-tools: Bash}`（可跨行），在宿主的
  YAML 解析器看来与块式写法是同一份声明——宿主照样授予
  shell——但 pipefit 此前把显式键报成畸形、把它的值当未知
  空字段，把整个 flow mapping 当一个未知字段：没有不受限
  shell 警告（PF-SKILL-W029）、没有权限/正文一致性检查，
  `skill.lock` 不记录任何工具，flow mapping 里的 `name`
  还会在宿主能正常加载的技能上报缺失（PF-SKILL-E023）。
  现在所有表面（validate、audit、lock、describe、init）
  共用一个 frontmatter 解析器，显式键与 flow mapping 都落
  成同一批字段；同一字段换写法重复出现算重复
  （PF-SKILL-E021），显式键缺 `: value` 行、flow mapping
  没闭合仍报 PF-SKILL-E020，不猜测。`skill fix` 不逐字段
  改写 flow mapping，会明确拒绝并请先改成块式
  `key: value` 行，而不是把编辑过的字段写出第二份。用法
  不变；若你的技能用这两种写法之一声明 `allowed-tools`，
  重跑一次 `pipefit skill lock` 让 lock 记上工具即可。

## [0.2.65] - 2026-12-31

### Fixed / 修复

- A quoted frontmatter key can no longer hide a field.
  `"allowed-tools": Bash` is the same declaration as the bare
  key in YAML — the host grants the shell either way — but
  pipefit read it as an unknown field: no unrestricted-shell
  warning (PF-SKILL-W029), no permission/body cross-check,
  and `skill.lock` recorded no tools. A quoted `"name":`
  likewise reported as missing (PF-SKILL-E023) on a skill the
  host loads fine. Keys now decode through one shared
  `key: value` splitter on every surface (validate, audit,
  lock, describe, fix, init, case/record files): double- and
  single-quoted keys are the bare field, a colon inside a
  quoted key is content, bare-plus-quoted spelling of one
  field is a duplicate (PF-SKILL-E021), and an indented
  `allowed-tools` under a nested map no longer counts as the
  top-level declaration in the lock. How to use: nothing
  changes in invocation; re-run `pipefit skill lock` once if
  your skill quotes its `allowed-tools` key so the lock
  records its tools.
  frontmatter 的键加引号不能再藏字段。`"allowed-tools": Bash`
  在 YAML 里与裸键是同一份声明——宿主照样授予 shell——但
  pipefit 此前把它当未知字段：没有不受限 shell 警告
  （PF-SKILL-W029）、没有权限/正文一致性检查，`skill.lock`
  也不记录任何工具。带引号的 `"name":` 同样会在宿主能正常
  加载的技能上报缺失（PF-SKILL-E023）。现在所有表面
  （validate、audit、lock、describe、fix、init、用例/记录
  文件）共用一个 `key: value` 切分器解码键：双引号与单引号
  键就是裸字段，引号键内的冒号是内容，同一字段裸写加引号
  写算重复（PF-SKILL-E021），嵌套映射下缩进的
  `allowed-tools` 也不再算顶层声明记进 lock。用法不变；
  若你的技能给 `allowed-tools` 键加了引号，重跑一次
  `pipefit skill lock` 让 lock 记上工具即可。

## [0.2.64] - 2026-12-31

### Fixed / 修复

- `allowed-tools` is now read through one parser on every
  surface, so a permission cannot hide behind its spelling.
  Quoting the entry in an inline list —
  `allowed-tools: ["Bash", "Read"]` — used to dodge the
  unrestricted-shell warning (PF-SKILL-W029) and the
  permission/body cross-check, and the YAML block-list form
  (`allowed-tools:` followed by `- Bash` lines) recorded
  `allowed-tools: []` in `skill.lock`, making a real shell
  grant invisible to lock drift checks. Plain, comma, inline
  list (quoted or not) and block list (indented or column
  zero) now all yield the same entries in validate, audit
  and lock; a scoped entry containing spaces or commas, such
  as `Bash(git diff:*)`, stays one entry and round-trips
  through the lock. How to use: nothing changes in
  invocation; re-run `pipefit skill lock` once if your skill
  uses the block-list form so the lock records its tools.
  `allowed-tools` 现在在所有表面都走同一个解析器，权限不能
  再靠写法藏身。内联列表里给条目加引号——
  `allowed-tools: ["Bash", "Read"]`——此前能躲过不受限 shell
  警告（PF-SKILL-W029）与权限/正文一致性检查；YAML 块列表
  写法（`allowed-tools:` 后跟 `- Bash` 行）则在 `skill.lock`
  里记成 `allowed-tools: []`，真实的 shell 授权对 lock 漂移
  检查完全不可见。现在空格/逗号分隔、内联列表（带不带引号）
  与块列表（缩进或顶格）在 validate、audit、lock 三处都得到
  同样的条目；带空格或逗号的收窄条目如 `Bash(git diff:*)`
  保持为一条并能在 lock 里往返。用法不变；若你的技能用了
  块列表写法，重跑一次 `pipefit skill lock` 让 lock 记上
  工具即可。

## [0.2.63] - 2026-12-31

### Fixed / 修复

- `pipefit describe mcp --probe` now cleans up the whole MCP
  server process tree and caps what it buffers. The probed server
  used to be killed by leader only, so a launcher such as `npx`
  left the real server running as an orphan after the probe; it
  now runs in its own process group and the tree is killed
  (process group on Unix, `taskkill /T` on Windows), matching
  the CLI probe and `--host-exec` paths. One JSON-RPC line is
  capped at 8 MiB and the line queue is bounded, so a server
  streaming an endless line or flooding notifications cannot
  grow pipefit's memory without bound — an oversize line fails
  that server's probe with a clear error instead. How to use:
  nothing changes in invocation.
  `pipefit describe mcp --probe` 现在会清理整棵 MCP server
  进程树并限制缓冲。以前只杀启动器进程，`npx` 这类启动器会把
  真正的 server 留成孤儿在探测后继续跑；现在 server 在自己的
  进程组里运行，结束时整树杀掉（Unix 杀进程组、Windows 用
  `taskkill /T`），与 CLI 探测和 `--host-exec` 两条路径一致。
  单行 JSON-RPC 上限 8 MiB、行队列有界，server 无限刷一行或
  狂发通知也撑不爆 pipefit 的内存——超限行会让该 server 的
  探测以明确报错失败。用法不变。

## [0.2.62] - 2026-12-31

### Fixed / 修复

- Windows bare program names now resolve npm `.cmd` shims
  (issue #14). std only lets `.exe` be omitted, so the default
  `--host-exec` host (`claude` / `codex`, installed by npm as
  `claude.cmd` / `codex.cmd` on PATH), a probed CLI, and an MCP
  server command such as `npx` were all "not found" on Windows
  unless the user spelled out the shim path. Bare names are now
  resolved through PATH + PATHEXT (only extensions std can
  launch: `.com`/`.exe`/`.bat`/`.cmd`; for batch files std
  itself wraps `cmd.exe` and escapes arguments, so no shell
  string is built). The current directory and relative/empty
  PATH entries are never searched, so a same-named shim planted
  in the workspace cannot impersonate the real host; names with
  a path or extension pass through unchanged. How to use:
  nothing changes in invocation; the default host now starts
  on Windows.
  Windows 裸名程序现在能解析 npm 的 `.cmd` shim（issue #14）。
  std 只允许省略 `.exe`，所以默认 `--host-exec` 宿主
  （`claude`/`codex`，npm 装在 PATH 上的是
  `claude.cmd`/`codex.cmd`）、被探测的 CLI、以及 `npx` 这类
  MCP server 命令，在 Windows 上不写全 shim 路径就全是
  「找不到」。现在裸名按 PATH+PATHEXT 解析（只试 std 能启动
  的 `.com`/`.exe`/`.bat`/`.cmd`；批处理由 std 自己包
  `cmd.exe` 并转义参数，不拼 shell 字符串）。当前目录与
  相对/空 PATH 项绝不搜，工作区里预埋的同名 shim 冒充不了
  真宿主；带路径或扩展名的名字原样通过。用法不变；Windows
  上默认宿主现在能启动了。

## [0.2.61] - 2026-12-31

### Fixed / 修复

- `--host-cmd` version probe now asks the host, not its
  interpreter (issue #14). With an interpreter+script template
  such as `python3 host.py {prompt}` or `node cli.js {prompt}`,
  pipefit used to probe `python3 --version` / `node --version`
  and record the interpreter's version as `host_version` —
  evidence about the wrong program. The probe now keeps the
  script and how it is launched (`python3 -u host.py --version`,
  `python3 -m myhost --version`, `deno run cli.ts --version`);
  plain-binary templates and unrecognized shapes keep the old
  `<program> --version` probe, and the not-usable error now
  names the exact probe command. How to use: nothing changes
  in invocation; records from script hosts now carry the
  script's own version.
  `--host-cmd` 版本探测现在问宿主本身、不再问解释器
  （issue #14）。模板是 `python3 host.py {prompt}`、
  `node cli.js {prompt}` 这类解释器+脚本时，此前探测的是
  `python3 --version` / `node --version`，把解释器的版本记成
  `host_version`——记的是另一个程序的版本。现在探测保留脚本
  及其启动方式（`python3 -u host.py --version`、
  `python3 -m myhost --version`、`deno run cli.ts --version`）；
  普通二进制模板与无法识别的形状保持原 `<program> --version`
  探测，宿主不可用的报错也写明实际探测的完整命令。用法不变；
  脚本宿主的记录现在记脚本自己的版本。

## [0.2.60] - 2026-12-31

### Fixed / 修复

- `--host-isolated-home` (and `--host-enterprise`) now actually
  isolates on Windows and under XDG (issue #14). Only `HOME`,
  `CODEX_HOME`, and `CLAUDE_CONFIG_DIR` used to be redirected,
  so on Windows a Node-based host still resolved its profile
  from the inherited `USERPROFILE` and config from
  `APPDATA`/`LOCALAPPDATA` — user skills, hooks, and login state
  from the real profile silently joined the "isolated"
  measurement; an inherited absolute `XDG_*_HOME` leaked the
  same way on Unix. All of those now point under the temp home,
  pinned by a test on every platform. Known limit, documented:
  credential stores outside the environment (e.g. the macOS
  Keychain) cannot be isolated this way. How to use: nothing
  changes in invocation; isolated runs now measure only the
  skills under test.
  `--host-isolated-home`（及 `--host-enterprise`）现在在
  Windows 与 XDG 下真隔离（issue #14）。此前只重定向 `HOME`、
  `CODEX_HOME`、`CLAUDE_CONFIG_DIR`，Windows 上 Node 宿主仍从
  继承的 `USERPROFILE` 找用户目录、从 `APPDATA`/
  `LOCALAPPDATA` 找配置——真实用户目录里的 skill、hooks、
  登录态会静默混进「隔离」测量；Unix 上继承的绝对路径
  `XDG_*_HOME` 同样泄漏。现在这些全部指向临时 HOME 下，
  由全平台测试钉住。已知限制已写明：环境变量之外的凭据
  存储（如 macOS 钥匙串）无法这样隔离。用法不变；隔离运行
  现在只测被测 skill。

## [0.2.59] - 2026-12-31

### Fixed / 修复

- Windows timeouts now kill the whole process tree (issue #14).
  On Windows both the CLI probe and `--host-exec` used to kill
  only the leader process on timeout, leaving grandchildren
  (a host's shell/tool subprocesses) running after pipefit
  returned. The kill is now `taskkill /PID <pid> /T /F`, shared
  by probe and host-exec instead of two copies, with the `/T`
  pinned by a test on every platform. Known limit, documented:
  `taskkill /T` needs the leader alive to enumerate
  descendants, so grandchildren orphaned by an already-exited
  leader can still escape. How to use: nothing changes in
  invocation; a timed-out run on Windows no longer leaves its
  subprocesses behind.
  Windows 超时现在杀整个进程树（issue #14）。此前 Windows 上
  CLI 探测与 `--host-exec` 超时都只杀 leader 进程，孙进程
  （宿主的 shell/工具子进程）在 pipefit 返回后还会继续跑。
  现在统一用 `taskkill /PID <pid> /T /F`，探测与宿主回归共用
  一份实现，`/T` 由全平台测试钉住。已知限制已写明：
  `taskkill /T` 需要 leader 活着才能枚举子孙，leader 已退出后
  被孤儿化的孙进程仍可能逃过。用法不变；Windows 上超时运行
  不再留下子进程。

## [0.2.58] - 2026-12-31

### Fixed / 修复

- Every `--host-exec` case (and every `--host-repeat` attempt)
  now runs in a fresh isolated workspace with skills reinstalled
  from the originals, and a fresh isolated HOME when
  `--host-isolated-home`/`--host-enterprise` is used (issue
  #14). All cases used to share one workspace and HOME, so a
  host that wrote `AGENTS.md`/`CLAUDE.md` or hooks, or edited
  or deleted an installed skill, in one case silently
  contaminated every later measurement. The version/login probe
  also gets its own directory. How to use: nothing changes in
  invocation; each case now measures the skill as installed,
  not as the previous case left it.
  `--host-exec` 每条用例（及 `--host-repeat` 每次重复）现在都在
  全新隔离工作区运行、skill 从原件重新安装；用
  `--host-isolated-home`/`--host-enterprise` 时隔离 HOME 也每条
  全新（issue #14）。此前所有用例共用一个工作区和 HOME，宿主在
  一条用例里写下 `AGENTS.md`/`CLAUDE.md`、hooks，或改删已装
  skill，就会静默污染之后每一条测量。版本/登录探测也用自己的
  目录。用法不变；每条用例测的都是刚装好的 skill，不是上一条
  留下的样子。

## [0.2.57] - 2026-12-30

### Fixed / 修复

- Temp workspaces are now created exclusively and always
  cleaned up (issue #14): the `--host-exec` root and the probe
  scratch cwd used a predictable pid+time name with
  `create_dir_all`, so a pre-planted symlink/directory at that
  path would be followed and reused, and early exits (bad
  `--host-cmd` template, host spawn failure) leaked the whole
  tree. Both now use exclusive `create_dir` with retry (0700 on
  Unix) plus an RAII guard that removes the tree on every exit
  path, restoring write permission on read-only leftovers
  without following symlinks inside. `--host-isolated-home`
  config dirs are also created up front and fail loudly instead
  of pointing HOME at a nonexistent directory. How to use:
  nothing changes in invocation; no temp tree is left behind
  after a failed run.
  临时工作区改为独占创建且必清理：`--host-exec` 根目录与
  probe 草稿目录此前用可预测的 pid+时间命名加 `create_dir_all`，
  预埋在该路径的 symlink/目录会被跟随复用，模板无效、宿主
  启动失败等早退路径还会整树漏删。现在两者都用独占
  `create_dir` 重试（Unix 0700）加 RAII guard，任何退出路径
  都清理，宿主留下的只读文件会先恢复写权限再删、且不跟随
  内部 symlink。`--host-isolated-home` 的配置目录也改为预先
  创建、失败大声报错，不再把 HOME 指向不存在的目录。用法
  不变；失败运行后不再残留临时目录。

## [0.2.56] - 2026-12-30

### Fixed / 修复

- `--host-cmd` templates no longer eat Windows path separators
  (issue #14): a backslash escaped whatever followed it, so
  `C:\Users\me\claude.cmd` collapsed to `C:Usersmeclaude.cmd`
  (same inside double quotes) and the host was never found. A
  backslash now escapes only whitespace, a quote, or another
  backslash; before any other character it stays literal, so
  quoted and unquoted Windows paths survive intact while
  `my\ host` and `\"` keep working. How to use: write the path
  as-is, e.g. `--host-cmd 'C:\Users\me\claude.cmd run {prompt}'`
  or double-quote it when it contains spaces.
  `--host-cmd` 模板不再吃掉 Windows 路径分隔符：以前反斜杠
  转义其后任意字符，`C:\Users\me\claude.cmd` 会塌成
  `C:Usersmeclaude.cmd`（双引号内同样），宿主根本找不到。
  现在反斜杠只转义空白、引号与反斜杠本身，其余情况原样
  保留，带引号或不带引号的 Windows 路径都完整保留，
  `my\ host`、`\"` 等真转义照旧可用。用法：路径照写即可，
  如 `--host-cmd 'C:\Users\me\claude.cmd run {prompt}'`，
  路径含空格时用双引号包住。

## [0.2.55] - 2026-12-30

### Fixed / 修复

- Host-run records now round-trip exactly (issue #14):
  `expect_skill`/`actual_skill` were rendered bare, so a skill
  literally named `none`/`null`/`~` (or containing ` #`) read
  back as "no trigger" — a triggered skill recorded as
  never-triggered. Rendering now quotes only what plain YAML
  would reinterpret (ordinary names stay bare, existing records
  byte-identical), the parser reads quoted `"none"` as a literal
  name in cases and records (JSON: string `"none"` is literal,
  only `null` means no skill), and `tool_calls` items with
  commas/brackets/` #` are quoted and parsed item-for-item
  instead of being mangled into different tool names. The
  `--host-out` self-check now requires parse-back equality with
  the observed records, not just parseability, and the write is
  atomic (temp file + rename in the same directory), so a
  mid-write failure cannot truncate the previous evidence file.
  How to use: nothing changes in invocation; hand-written
  records keep working, and to name a skill `none` write
  `actual_skill: "none"`. 宿主记录往返不再改义：名为
  `none`/`null`/`~` 或含 ` #` 的 skill 以前裸写、回读成
  「没触发」，现在渲染时只给会被 YAML 改义的名字加引号
  （普通名字仍裸写、旧记录逐字节不变），解析端把带引号的
  `"none"` 读作字面 skill 名（JSON 里字符串 `"none"` 同理，
  只有 `null` 表示无 skill）；`tool_calls` 含逗号/括号的
  工具名改为带引号逐项回读，不再被改成别的工具名。
  `--host-out` 写盘前自检升级为往返逐条相等（不只是能
  解析），且原子写盘，中途失败不截断旧证据文件。用法
  不变；手写记录照旧，skill 名为 none 时写
  `actual_skill: "none"`。

## [0.2.54] - 2026-12-30

### Fixed / 修复

- Host-exec evidence no longer claims a trigger when a command
  merely names a skill's path (issue #14): `ls`, `grep`, `echo`,
  `test -f`, or `stat` on `skills/<name>/SKILL.md` used to record
  that skill as `actual_skill` even though the host never loaded
  it, which could turn a never-trigger into a false pass. A
  command now counts only when it actually reads the file
  (`cat`, `head`, `tail`, `sed -n …p`, `Get-Content`, …,
  including inside a `bash -lc '…'` wrapper; `sed -i` edits do
  not count), and when one command reads two skills the first
  one read is claimed, in command order. How to use: nothing
  changes in invocation — records simply stop crediting skills
  the host only looked at. 宿主回归证据不再把「命令里提到
  SKILL.md 路径」当触发：`ls`/`grep`/`echo` 等只是看一眼路径
  不再记为已触发，只有真正读出文件内容（`cat`/`head` 等，
  含 `bash -lc` 包裹）才算；一条命令读两个 skill 时按命令
  顺序记第一个读到的。用法不变。

## [0.2.53] - 2026-12-30

### Fixed / 修复

- Host-exec prompts can no longer be parsed as host flags
  (issue #14): a case prompt starting with `-` (for example
  `--sandbox=danger-full-access`) used to sit in flag position
  in the built-in invocations, where the host could re-parse
  it as an option instead of the prompt — widening the pinned
  Codex read-only sandbox or hijacking the Claude Code call.
  Codex now receives `-- <prompt>` (end of options) and
  Claude Code receives a dash-leading prompt bound into the
  single argument `--print=<prompt>`; ordinary prompts keep
  the plain `-p <prompt>` shape. How to use: nothing changes
  in invocation — dash-leading case prompts now reach the
  host verbatim as prompts. A custom `--host-cmd` template
  still defines its own argv, so put `{prompt}` where your
  host expects a value. 以 `-` 开头的用例 prompt 不再被宿主
  当 flag 解析：Codex 用 `-- <prompt>` 结束选项解析，
  Claude Code 用单参数 `--print=<prompt>` 绑定，prompt
  原样到达宿主，不会放大只读沙箱或劫持调用；用法不变。

## [0.2.52] - 2026-12-30

### Fixed / 修复

- Host-exec skill install is fail-closed (issue #14): copying a
  skill into the isolated workspace no longer silently skips
  symlinks or special files (fifo/socket/device), which used to
  install an incomplete skill and measure something other than
  the skill under test. The copy now enforces the same limits
  as packing (1000 files / 50 MiB total / 10 MiB per file,
  PF-SKILL-E014) plus depth/entry caps, and a file that changes
  size mid-copy aborts setup. Violations exit 3 before any host
  runs, with a bilingual message; no quota is spent and no
  record is fabricated. Only the root `.git/` and root
  `skill.lock` are excluded — a nested entry with either name
  is skill content and is copied. How to use: nothing changes
  in invocation; replace symlinks with real files inside the
  skill folder (PF-SKILL-E013) if setup now refuses.
  宿主回归装入 skill 改为 fail-closed：符号链接/特殊文件不再
  静默跳过装出残缺 skill，拷贝执行与打包相同的上限
  （1000 文件 / 50 MiB / 单文件 10 MiB）加深度上限，违规在
  跑宿主前退出 3、不烧额度、不生成记录。

## [0.2.51] - 2026-12-30

### Fixed / 修复

- Host-exec evidence no longer double-counts one call: Codex
  `item.started` + `item.completed` under the same item id and
  repeated Claude `tool_use` blocks under the same id now count
  once in `tool_calls`. A call the host refused
  (`permission_denials` in Claude's result event) never ran, so
  it no longer claims a skill trigger or counts as a tool call.
  How to use: nothing changes in invocation; records from
  `--host-exec` are simply accurate where they were inflated.
- `--host-exec` preflight: a case whose `expect_skill` is not
  in the set under test (usually a typo) is now a usage error
  (exit 2, bilingual) before any host runs, instead of burning
  model quota on a case that could never pass and recording a
  misleading never-trigger. 宿主回归证据去重、被拒调用不算触发；
  `expect_skill` 不在被测集合时跑宿主前退出 2，不烧额度。

## [0.2.50] - 2026-12-30

### Added / 新增

- Evidence envelope enriched (additive, same `pipefit-evidence/1`):
  `mode` simulated/replay/host, `generated_at`, `policy`
  (prompt/event streams sha256-only, network host-controlled, no
  telemetry), per-skill `tree_sha256` + `skill_md_sha256`, case
  score/listing status, host-run tool calls and `event_log`
  (stdout/stderr SHA-256, byte counts, truncation flags — stream
  content never stored), unmatched imported records kept and
  labelled, `host_summary` counts. New bilingual
  `docs/evidence-format.md` and `examples/evidence-workflow.yml`.
- 证据包增补（同格式、只加字段）：mode 三态、生成日期、policy、
  树/SKILL.md 哈希、工具调用与事件流摘要、unmatched 保留标注、
  host_summary 统计；新增中英证据格式文档与 CI 工作流示例。

## [0.2.49] - 2026-12-30

### Added / 新增

- `pipefit-evidence/1`: `skill test --evidence-out <file>` writes
  auditable evidence JSON — deterministic skill-tree fingerprint
  (sorted paths + per-file SHA-256, symlinks not followed), prompt
  SHA-256 only (prompt text never stored), case/host-run results,
  and a `payload_sha256` covering the payload. `--repeat 1-100`
  alias for `--host-repeat` (range widened from 50). Evidence
  records what ran; it is not a safety certification.
  证据文件：技能指纹、只存 prompt 哈希、可复核 payload 哈希。

## [0.2.48] - 2026-12-30

### Added / 新增

- Pre-install supply-chain audit (`pipefit skill audit <dir>...`):
  strict validate plus the `skill.lock` pin — missing lock
  (PF-SKILL-W049), drift from locked file hashes / source /
  allowed-tools / rules (PF-SKILL-E048), lock without a source
  repository/commit pin (PF-SKILL-W046). New validate rules:
  permission/body mismatch (E044, closes the corpus
  permission-mismatch known gap), load-time or silent execution
  (E045), impersonation/source anomalies (W046), hidden or
  disguised executables and opaque base64 blobs (W047), plus
  credential-store harvesting shapes in the danger scan.
  Heuristics tested on harmless synthetic samples only; a clean
  audit is not a safety proof. 安装前供应链审计与四类新规则，
  启发式、合成样本测试，审计干净不等于安全。

## [0.2.47] - 2026-12-30

### Added / 新增

- `examples/corpus/`: full-category skill test corpus (correct /
  never / mis-trigger pair, overlong description, missing
  reference, wrong permission declaration, multi-host, bilingual,
  enterprise workflow) with a `pipefit-corpus/1` manifest recording
  prompt, expected skill/tools/exit code, host-run evidence
  (`none` - no real host data yet) and deviation notes; pinned by
  an integration test. 全类别 corpus，真实宿主数据如实标 none。

### Fixed / 修复

- Trigger simulation now honors `disable-model-invocation: true`:
  manual-only skills are never predicted to auto-trigger (caught
  by the new corpus). 模拟器尊重手动调用声明，不再误报触发。

### Fixed / 修复

- Host-exec flag honesty (issue #14): `--host-bin` combined with
  `--host-cmd` is now a usage error (exit 2) instead of silently
  ignoring the binary; `--host-model` with a template lacking
  `{model}` is refused up front instead of recording a model that
  never reached the host; template placeholders expand in a
  single pass, so literal `{cwd}`/`{case_id}` text inside a
  prompt reaches the host verbatim. 宿主参数不再静默忽略，
  占位符单遍展开。
- Release trust chain: app.yml attests newly built installers and
  gates on SBOM + all CLI archives; release.yml pre-upload exact
  11-asset gate with checksum self-verify and stale-asset check;
  backfill guard covers app/action/install/hooks/server.json;
  scripts/check-version-sync.sh enforced in CI and release verify.

## [0.2.46] - 2026-12-30

### Added / 新增

- Host regression repeat statistics: `--host-repeat 1-50` runs each
  case repeatedly, `--host-min-pass-rate 0-1` gates on measured
  correct rate (never/sometimes/always, never-triggered vs
  wrong-skill split; zero compared records never passes).
  Generated records carry audit provenance (OS, pipefit/skill
  versions, skill git commit, prompt/result SHA-256, permission/
  network modes, exit reason, attempt). `--host-enterprise`:
  isolated HOME, scrubbed environment, read-only permission mode,
  refuses custom host commands; `--host-exec` warns up front it may
  spend quota / access network / call local tools and is not a
  sandbox. Docs: docs/host-regression.md, docs/versioning.md.
  宿主回归重复统计与审计记录、企业安全默认值，见新文档。
- Release workflow: every packaged archive is extract-and-install
  smoke-tested in CI; asset gate requires all five CLI archives.

- `pipefit init [dir] [--mode static|sim|host] [--skill-dir <dir>]
  [--force]`: one-command onboarding — generates the GitHub Action
  workflow (three modes; host mode ships disabled, self-hosted
  only), `skill-tests.yaml`, `.pre-commit-config.yaml`,
  `pipefit.toml`, SARIF upload wiring, and `skill.lock` for the
  detected skill. Existing files are skipped, never overwritten
  without `--force`. Action gains `mode`/`cases`/`host` inputs
  (default `static`, backward compatible).
  一键接入：生成 Action 三模式工作流（host 默认禁用、仅自托管）、
  用例、pre-commit、团队配置、SARIF 接线与 skill.lock；已有文件
  默认跳过不覆盖。
- Auditable `skill.lock`: audit pin records pipefit/rules versions,
  cases hash, agent/model (+versions), permission/network modes,
  environment (os/arch), and a regression summary summarized from
  a recorded host-run file (`--regression`). `lock --check` now
  fails on rules drift, agent/model mismatch (`--agent/--model`),
  and stale regression evidence (`--max-regression-age-days`);
  old locks parse unchanged. skill.lock 可审计升级：钉版本/规则/
  宿主/模型/权限/网络/环境/回归摘要，--check 查规则漂移、宿主
  模型不符与回归过期；旧 lock 照常解析。

## [0.2.45] - 2026-12-29

### Fixed / 修复

- 宿主回归隔离加固（审计 v0.2.44 新代码发现）：skill 名来自
  frontmatter，`../../x` 或绝对路径可让安装拷贝逃出隔离工作区
  并覆盖外部文件——现只接受单个普通目录名、同名 skill 直接
  报错，均在拷贝/运行宿主前拒绝（退出 3 中英报错）。宿主
  退出 0 但无完成标记（result / turn.completed /
  actual_skill: 行）或输出被截断时，不再伪造 actual=none
  记录，改判环境失败退出 3。`--host` 与 `--host-exec` 指定
  不同宿主改为用法错误，不再让实测记录静默失去门禁。
- Host-regression isolation hardening (from auditing the new
  v0.2.44 code): a frontmatter skill name like `../../x` or an
  absolute path could make the install copy escape the isolated
  workspace and overwrite files outside it — only a single plain
  directory name is accepted now, duplicate skill names error
  out, both refused before copying or running the host (exit 3,
  bilingual). A host exiting 0 without a completion marker
  (result / turn.completed / actual_skill: line), or with
  truncated output, no longer fabricates an actual=none record;
  it is an environment failure (exit 3). Naming different hosts
  in `--host` and `--host-exec` is now a usage error instead of
  silently leaving measured records ungated.

## [0.2.44] - 2026-12-29

### Added / 新增

- 自动宿主回归 `skill test --host-exec claude-code|codex`：
  pipefit 亲自调用本机已登录宿主 CLI，在隔离临时工作区逐条
  真跑用例（skill 项目本地安装、stdin 关闭、单条超时杀进程组、
  输出上限 1 MiB/流、Codex 只读沙箱+ephemeral+忽略用户配置、
  Claude Code 无权限绕过），从宿主事件流证据判定实际触发
  skill 与工具调用，生成 `pipefit-host-run/1` 记录
  （`--host-out`）并直接输出模拟-真实偏差；实际≠期望退出 1，
  宿主缺失/未登录/超时退出 3 中英报错、绝不伪造记录。
  配套 `--host-bin`/`--host-cmd` 模板（{prompt}/{cwd}/{case_id}/
  {model}，不经 shell）/`--host-model`/`--host-timeout`/
  `--host-isolated-home`。默认行为不变：不加 `--host-exec`
  绝不运行宿主。零依赖保持。
- Automatic host regression `skill test --host-exec
  claude-code|codex`: pipefit drives the locally installed,
  logged-in host CLI itself, one fresh session per case in an
  isolated temp workspace (project-local skill install, closed
  stdin, per-case timeout with process-group kill, 1 MiB/stream
  output cap, Codex read-only sandbox + ephemeral +
  ignore-user-config, Claude Code with no permission bypass),
  decides the actually-triggered skill and tool calls from host
  event evidence, emits `pipefit-host-run/1` records
  (`--host-out`) and the sim-vs-real deviation report in the
  same run. Actual != expected exits 1; missing host / not
  logged in / timeout exits 3 with a bilingual message and no
  fabricated record. Companions: `--host-bin`, `--host-cmd`
  template ({prompt}/{cwd}/{case_id}/{model}, no shell),
  `--host-model`, `--host-timeout`, `--host-isolated-home`.
  Default behavior unchanged: without `--host-exec` no host
  ever runs. Zero dependencies kept.

## [0.2.43] - 2026-12-29

### Fixed

- A `pipefit.toml` saved with a UTF-8 BOM (Windows Notepad /
  PowerShell default) no longer fails as a broken config
  (exit 2 with an invisible character in the error); the BOM
  is stripped before parsing, same as every other user file
  pipefit reads (cases, host-run records, baselines, locks).

## [0.2.42] - 2026-12-29

### Added

- Team config `pipefit.toml`: record reviewed skill-lint
  findings at the repo root — suppress a `PF-SKILL-*` rule or
  move its severity (both directions), always with a required
  `reason`, optional `expires` date (after which the finding
  resurfaces with a reminder; 30-day heads-up included),
  optional `paths`/`files` scope, and a team `strict` gate.
  `skill validate`/`pack` discover the nearest `pipefit.toml`
  upward (`--config`/`--no-config` override; GitHub Action
  `config`/`no-config` inputs). Suppressed findings stay
  visible in human/JSON/SARIF/GitHub-annotation reports with
  the reason (SARIF `suppressions`, kind `external`) and only
  stop counting toward the gate; stale entries that match
  nothing are reported. Loading/safety-critical codes
  (E001/E002/E011/E013/E043/E070) cannot be suppressed or
  downgraded, unknown codes/keys and broken configs are usage
  errors (exit 2), never silent fall-backs. Guide:
  docs/team-config.md; sample: examples/team-config/.
- pre-commit example config (`examples/pre-commit-config.yaml`)
  alongside the existing hook and docs/pre-commit.md.
- Editor integration examples (`examples/editor/`): VS Code
  tasks + problemMatcher (findings in the Problems panel,
  parsing `--format github`), Neovim `vim.diagnostic` snippet
  (`:PipefitLint`, suppressed findings as HINT with reason),
  JetBrains External Tool setup. All call the local CLI; team
  config applies automatically.

### Fixed

- Stale suite links now point at the renamed guardvet repo
  (docs/pre-commit.md, docs/probe.md, docs/skill-lint-rules.md).

### 新增（中文）

- 团队配置 `pipefit.toml`：把审过的技能包诊断决定写进仓库
  根目录——抑制一条 `PF-SKILL-*` 规则或双向调整严重度，
  必须带 `reason` 理由，可设 `expires` 过期日（过期后诊断
  重现并提醒，提前 30 天预警），可按 `paths`/`files` 限定
  范围，可开团队 `strict` 门禁。`skill validate`/`pack`
  自动向上发现最近的 `pipefit.toml`（`--config`/`--no-config`
  覆盖；GitHub Action 新增 `config`/`no-config` 输入）。
  被抑制的诊断在人类/JSON/SARIF/GitHub 注释四种报告里都
  还在并标明理由（SARIF `suppressions`，kind 为 `external`），
  只不再计入门禁；匹配不到任何诊断的失效条目会被提醒。
  关乎加载与安全的编号（E001/E002/E011/E013/E043/E070）
  不能抑制或降级；未知编号/键与坏配置一律用法错误退出 2，
  绝不静默降级。说明：docs/team-config.md；示例：
  examples/team-config/。
- pre-commit 示例配置（`examples/pre-commit-config.yaml`），
  与既有钩子和 docs/pre-commit.md 配套。
- 编辑器集成示例（`examples/editor/`）：VS Code tasks +
  problemMatcher（诊断进「问题」面板，解析
  `--format github`）、Neovim `vim.diagnostic` 片段
  （`:PipefitLint`，抑制项以 HINT 显示带理由）、JetBrains
  外部工具配置。都调用本机 CLI，团队配置自动生效。

### 修复（中文）

- 套件旧链接更新到改名后的 guardvet 仓库
  （docs/pre-commit.md、docs/probe.md、docs/skill-lint-rules.md）。

## [0.2.41] - 2026-12-29

### Added

- `skill validate --format sarif|github|json|human`: SARIF
  2.1.0 report for GitHub Code Scanning (rules deduplicated by
  diagnostic code, source provenance in properties, stable
  partial fingerprints), and GitHub workflow-command output
  for PR inline annotations. `--json` remains the spelling of
  `--format json`; conflicting shapes are a usage error.
- GitHub Action skill mode emits PR inline annotations by
  default (`annotations: "false"` disables) and always writes
  a SARIF report (`sarif-path` input/output).
- `examples/skill-sarif.yml`: complete upload-sarif example
  (Chinese/English) — lint, upload to Code Scanning, then
  gate on the lint outcome.

### 新增（中文）

- `skill validate --format sarif|github|json|human`：SARIF
  2.1.0 报告供 GitHub Code Scanning（规则按诊断代码去重、
  来源出处进 properties、稳定 partial fingerprints），以及
  GitHub 工作流命令输出供 PR 行内注释。`--json` 仍是
  `--format json` 的等价写法；格式冲突报用法错误。
- GitHub Action 技能模式默认输出 PR 行内注释
  （`annotations: "false"` 可关），并始终写 SARIF 报告
  （`sarif-path` 输入/输出）。
- `examples/skill-sarif.yml`：完整 upload-sarif 示例
  （中英双语）——体检、上传 Code Scanning、再按结果门禁。

## [0.2.40] - 2026-12-29

### Fixed

- Empty `actual_skill`/`expect_skill` no longer parses as
  `none`: the `--record` template ships `actual_skill: ""` as
  an unfilled placeholder, and once the other fields were
  filled in that placeholder silently became a measured
  "nothing triggered" observation. Empty (or whitespace) is
  now an error in host-run records (YAML and JSON) and in a
  case's `expect_skill`; write `none` explicitly for no skill.
  空的 `actual_skill`/`expect_skill` 不再当 `none` 解析：
  `--record` 模板的 `actual_skill: ""` 是未填占位，其余字段
  填好后它会悄悄变成一条实测「没触发」记录。现在空值
  （含纯空白）在 host-run 记录（YAML 与 JSON）和用例
  `expect_skill` 里都报错；没触发请明写 `none`。

## [0.2.39] - 2026-12-29

### Added

- Host-run records grow the full observation shape, still
  `pipefit-host-run/1` and backward compatible: optional
  `model_version`, verbatim `prompt`, recorded `expect_skill`,
  `tool_calls`, and `outcome_matches_expected` join the required
  host/host_version/model/date/actual_skill. Deviation rows flag
  `prompt_matches`/`expect_matches` when a record's prompt or
  expectation drifted from the case, and JSON rows carry every
  field for direct copying into the compatibility matrix.
  Records also import as JSON (`{"format":"pipefit-host-run/1",
  "runs":[...]}` or a bare array) through the identical field
  validation. New `skill test --record <file>` writes a fill-in
  skeleton from the cases (prompt/expectation prefilled,
  observation placeholders rejected by the parser until filled,
  refuses to overwrite) — a template, never data; pipefit still
  runs no host.
  真实宿主记录补全观测字段（仍 pipefit-host-run/1、向后兼容）：
  可选 model_version、原样 prompt、记录的 expect_skill、
  tool_calls、outcome_matches_expected；偏差行标
  prompt_matches/expect_matches，JSON 行带齐字段可直接进兼容
  矩阵。记录支持 JSON 导入（同一套校验）。新增
  `skill test --record` 生成填空骨架（模板不是数据，未填占位
  被解析器拒绝，拒绝覆盖）；pipefit 仍不跑宿主。
- `skill.lock` source pinning (optional fields; old locks parse
  unchanged and re-render byte-identical without source data):
  `source-repository`/`source-commit`/`source-skill-path`
  auto-detected read-only from the enclosing git checkout
  (`.git` parsed, `git` never executed, remote URL userinfo
  stripped so credentials cannot leak into a committed lock),
  `source-version` from frontmatter, plus author-declared
  `dependencies`, `network: none|optional|required`, and
  `remote-resources` URL+SHA-256 pins preserved across re-locks.
  `--check` fails on repository/path/version drift, reports a
  moved commit as a provenance note (a lock committed to its own
  repo can never contain the commit that adds it; content is
  pinned by file hashes), and never fetches remote resources.
  skill.lock 来源锁定（可选字段，旧 lock 照常解析）：仓库/
  commit/skill 路径从 git 检出只读探测（不执行 git、剥 URL
  凭据），版本取 frontmatter，另有作者声明的 dependencies/
  network/远程资源哈希（重锁保留）。`--check` 对仓库/路径/
  版本漂移失败，commit 变化只提示（来源记录，内容靠文件哈希
  锁定），远程资源永不联网抓取。
- Rule sources: every `PF-SKILL-*` finding now carries a
  `source` object (kind `spec`/`host-doc`/`advisory`, official
  URL when one exists, host, checked date 2026-12-29,
  affects-loading) in validate JSON, human output, and MCP —
  additive only. Spec rules link agentskills.io, host-doc rules
  link the Claude Code / Codex docs, advisory rules claim no
  official link. Per-rule table in docs/skill-lint-rules.md,
  matrix in docs/compatibility.md.
  规则来源：每条 PF-SKILL 诊断带 `source`（spec/host-doc/
  advisory、官方链接、宿主、核对日期 2026-12-29、是否影响
  加载），validate JSON/人类输出/MCP 同步，只增字段。作者
  建议不冒充官方标准；逐条表见 docs/skill-lint-rules.md。

## [0.2.38] - 2026-12-29

### Added

- Real host-run records and sim-vs-host deviation reporting:
  `pipefit skill test --host-run <file.yaml>` parses
  `pipefit-host-run/1` records (case / host / host_version /
  model / date / actual_skill; any missing field is an error,
  `host: both` is rejected — a real run happens on one host)
  and joins them onto the simulated results by (case, host).
  Each record is classified `agree` / `sim-overpredict` /
  `sim-underpredict` / `wrong-skill`, with `host_pass`
  (host vs case expectation) tracked separately; records with
  no simulated counterpart are reported as `unmatched`, never
  dropped. `--fail-on-deviation` turns any deviation into a
  CI failure (default: report only). JSON gains a `host_run`
  object labelled as recorded real observations, kept separate
  from simulated rows. pipefit still runs no host and produces
  no measured data — the compatibility matrix's host-run rows
  stay "to fill" until real runs are recorded; collection
  protocol and a fully-commented template (running it as-is
  errors, so it cannot pose as data) are in
  `examples/skill-compat/host-run.template.yaml`, format and
  deviation classes in `docs/compatibility.md`.
  真实宿主实测记录与模拟偏差报告：`skill test --host-run`
  解析 `pipefit-host-run/1` 记录（用例/宿主/宿主版本/模型/
  日期/实际触发，缺字段报错，`host: both` 拒绝——一次真实
  运行只在一个宿主），按（用例， 宿主）与模拟结果对比，
  逐条分类 agree / sim-overpredict / sim-underpredict /
  wrong-skill，宿主是否符合期望另记 `host_pass`；无模拟
  对应项的记录标 `unmatched` 保留不丢。`--fail-on-deviation`
  把偏差变成 CI 失败（默认只报告）。JSON 新增 `host_run`
  对象并标明为真实观测记录，与模拟行分开。pipefit 仍不运行
  宿主、不产生实测数据——兼容矩阵的 host-run 行在真实运行
  记录出现前保持「待填」；采集规程与全注释模板（照抄运行
  会报错，无法冒充数据）见
  `examples/skill-compat/host-run.template.yaml`，格式与
  偏差分类见 `docs/compatibility.md`。

### Fixed

- Host-run `date` validation checked the `YYYY-MM-DD` shape
  only, so impossible calendar dates (`2026-13-01`,
  `2026-02-30`, Feb 29 in a non-leap year) parsed as measured
  observations. Dates must now exist on the calendar (leap
  years honoured).
  host-run 的 `date` 此前只验 `YYYY-MM-DD` 形状，不存在的
  日历日期（如 `2026-13-01`、`2026-02-30`、非闰年 2 月
  29 日）也能当实测记录解析。现要求日期在日历上真实存在
  （含闰年规则）。

## [0.2.37] - 2026-12-29

### Fixed

- `skill test` trigger simulation: a skill squeezed out of the
  host listing entirely (`omitted` under budget pressure) could
  still "trigger" on its name alone, because scoring always
  prepended the name to the visible text — an omitted skill
  scored 1.0 and passed its case even though the host shows
  neither its description nor its name. Omitted entries now
  score zero and cannot be predicted; `name-only` entries
  (description dropped, name still listed) may still match on
  the name. This makes the simulation honest to its stated
  rule: score only what the host would actually show.
  修 `skill test` 触发模拟：被预算挤出宿主清单的 skill
  （omitted）此前仍能靠名字得分触发——打分总是把名字拼在
  可见文本前，omitted 的 skill 能拿 1.0 分并通过用例，
  但宿主此时连它的名字都不展示。现在 omitted 不计分、
  不会被预测触发；name-only（描述被挤掉、名字还在）仍可
  按名字匹配。模拟回归其明示规则：只按宿主实际展示打分。

## [0.2.36] - 2026-12-29

### Fixed

- `skill lock` round-trip: paths/names YAML would misread
  (`notes #1.md` read back as `notes`, leading quotes, trailing
  spaces, control characters such as a newline in a filename)
  are now quoted with escapes on write, so a freshly written
  lock passes its own `--check` instead of reporting
  added+missing drift. Plain paths stay plain; existing locks
  are byte-unchanged. `parse_lock` also rejects crafted locks
  it previously passed silently: duplicate file entries,
  malformed sha256 (not 64 hex), missing `bytes:`, missing
  `name:`; `--check` compares byte counts as well as hashes.
  修 `skill lock` 往返：YAML 会误读的路径/name（`notes #1.md`
  被读成 `notes`、引号开头、尾随空格、文件名含换行等控制
  字符）写 lock 时加引号转义，新写的 lock 能过自己的
  `--check`，不再报 added+missing 假漂移；普通路径保持裸写、
  旧 lock 逐字节不变。伪造 lock 不再静默放行：重复文件条目、
  畸形 sha256、缺 bytes/name 直接报错，`--check` 同时比对
  字节数。

## [0.2.35] - 2026-12-29

### Added

- Skill compatibility testing, first step: `pipefit skill test
  <dir>... --cases <file.yaml>` runs versioned trigger cases
  (`pipefit-skill-tests/1`: prompt / expect_skill / lang / host)
  through an offline lexical simulation (`lexical/1`) over each
  host's visible listing (describe caps/budget + token overlap),
  reporting per-case results and per-(host, skill) simulated
  rates, with `--baseline`/`--fail-on-regression` CI gating.
  It is explicitly not a measured host trigger rate.
  `pipefit skill lock <dir>` writes a deterministic `skill.lock`
  (`pipefit-skill-lock/1`: file hashes, rule versions, platforms,
  allowed-tools, cases hash, last-test summary); `--check`
  reports changed/missing/added drift plus allowed-tools
  permission changes. `skill.lock` is now a known top-level
  entry for validate. Spec: docs/skill-compat.md; trigger
  compatibility matrix skeleton in docs/compatibility.md;
  example in examples/skill-compat/.
  Skill 兼容性测试第一步：`skill test` 用版本化触发用例
  （pipefit-skill-tests/1）跑离线词法模拟（lexical/1，宿主清单
  可见文本 + 词重叠），出每用例结果与每（宿主, skill）模拟率，
  支持 --baseline/--fail-on-regression 门禁；明确不是实测宿主
  触发率。`skill lock` 写确定性 skill.lock（文件哈希/规则版本/
  平台/allowed-tools/用例哈希/最近测试摘要），`--check` 报漂移
  与权限变化。

## [0.2.34] - 2026-12-29

### Fixed

- Three false positives found by field-checking real skills.
  `PF-SKILL-E040`: pipe-to-shell patterns (`| sh`, `| bash`) now
  require a word boundary after the shell name, so markdown table
  cells like `| Ship` / `| Sheet` no longer match, while a real
  `curl ... | sh` still reports — even when a table cell earlier in
  the same file contains the substring first.
  `PF-SKILL-E030`: markdown-syntax placeholder targets
  (`[text](link)`, `[text](url)`, `[[Note%20Name.md]]`) are no
  longer reported as missing files; only bare placeholder words
  with no directory and no extension (plus generic `Note Name.md`
  stems) are exempt — a target with a directory or a real filename
  still must exist. Also, `path:line` citations
  (`scripts/eval.ts:8`) now resolve to the file: the `:line`
  (or `:line:col`) suffix is stripped before the existence check,
  and a truly missing file is reported by its stripped path.
  修三类实检误报：E040 管道进 shell 须词边界，表格 `| Ship`、
  `| Sheet` 不再误报，真 `curl ... | sh` 仍报；E030 占位链接
  `[text](link)`、`[text](url)`、`[[Note%20Name.md]]` 不再当
  缺失文件（仅无目录无扩展名的占位词豁免，带目录/真文件名的
  引用仍须存在）；`scripts/eval.ts:8` 这类 path:line 引用剥掉
  行号后查文件，真缺失时按剥后路径报告。

## [0.2.33] - 2026-12-29

### Changed

- Positioning narrowed: pipefit is a CI checker for Claude Code /
  Codex skills. README first screen is now one command plus the
  GitHub Action example; install order puts verifiable release
  packages and crates.io first, `curl | sh` demoted to a secondary
  collapsed option. `probe` is explicitly secondary and renamed in
  prose to Agent Automation Readiness (automation surface, not
  software quality); detailed probe/MCP/security material moved to
  `docs/probe.md`, `docs/mcp.md`, `docs/security.md`.
  定位收窄：pipefit 是 Claude Code / Codex Skill 的 CI 检查工具。
  README 首屏只留一条命令与 Action 示例；安装以可校验的
  Release 包与 crates.io 优先，`curl | sh` 降为次要折叠项；
  `probe` 明确定位为次要能力，口径改为 Agent Automation
  Readiness（自动化接口面，不是软件质量分）；详细内容移入
  `docs/probe.md`、`docs/mcp.md`、`docs/security.md`。

### Added

- `docs/compatibility.md`: per-rule source tags ([spec] Agent
  Skills / [host-doc] Claude Code or Codex / [advisory] pipefit
  guidance) so author heuristics are never mistaken for official
  standards; known ambiguities (1536 basis, W024 wording) stated.
- `examples/broken-skills/`: five deliberately broken skills, one
  planted mistake and exactly one finding each (W025/E030/W024/
  E040/W022), verified against the shipped binary.
- Release trust chain: GitHub Artifact Attestations (SLSA
  provenance) for every release asset plus `sbom.spdx.json`
  (SPDX 2.3, honestly scoped to the zero-dependency CLI crate;
  desktop installer closure not enumerated). Verify with
  `gh attestation verify <file> --repo xiaoyuzhou21/pipefit`.
  新增兼容矩阵（规则来源标注）、五个故意写坏的技能样本、Release
  构建证明与 SBOM。

## [0.2.32] - 2026-12-29

### Fixed

- Windows reserved device names now also cover the superscript
  forms `COM¹`–`COM³` / `LPT¹`–`LPT³` (Microsoft's naming guidance
  reserves them; Windows reads those superscript digits as digits)
  and the console stream names `CONIN$` / `CONOUT$` (DOS device
  list, Windows 8+), with any extension, at validate, pack and
  verify (`PF-SKILL-E070`). Before, a skill shipping e.g.
  `references/COM¹.txt` or `CONIN$.txt` validated and packed fine
  on Unix but could not be extracted as a regular file on Windows.
  Windows 保留设备名现在也覆盖上标形式 `COM¹`–`COM³` /
  `LPT¹`–`LPT³`（微软命名规范明文保留，Windows 把这些上标数字
  当数字读）与控制台流名 `CONIN$` / `CONOUT$`（Windows 8+ 的
  DOS 设备名单），带任何扩展名都算，validate、pack、verify
  三处一律拒绝（`PF-SKILL-E070`）。此前带
  `references/COM¹.txt`、`CONIN$.txt` 之类文件的 skill 在 Unix
  上能校验、能打包，到 Windows 上却解不成普通文件。

## [0.2.31] - 2026-12-28

### Fixed

- Skill entry names with control characters or Windows-illegal
  characters (`<>"|?*`) are now rejected (`PF-SKILL-E070`) at
  validate, pack and verify. Before, a file name containing a
  newline validated and packed fine, then failed pipefit's own
  `skill verify` because the line-based `MANIFEST.sha256` split
  the name in two; Windows-illegal names packed on Unix but could
  not be extracted on Windows. 文件名含控制字符或 Windows
  非法字符（`<>"|?*`）现在在 validate、pack、verify 三处
  一律拒绝（`PF-SKILL-E070`）。此前含换行的文件名能通过校验
  并打包成功，却过不了 pipefit 自家的 `skill verify`（逐行
  清单把文件名劈成两行）；Windows 非法名在 Unix 上能打包、
  到 Windows 上根本解不开。

## [0.2.30] - 2026-12-28

### Fixed

- `skill fix` now refuses a symlinked `SKILL.md`
  (`PF-SKILL-E013`, exit 1, bilingual) instead of reading through
  the link and, on `--apply`, silently replacing it with a
  regular file while the real target stayed unrepaired. The
  `--apply` temp file is also created with `create_new`, so a
  pre-planted symlink or file at the temp path is never followed
  or clobbered. `skill fix` 现在拒绝符号链接的 `SKILL.md`
  （`PF-SKILL-E013`，退出码 1，中英双语），不再读穿链接后在
  `--apply` 时静默把链接换成普通文件、真目标却没修到；落盘
  临时文件改用 `create_new`，预埋的链接/文件不会被跟随或覆盖。

## [0.2.29] - 2026-12-28

### Added

- `pipefit skill fix <dir>`: conservative frontmatter repairs with
  a dry-run diff preview by default (exit 1 while repairs are
  pending, nothing written); explicit `--apply` writes atomically.
  Over-long `description` is shortened at sentence boundaries
  keeping the trigger sentence (author's own text only, nothing
  invented), a missing trigger phrase is completed from the
  skill's name for the author to reword, frontmatter is reordered
  to the canonical field order, duplicate keys are dropped, `name`
  is aligned with the folder, and `when_to_use`/`compatibility`
  are trimmed to their budgets. The body is preserved
  byte-for-byte, diffs redact secret-shaped tokens, and `--json`
  emits the plan machine-readably (bilingual details). 新增
  `skill fix`：默认 dry-run 出 diff 不落盘，`--apply` 才原子写盘；
  只修 frontmatter、正文逐字节不动，超长描述按句子截断保触发句、
  缺触发语用 skill 名补全待改写、字段重排、删重复键、name 对齐
  文件夹；diff 脱敏，支持 `--json` 与中英输出。

- Benchmark report merged into `docs/benchmark/`: 201 public skill
  packages from 18 GitHub repos (pipefit 0.2.22, 2026-12-28),
  pass rate 72.1%, strict 24.9%, with method, sample bias, data
  and reproduction scripts. 基准报告合入 `docs/benchmark/`（201 包 /
  18 仓，通过率 72.1%，严格 24.9%，含口径、偏差、数据与复现脚本）。

### Fixed

- Prose `license:` values (e.g. `Complete terms in LICENSE.txt`,
  `Apache-2.0 / MIT`) are no longer parsed as missing-file
  references (E030); only a whitespace-free path-like token is
  checked as a bundled file. The benchmark found 9
  anthropics/skills packages failing only on this; recomputed on
  that sample the pass rate moves 72.1% -> 76.6%. 散文式
  `license:` 不再误报 E030 引用文件不存在；基准样本通过率回算
  72.1% -> 76.6%。

## [0.2.28] - 2026-12-28

### Added

- Three-level diagnostic severity (`error` / `warning` / `info`)
  with a fix suggestion and a docs link on every diagnostic.
  Skill findings gain additive JSON fields `fix`, `fix_zh`,
  `docs` (per-code advice, link straight to the rule-registry
  anchor) and an `infos` count; human output prints the fix and
  link under each finding. New info code `PF-SKILL-I042` flags
  placeholder text (TODO/TBD/lorem ipsum) left in the body —
  advisory only, never fails, even under `--strict`. Probe
  checks gain `severity` (fail=error, partial=warning,
  pass=info) and `docs` alongside their existing fix text, in
  both `--json` and MCP output. 诊断分三级
  （error/warning/info），每条诊断都带修复建议与文档链接：
  skill 诊断 JSON 新增 `fix`/`fix_zh`/`docs` 与 `infos` 计数，
  人类输出逐条打印；新 info 编号 `PF-SKILL-I042` 提示正文
  残留占位文字，永不失败；probe 检查新增 `severity` 与 `docs`。
- Deterministic mutation fuzzing in the regular test suite
  (zero dependencies, seeded xorshift mutator — no cargo-fuzz
  dependency tree): ~5,600 mutated samples per run across
  SKILL.md validation (invalid UTF-8, oversized files, 50k-key
  frontmatter, symlink loops, deep nesting), both JSON parsers,
  MCP messages, and the ZIP reader/pack verifier. Hostile input
  must yield a graceful error, never a panic or hang.
  零依赖确定性变异 fuzz 进常规测试：每轮约 5600 个变异样本
  覆盖 SKILL.md 校验（非法 UTF-8、超大文件、符号链接环、
  深嵌套）、两个 JSON 解析器、MCP 消息与 ZIP 读取/验证。

### Changed

- Exit codes are now fixed and uniform: `0` pass, `1` findings
  or gate failure, `2` usage error, `3` internal/IO failure
  (pipefit itself could not complete — unwritable output,
  unreadable `--file`/baseline/verify pack, pack IO failure,
  broken MCP stdout, caught internal error). Previously those
  IO failures exited `1` (or `2` for `--file`/baseline), which
  CI could not tell apart from a verdict on the target; they
  now exit `3`. Findings, gates, usage errors and probe
  spawn failures keep their previous codes. 退出码固定为
  0 通过 / 1 有问题 / 2 用法错 / 3 内部或 IO 失败；此前
  IO 失败混在 1（或 2）里，现统一为 3，其余不变。
- No panics on user input: production code is now lint-denied
  `unwrap`/`expect`/`panic` (the last few reachable ones became
  graceful errors), `panic = "abort"` was removed from the
  release profile, and `main()` catches any residual panic into
  exit `3` with a graceful message instead of aborting.
  生产代码禁用 unwrap/expect/panic（lint 强制），去掉
  `panic = "abort"`，残余 panic 被捕获为退出码 3。

## [0.2.27] - 2026-12-28

### Fixed

- SKILL.md frontmatter scalars now decode the way the hosts' YAML
  parsers do, in both `skill validate` and `describe` (one shared
  decoder): single-quoted `''` is a literal quote, double-quoted
  escapes (`\"`, `\\`, `\n`, `\t`, `\uXXXX`, ...) are decoded, and a
  trailing ` # comment` is not part of the value. Previously
  `description: 'Use when it''s demo time.'` was measured with the
  doubled quote, `"say \"hi\""` kept its backslashes, and a quoted
  value followed by a comment kept its quotes and the comment —
  so length limits, trigger-word checks and listing simulation
  judged a different description than the host actually loads.
  Unknown escapes and unterminated quotes stay literal rather than
  being dropped or guessed. Also added the TensorBlock MCP Index
  badge (listing merged upstream; PR #13 conflicted with the Glama
  badge, so applied manually) and synced the skill-CI example pin.
  SKILL.md frontmatter 标量现按宿主 YAML 解析器的方式解码，
  `skill validate` 与 `describe` 共用同一解码器：单引号 `''`
  还原为一个引号，双引号转义（`\"`、`\\`、`\n`、`\t`、
  `\uXXXX` 等）正确解码，行尾 ` # 注释` 不再算进值里。此前
  `'Use when it''s demo time.'` 会带着双写引号被测量，
  `"say \"hi\""` 保留反斜杠，引号值后带注释还会把引号和注释
  一起算进描述——长度上限、触发词检查和清单模拟判的都不是
  宿主实际加载的那份描述。未知转义与未闭合引号保持原样，
  不丢弃、不猜测。另加 TensorBlock MCP Index 徽章（上游收录
  已合并；PR #13 与 Glama 徽章冲突，改为手动应用），并同步
  skill-CI 示例的版本钉。

## [0.2.26] - 2026-12-28

### Fixed

- Both JSON parsers (MCP transport / `--baseline`, and `describe`'s
  MCP-config / `--probe` parser) now enforce strict RFC 8259:
  numbers must match `-?(0|[1-9][0-9]*)(\.[0-9]+)?([eE][+-]?[0-9]+)?`
  and stay finite, strings reject raw control characters, and only
  space/tab/LF/CR count as whitespace. Previously a config with
  `"args":[01]` or a raw newline inside a string — invalid JSON the
  real host rejects outright — was reported clean by `describe`,
  and `1e999` became infinity that serialized back as the invalid
  token `inf`. A lone high surrogate also no longer swallows the
  following escape. `app/README.md` download link pointed at the
  nonexistent `app-v*` tag (404); desktop assets live on the plain
  `v*` Release page since 0.2.24.
  两个 JSON 解析器（MCP 传输/`--baseline` 与 describe 的 MCP
  配置/`--probe`）现严格按 RFC 8259：数字语法与有限性、字符串
  拒绝裸控制字符、空白只认空格/Tab/LF/CR。此前 `"args":[01]`
  或字符串里裸换行这类真宿主直接拒绝的配置会被 describe 报
  clean，`1e999` 还会变成无穷并回写成非法 token `inf`；孤高
  代理也不再吞掉后续转义。app/README.md 下载链接原指向不存在
  的 `app-v*` tag（404），桌面资产自 0.2.24 起在普通 `v*`
  Release 页，现已修正。

## [0.2.25] - 2026-12-28

### Fixed

- GitHub Action `description` shortened to 84 characters (Marketplace
  requires <125). Action 描述缩短到 84 字符（Marketplace 要求 <125）。

## [0.2.24] - 2026-12-28

### Fixed

- `pipefit describe`: the JSON parser for MCP configs and `--probe`
  responses now caps nesting at 128 levels, matching the main parser.
  A deeply nested config previously aborted the process with a stack
  overflow instead of being reported as a malformed MCP config
  (exit 1). describe 的 MCP 配置/`--probe` 响应 JSON 解析新增 128 层
  嵌套上限（与主解析器一致）；此前深嵌套配置会栈溢出 abort，
  现在按 malformed MCP config 报告（exit 1）。

## [0.2.23] - 2026-12-28

### Added

- Public spec registry `docs/skill-lint-rules.md` (**skill-lint/1**):
  every `PF-SKILL-*` code with severity and rule, versioning promise
  (codes never reused/redefined), JSON/exit-code contract, and the
  score-badge spec (static SVG + shields.io endpoint JSON, honest-use
  notes). Real self-probe badge example in `examples/badge/`
  (v0.2.22, 100/100 A snapshot). README (zh/en) links the spec from
  the Badge and Skill sections. Docs only; no behaviour change.
  公开规范注册表 skill-lint/1 + 分数徽章规范与真实自检示例，
  中英 README 加规范/徽章入口。仅文档，行为不变。
- pre-commit hook `pipefit-skill-lint` (`.pre-commit-hooks.yaml` +
  `docs/pre-commit.md`, zh/en): lints the skill directories touched by
  a commit; exits 2 with a clear message when pipefit is not on PATH
  instead of pretending to pass. 新增 pre-commit 钩子：只 lint 本次
  提交触及的技能目录；工具不在 PATH 时明确报 exit 2，不假装通过。

### Changed

- `action.yml` default-version fallback and README download tables
  synced to v0.2.23; `server.json` version aligned with the crates.io
  release. action.yml 默认版本兜底与 README 下载表同步 v0.2.23，
  server.json 版本与 crates 发布一致。

## [0.2.22] - 2026-12-28

### Added

- `pipefit describe`: skill/MCP listing-visibility audit merged in
  from descfit. 新增 describe 子命令：技能/MCP 上架可见度审计
  （由 descfit 并入）。

## [0.2.21] - 2026-12-28

### Fixed

- Windows checkouts rewrote text files to CRLF, so the bundled
  sample skill tripped pipefit's own `PF-SKILL-W015` and Windows
  CI failed. Added `.gitattributes` (`* text=auto eol=lf`):
  skill packs are byte-faithful, so hashes now match across
  platforms. No code or scoring change.
- Windows 检出把文本文件改写成 CRLF，自带示例 skill 触发
  pipefit 自己的 `PF-SKILL-W015`，Windows CI 失败。新增
  `.gitattributes`（`* text=auto eol=lf`）：skill 包字节
  保真，哈希跨平台一致。无代码或评分变更。

## [0.2.20] - 2026-12-28

### Added

- `pipefit skill validate <dir>...` lints many skill folders in
  one run (`validate skills/*` in CI): per-dir blocks plus a
  summary line, exit 1 if any folder fails the gate; `--json`
  wraps the unchanged per-dir objects in a `results[]` envelope
  with overall `ok`. Single-dir output is unchanged. `pack` and
  `verify` still take exactly one path.
- `pipefit skill validate <目录>...` 一次 lint 多个技能文件夹
  （CI 里 `validate skills/*`）：逐目录报告加汇总行，任一
  未过门禁退出码 1；`--json` 把不变的单目录对象包进
  `results[]` 并给出总 `ok`。单目录输出不变。`pack` 与
  `verify` 仍只接受一个路径。

## [0.2.19] - 2026-12-28

### Added

- `pipefit skill validate --strict` / `pack --strict`: warnings
  fail the gate too (exit 1; JSON gains `"strict"` and `ok`
  reflects the gate result), and strict pack refuses to write an
  archive for a skill that still has warnings. Default behavior
  is unchanged (warnings pass). `verify` rejects `--strict`
  (it has no warning level) instead of ignoring it.
- 新增 `pipefit skill validate --strict` / `pack --strict`：
  警告也算门禁失败（退出码 1；JSON 新增 `"strict"`，`ok`
  反映门禁结果），strict 打包拒绝为仍带警告的 skill 写归档。
  默认行为不变（警告放行）。`verify` 无警告级，拒绝
  `--strict` 而非静默忽略。

## [0.2.18] - 2026-12-28

### Fixed

- CLI scoring fairness: a `--help` that documents the *absence* of
  a prompt ("never asks are you sure", "no [y/n] prompt") no longer
  loses `headless` points for the denial itself, and a denied
  option line ("--json is not supported") no longer counts as
  "options listed" for `help-quality`. Real prompts and advertised
  options keep their effect, and a denied mention does not cancel
  a real one elsewhere. Scores move only where the old bare
  substring scan misread a denial — not a rubric change.
- 修复 CLI 评分公正性：`--help` 写明「从不弹提示」（如 never
  asks are you sure、no [y/n] prompt）不再因否定句本身丢
  `headless` 分；被否认的选项行（如 --json is not supported）
  不再算作 `help-quality` 的「列出选项」。真实提示与真实选项
  照常生效，否定提及不抵消别处的真实提及。仅旧裸子串扫描
  误读否定句处分数变化，不是规则变更。

### Added

- **descfit 并入 pipefit**：新增 `pipefit describe` 子命令
  （`check/scan/simulate/mcp/stress`，中英界面、JSON、退出码与
  descfit 0.1.0 一致），模拟 Claude Code / Codex 技能清单可见性
  （截断/只剩名字/省略、丢失触发词）与 MCP token 账单；密钥脱敏
  标准不变（URL/command/参数/env/header 值永不回显，金丝雀回归
  测试随迁）。MCP 新增 `describe_check/describe_simulate/describe_scan`
  工具（旧名 `descfit_*` 兼容）。descfit 仓归档，crates 上的
  descfit 0.1.0 保留但不再更新，请改用 `cargo install pipefit`。
  Merged descfit into pipefit as `pipefit describe`; the descfit
  repo is archived.

- 技能包 lint 大扩充（对齐 Claude Code / Codex 共用的 Agent Skills
  规范）：`skill validate` 现在逐项检查 frontmatter 完整性与格式
  （`name` 1–64 字符小写 kebab-case、应与文件夹名一致；
  `description` 1–1024 字符且含「做什么 + 当用户……时使用」触发语；
  `compatibility` ≤500、`version`/`tags`/布尔字段/`allowed-tools`
  收窄等可选字段格式；重复键、未知字段、块标量、嵌套 `metadata:`）、
  正文与上下文预算（正文为空报错，SKILL.md 超 500 行或约 5000
  估算 token 警告并建议拆到 `references/`）、目录结构（惯例顶层
  条目、隐藏/构建垃圾、空目录、嵌套 SKILL.md、Codex
  `agents/openai.yaml` 界面字段）、引用存在性（Markdown 链接 +
  行内代码路径、大小写敏感、逃逸、孤儿 reference），以及扩充的
  危险指令与内嵌秘密扫描。每条诊断带稳定代码 `PF-SKILL-*`
  （人类输出与 JSON 新增 `code` 字段，JSON 字段名仍英文，
  `message_zh` 保留）；硬规范上限为错误（退出 1、拒绝打包），
  质量/可移植问题为警告（退出 0）。示例技能包补
  `agents/openai.yaml`，新增 `examples/README.md` 一键 lint 说明与
  `examples/skill-ci.yml`；GitHub Action 新增 `skill-dir` /
  `fail-on-warning` 技能包 CI 模式与 `skill-ok` 等输出。
- Skill-pack lint expansion (aligned with the Agent Skills format
  shared by Claude Code and Codex): `skill validate` now checks
  frontmatter completeness and format (`name` 1-64 chars lowercase
  kebab-case, should match the folder; `description` 1-1024 chars
  with a "what + use when ..." trigger phrase; `compatibility`
  <= 500, `version`/`tags`/boolean/`allowed-tools` scoping;
  duplicate keys, unknown fields, block scalars, nested
  `metadata:`), body and context budget (empty body is an error;
  SKILL.md over 500 lines or ~5,000 estimated tokens warns and
  suggests moving detail to `references/`), directory structure
  (conventional top level, hidden/build junk, empty directories,
  nested SKILL.md, Codex `agents/openai.yaml` fields), reference
  existence (Markdown links plus inline-code paths, case-sensitive,
  escapes, orphan references), and a wider dangerous-instruction
  and embedded-secret scan. Every finding carries a stable
  `PF-SKILL-*` code (human output and a new JSON `code` field; JSON
  keys stay English, `message_zh` kept). Hard spec limits are
  errors (exit 1, pack refuses); quality/portability issues are
  warnings (exit 0). The example skill gains `agents/openai.yaml`;
  new `examples/README.md` one-command lint guide and
  `examples/skill-ci.yml`; the GitHub Action gains a `skill-dir` /
  `fail-on-warning` skill CI mode with `skill-ok` outputs.

## [0.2.16] - 2026-12-28

### Fixed

- `help-quality` and `docs-discoverability` were still bare
  substring scans, so a `--help` that explicitly denies everything
  earned full marks on both for the denials themselves: "no usage
  information is provided and no options are supported / no
  examples are provided" scored 4/4 help-quality, and "no config
  file is read; environment variables are ignored; there is no man
  page" scored 3/3 docs-discoverability — 7 points for saying no.
  These signals (plus the `commands:` heading behind
  `command-surface`) now go through the same denial-aware matching
  as the other prose signals; honest statements ("Usage: ...",
  "Examples:", "Environment:", "config file: ~/.config/...") keep
  their points, and a denied mention does not cancel a real one
  elsewhere in the help. Scores for tools whose only mention is a
  denial will drop — that is the checks working as documented, not
  a rubric change.
- 修复：`help-quality` 与 `docs-discoverability` 此前仍是裸子串
  扫描，明确否认一切的 `--help` 靠否定句本身在两项都拿满分
  （4/4 + 3/3，共 7 分）。这些信号（及 `command-surface` 的
  `commands:` 标题）现与其它散文信号一样做否定感知匹配；诚实
  声明照常得分，否定提及不抵消别处的真实提及。仅靠否定句
  得分的工具分数会下降——这是检查按文档工作，不是规则变更。

## [0.2.15] - 2026-12-28

### Added

- 界面中文化：帮助、体检报告、错误信息、skill 校验/打包/验证与
  MCP 工具说明全双语。默认跟随语言环境
  （`LC_ALL` > `LC_MESSAGES` > `LANG`，含 `zh` 即中文），任意位置的
  `--lang zh|en` 显式优先；JSON 字段名保持英文，新增
  `name_zh` / `detail_zh` / `message_zh` / `problems_zh` 值。
- Full Chinese interface: help, probe reports, errors, skill
  validate/pack/verify and MCP tool descriptions are bilingual.
  Language follows the locale by default (`LC_ALL` > `LC_MESSAGES`
  > `LANG`, containing `zh` means Chinese); an explicit
  `--lang zh|en` anywhere wins. JSON field names stay English,
  with additive `name_zh` / `detail_zh` / `message_zh` /
  `problems_zh` values. Scoring is unchanged.

## [0.2.14] - 2026-12-28

### Fixed

- The prose signals behind three checks were bare substring scans,
  so a `--help` that explicitly denies the capability earned the
  points for the denial itself: "NO_COLOR is ignored" scored the
  full 3/3 `color-control`, "exit codes are not documented"
  scored the 3 documented-exit-codes points, and "there is no
  confirmation flag" scored the full 5/5 `noninteractive-switch`
  — 11 points for saying no. These mentions now go through the
  same denial-aware matching as advertised flags; honest
  statements ("NO_COLOR disables colored output", "exit codes:
  0 ok, 2 usage error", "never prompts", "no confirmation
  needed") keep their points, and a denied mention does not
  cancel a real one elsewhere in the help. Scores for tools
  whose only mention is a denial will drop — that is the checks
  working as documented, not a rubric change.

## [0.2.13] - 2026-12-28

### Fixed

- The structured-output partial credit was a bare substring scan,
  so a CLI whose `--help` only says it does not support JSON
  (`does not support --json`, `json output is not supported`)
  earned the 6 partial points for the denial itself. Partial
  credit now requires a non-denied mention of JSON or `--output`;
  a non-denied lookalike mention (`--jsonpath` querying JSON
  documents) still earns it, and a denied mention does not cancel
  a real one elsewhere in the help. Scores for tools whose only
  JSON mention is a denial will drop by the 6 partial points —
  that is the check working as documented, not a rubric change.

## [0.2.12] - 2026-12-27

### Fixed

- The actionable-errors check searched the invalid-flag output for
  keywords including "invalid" — but the probe flag itself is
  `--pipefit-invalid-flag-xyz`, so a tool that merely echoed the
  flag back (`echoer: --pipefit-invalid-flag-xyz`) earned the full
  8/8 without explaining anything. The probe flag is now stripped
  before scanning, and keywords must be whole words ("try" no
  longer matches inside "entry"). Tools whose error only echoes
  the flag will drop from 8 to the 3 partial points for non-empty
  output — that is the check working as documented, not a rubric
  change.

## [0.2.11] - 2026-12-27

### Fixed

- The version check's semver scan returned the first three parts of
  any dotted sequence, so a `--version` printing only an IPv4
  address (`192.168.1.1`) or a four-part build stamp (`1.2.3.4`)
  scored the parseable-version points as `192.168.1` / `1.2.3`. A
  candidate now has to be a whole dotted token — not preceded by a
  digit/dot and not followed by `.` + digit. Scores for tools whose
  only dotted number is four-part will drop by the 2 semver points
  (the digit still earns its 1) — that is the check working as
  documented, not a rubric change.

## [0.2.10] - 2026-12-27

### Fixed

- The `no-ansi` scan enumerated probe streams by hand and missed
  `--version`'s stderr, so a CLI printing a colored warning next to
  its version scored a clean 8/8 ("piped output is clean plain
  text"). Every probe is now scanned on both streams, including the
  `-h`/`-V` fallbacks. Scores for tools that emit escape codes on
  `--version` stderr (or only in a fallback probe) will drop by the
  8 `no-ansi` points — that is the check working as documented, not
  a rubric change.

## [0.2.9] - 2026-12-27

### Fixed

- Advertised-flag negation was a blanket line test: any option line
  containing "does not", "unsupported" or "no longer" was treated as
  denying the flag it lists, so honest descriptions scored as if the
  flag were absent — `--quiet  does not print progress` lost the
  verbosity points and `--no-color  does not emit ANSI colors` lost
  all 3 color-control points. A denial now has to attach to the flag
  occurrence itself ("does not support --json", "no --json",
  "--yes (unsupported on this platform)", "--json is not
  available"); descriptions of what a flag suppresses count as
  advertising it, and a denial of a different flag on the same line
  no longer cancels the advertised one. Scores for tools whose help
  describes flags this way will rise — that is the check working as
  documented, not a rubric change.

## [0.2.8] - 2026-12-27

### Fixed

- Advertised-flag detection matched substrings, so lookalike flags
  earned points for capabilities the tool does not have:
  `--jsonpath` scored the full 12/12 `structured-output`,
  `--batch-size` and `--yesterday` scored the full 5/5
  `noninteractive-switch` (as `--batch`/`--yes`), and a help text
  saying "does not support --json" also counted as advertising
  it. Flags now have to appear as whole tokens on non-negated
  lines, across every advertised-surface check. `--jsonl` and
  `--ndjson` keep full structured-output credit on their own
  merit instead of by containing `--json` as a substring. Scores
  for tools whose only "structured output" was a lookalike flag
  will drop (12 -> 6 partial for mentioning JSON; the v1 score
  drops likewise) — that is the check working as documented, not
  a rubric change.

## [0.2.7] - 2026-12-27

### Fixed

- The `no-ansi` check only recognized CSI color codes (`ESC [`):
  a CLI emitting OSC 8 hyperlinks or window-title sequences
  (`ESC ] …`) into a pipe scored a clean 8/8, and the raw
  `]8;;https://…` payload leaked into report details because the
  sanitizer dropped only the ESC. All escape sequences (CSI, OSC
  and other string sequences, charset selects) are now detected
  and stripped. Scores for tools that emit OSC into pipes will
  drop by the 8 `no-ansi` points — that is the check working as
  documented, not a rubric change.

## [0.2.6] - 2026-12-27

### Fixed

- Files saved by Windows editors (UTF-8 BOM, CRLF) no longer break
  every file input: a BOM at the start of a `--file` target list
  used to become part of the first command name, a BOM baseline
  was rejected as invalid JSON, and a BOM before the `---` in
  SKILL.md made `skill validate` report missing frontmatter. The
  BOM is now stripped in all three places.
- `--file` target lists accept inline comments: `curl  # transfer
  tool` used to probe a command literally named `curl # transfer
  tool`. A `#` only starts a comment after whitespace, so paths
  like `./my#cli` stay intact.

## [0.2.5] - 2026-12-27

### Fixed

- A flag-like token is never swallowed as an option value:
  `probe ls --badge --json` used to write the badge to a file
  literally named `--json` and exit 0, so the caller believed JSON
  mode had run. It is now a usage error (exit 2) naming the
  `--flag=<value>` escape hatch for values that really start with
  `-`; a lone `-` still counts as a value (`--file -` for stdin).
- Unknown short flags are usage errors, not probe targets:
  `probe -x` used to score a nonexistent command named `-x`
  instead of naming the typo (a target starting with `-` goes
  after `--`). The short output option takes the attached form
  (`-oFILE`) like other CLIs.
- Extra arguments after `--help`/`--version` are usage errors
  instead of being silently ignored (`pipefit --version extra`
  used to exit 0).

## [0.2.4] - 2026-12-27

### Fixed

- `--json --baseline <file>` no longer corrupts stdout: the diff
  used to be appended as plain text after the JSON document, so
  the output no longer parsed. The diff is now embedded in the
  report as a `baseline` object (`score`, `delta`, `regressed`,
  `check_changes`); the human-readable report is unchanged.
- An unreadable or invalid baseline (including a score that is
  not an integer in 0-100) now fails as a usage error (exit 2)
  before any report reaches stdout, instead of after it.

## [0.2.3] - 2026-12-26

### Fixed

- No silently ignored options: each command now rejects options it
  does not implement as a usage error (exit 2) instead of exiting 0
  while doing nothing with them — e.g. `badge --fail-under`,
  `probe --out`, `skill validate --fail-under`, `mcp --bogus`.
  `--fail-on-regression` without `--baseline` is likewise an error,
  and single-target options (`--badge`/`--endpoint`/`--baseline`)
  fail before any probing or report output instead of after a
  leaderboard has printed.
- `badge --endpoint` and `--out` are independent outputs and both
  are written when both are given; `badge` honors `--ruleset` and
  `--lang`. Grade and `--baseline` diff now follow the selected
  ruleset (a v1 run compares against the baseline's `score_v1`).
- `mcp --help` prints help and exits 0 instead of starting the
  server; help usage line now reads `pipefit <command> [OPTIONS]`.

### Added

- Multi-platform prebuilt binaries on the v0.1.0 GitHub Release:
  Linux x86_64 / arm64, macOS arm64 / x86_64, and Windows x86_64
  (assets backfilled for the existing v0.1.0 tag; no code change).

## [0.2.2] - 2026-12-26

### Fixed

- Argument parsing: every value option now accepts `--flag=value`
  alongside `--flag value` (previously `--fail-under=80` was an
  "unknown flag" usage error). Empty inline values (`--lang=`) and
  values on boolean switches (`--json=true`) are usage errors with
  a pointer, never silently ignored.
- `probe`/`badge`/`skill` subcommands accept `-h`/`--help` and print
  help to stdout with exit 0 instead of erroring on their own help
  flag.
- `skill validate|pack|verify` reject extra paths instead of
  silently checking only the first; an unknown skill subcommand is
  reported as such even when no path follows it.

## [0.2.1] - 2026-12-26

### Fixed / hardened (expert cross-review)
- MCP: legacy protocol-version negotiation with counter-offer,
  modern-era `server/discover` envelope (`resultType`, `ttlMs`,
  `cacheScope`, `supportedVersions`), unsupported modern version
  returns `-32022`, unknown tool / missing argument returns
  `-32602`, tool annotations, `skill_validate` findings no longer
  marked `isError`.
- GitHub Action: `version` defaults to the action tag (binary and
  action stay in lockstep); Windows ARM64 falls back to x86_64
  with a warning.
- Shields endpoint JSON gains `cacheSeconds`; spawn failure writes
  an `isError` endpoint badge instead of leaving a stale score.
- Batch: `--file <list>` target lists (one per line, `#` comments,
  `-` for stdin), `--` separator, duplicate targets deduped.
- JSON checks gain `fix_en` alongside `fix`/`fix_zh`; `--lang zh-CN`
  accepted as alias.

## [0.2.0] - 2026-12-26

Dense upgrade release. **Scoring rubric changes: ruleset v2.**
Scores are only comparable within one ruleset — v2 scores run
roughly 5-15 points lower than v1 for mature tools because the
rubric got stricter, not because tools got worse. JSON now carries
`ruleset` and `score_v1`; `--ruleset v1` reproduces the old score
for one transition cycle (planned removal in v0.4.0). If you gate
CI on `--fail-under`, recalibrate your threshold.

### Changed (rubric v2)

- Original ten checks rebalanced 100 -> 80 points
  (help 15->12, help-quality 5->4, version 10->8,
  structured-output 15->12, exit-codes 15->12,
  actionable-errors 10->8, no-ansi 10->8, headless 10->8,
  stream-hygiene 5->4, speed 5->4).
- `version` now also rewards a parseable semver and stdout output;
  `exit-codes` now also rewards documenting exit codes in --help.
- Six new advertised-surface checks (20 points), judged from
  --help only, option signals must appear on option lines:
  `noninteractive-switch` (5), `color-control` (3),
  `verbosity-control` (3), `command-surface` (3),
  `docs-discoverability` (3), `help-economy` (3).

### Added

- Batch probing: `pipefit probe git curl ls` prints a leaderboard;
  `--json` emits `results[]` sorted by score.
- `--baseline <old.json>` diffs score and per-check changes against
  a previous report; `--fail-on-regression` gates on any drop.
- `--fix` prints copy-pasteable remediation snippets for lost
  points; every check carries `fix`, `fix_zh`, and `snippet` in JSON.
- `--lang zh` Chinese report; `--quiet` score line only;
  `--verbose`; `--no-color` accepted (output is always plain).
- `pipefit mcp`: minimal MCP server over stdio (JSON-RPC,
  `probe_cli` and `skill_validate` tools), zero dependencies.
- GitHub Action: `uses: xiaoyuzhou21/pipefit@v0.2.0` with
  `command` / `fail-under` inputs and `score` / `grade` outputs;
  downloads and SHA-256-verifies the prebuilt binary.
- Shields.io endpoint JSON: `pipefit badge <cli> --endpoint ep.json`
  for dynamic badges.
- Broken-pipe safety: piping output into `head` exits cleanly
  instead of panicking.

## [0.1.0] - 2026-12-26

First public release. Is your CLI agent-friendly? Find out in 10 seconds.

### Added

- `pipefit probe <cli>`: scores a CLI's agent/automation-friendliness
  (0–100, grades A–F) against the published 10-check rubric (see README), with
  per-rule evidence and fix hints.
  - Safe probes only: `--help` (fallback `-h`), `--version` (fallback
    `-V`), and one deliberately invalid flag. No real subcommands, no
    TTY, stdin closed, 3-second per-probe timeout, 256 KiB output cap
    per stream, pager-neutral environment (`PAGER=cat` et al.).
  - `--json` for machine-readable results (score, grade, per-rule
    `id` / `name` / `score` / `max` / `status` / `detail` / `fix`,
    plus the raw probe runs).
  - `--fail-under <n>` CI gate: exits 1 below the threshold, 0 at or
    above it, 2 on usage errors or when the target cannot be run.
- `pipefit badge <cli> --out badge.svg`: generates a self-contained SVG
  score badge for READMEs; no third-party service involved.
- `pipefit skill validate <dir>`: lints an agent skill folder
  (`SKILL.md` frontmatter, referenced files, no absolute paths or
  obvious secrets in shipped files). Read-only.
- `pipefit skill pack <dir> --out <file>`: packs a skill folder into a
  deterministic ZIP with an embedded `MANIFEST.sha256` — same input folder,
  byte-identical output.
- `pipefit skill verify <file>`: verifies a packed skill (CRCs,
  manifest hashes, path-traversal entries); fails on hash mismatch,
  missing files, or unlisted extras.
- Documentation: English README, Simplified Chinese README
  (`README.zh-CN.md`), contributing guide with a good-first-issue list
  mapped one-to-one to the ten rubric checks.

### Notes

- The v0.1.0 GitHub Release ships prebuilt binaries for Linux
  x86_64 / arm64, macOS arm64 / x86_64, and Windows x86_64 (the Linux
  x86_64 build is about 472 KiB, stripped, measured locally); building
  from source with Cargo also works. pipefit is not on crates.io yet.
- Known limitation: a probed tool's grandchild process that calls
  `setsid` escapes pipefit's process-group cleanup on timeout.
  pipefit still returns within its bounded timeout, but the detached
  process may keep running. See the Safety section of the README.

[Unreleased]: https://github.com/xiaoyuzhou21/pipefit/compare/v0.2.5...HEAD
[0.2.5]: https://github.com/xiaoyuzhou21/pipefit/releases/tag/v0.2.5
[0.2.4]: https://github.com/xiaoyuzhou21/pipefit/releases/tag/v0.2.4
[0.2.3]: https://github.com/xiaoyuzhou21/pipefit/releases/tag/v0.2.3
[0.2.2]: https://github.com/xiaoyuzhou21/pipefit/releases/tag/v0.2.2
[0.2.1]: https://github.com/xiaoyuzhou21/pipefit/releases/tag/v0.2.1
[0.2.0]: https://github.com/xiaoyuzhou21/pipefit/releases/tag/v0.2.0
[0.1.0]: https://github.com/xiaoyuzhou21/pipefit/releases/tag/v0.1.0
