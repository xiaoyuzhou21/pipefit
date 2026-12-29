# 团队配置 pipefit.toml：规则抑制与严重度 / Team config: rule suppression & severity

中文在前，English below.

## 中文

团队审过一条诊断、决定接受它，就把决定写进仓库根目录的
`pipefit.toml`，而不是每次评审都重吵一遍。`skill validate` 与
`skill pack` 会从技能文件夹向上找最近的 `pipefit.toml` 并自动
应用；`--config <文件>` 指定另一份，`--no-config` 完全忽略。

```toml
[skill]
# 团队门禁：警告也算失败（等同 --strict；两者任一开启即生效）
strict = true

[[skill.rules]]
code = "PF-SKILL-W028"     # 规则编号，见 docs/skill-lint-rules.md
action = "off"             # off 抑制 / error / warning / info 改严重度
reason = "老技能正文超长，拆分排在下季度"   # 必填，写给后来的人看
expires = "2027-09-30"     # 可选：过期后条目失效，诊断重新出现
paths = ["skills/legacy"]  # 可选：只对这些技能目录生效
files = ["references/"]    # 可选：只对这些文件前缀的诊断生效
```

### 语义

- **抑制不隐藏**：被抑制的诊断在人类、JSON、SARIF、GitHub
  注释四种输出里都还在，标明抑制与理由，只是不再计入门禁
  （退出码与 `errors`/`warnings` 计数）。SARIF 里是标准的
  `suppressions` 条目（`kind: "external"`，`justification` 为
  理由），Code Scanning 会把它显示为已抑制而不是消失。
- **改严重度双向都行**：把警告升成错误做团队红线，或把错误
  降成警告给迁移期留缓冲。报告同时给出原严重度
  （JSON `original_severity`）。
- **过期提醒**：`expires` 当天仍生效，次日起条目失效、诊断按
  原严重度重现，并附一条配置提醒；距过期 30 天内也会提前
  提醒。提醒在四种输出里一致出现（JSON `config.notices`、
  SARIF `toolExecutionNotifications`、GitHub `::warning`、
  人类 `[配置提醒]` 行）。过期按 UTC 日期判定；
  `PIPEFIT_TODAY=YYYY-MM-DD` 可固定「今天」（CI 复现/测试用）。
- **失效条目提醒**：本次运行范围内一条诊断都没匹配到的条目
  会被提醒——问题修好了就删掉它，别让配置烂在仓库里。
- **范围**：`paths` 按技能目录前缀匹配（相对配置所在目录、
  按原样拼写、绝对路径三种写法都认）；`files` 按诊断文件
  前缀匹配。同一诊断多条命中时，第一条决定。
- **门禁**：`strict = true` 与 `--strict` 任一开启，警告即
  失败；JSON 的 `strict` 字段报告的是实际生效的门禁。
- **UTF-8 BOM 可接受**：Windows 记事本/PowerShell 存出的带 BOM
  文件照常解析，BOM 不算内容。

### 护栏（配置错误，退出码 2，绝不静默降级）

- 每条必须有非空 `reason`；`code` 必须是注册表里的真实编号，
  打错字直接报错，不会变成一条永远不生效的死抑制。
- 关乎加载与安全的编号不能抑制或降级：`PF-SKILL-E001` /
  `E002`（无从加载）、`E011` / `E043`（秘密与版本控制/构建
  产物绝不能随包分发）、`E013`（符号链接可逃逸文件夹）、
  `E070`（跨平台非法文件名）。想让它们更响可以（升严重度），
  想让它们闭嘴不行——请直接修掉诊断。
- 未知表/键、重复键、同范围重复条目、非法日期、配置文件
  读不到——全部报错退出 2，不会退化成「当作没配置」。
- 只支持 TOML 子集：表、数组表、字符串、布尔、字符串数组、
  注释。子集之外的写法会指行报错，不猜。

### 在各处使用

- CI（GitHub Action）：默认自动发现；也可用 `config` /
  `no-config` 输入指定。见 `examples/skill-ci.yml`。
- pre-commit：钩子透传参数，配置自动发现，见
  [docs/pre-commit.md](pre-commit.md) 与
  `examples/pre-commit-config.yaml`。
- 编辑器：见 `examples/editor/`。
- 示例配置：`examples/team-config/pipefit.toml`。

注意：MCP 的 `skill_validate` 工具不读团队配置（它按单个
目录无状态体检）；需要门禁语义时用 CLI。

## English

When a team has reviewed a finding and decided to accept it,
record the decision in a `pipefit.toml` at the repo root
instead of re-arguing it in every review. `skill validate` and
`skill pack` discover the nearest `pipefit.toml` upward from
the skill folder and apply it automatically; `--config <file>`
points at another file, `--no-config` ignores all of them.

```toml
[skill]
# Team gate: warnings fail too (same as --strict; either one on)
strict = true

[[skill.rules]]
code = "PF-SKILL-W028"     # rule code, see docs/skill-lint-rules.md
action = "off"             # off suppresses; error/warning/info re-levels
reason = "Legacy skill, split scheduled next quarter"  # required
expires = "2027-09-30"     # optional; after this date it lapses
paths = ["skills/legacy"]  # optional skill-dir scope
files = ["references/"]    # optional finding-file scope
```

### Semantics

- **Suppression is not hiding**: a suppressed finding stays in
  all four reports (human, JSON, SARIF, GitHub annotations),
  marked with the reason; it only stops counting toward the
  gate (exit code and `errors`/`warnings`). In SARIF it is a
  standard `suppressions` entry (`kind: "external"`,
  `justification` = the reason), so Code Scanning shows it as
  suppressed rather than gone.
- **Severity moves both ways**: promote a warning to an error
  as a team red line, or demote an error to a warning during a
  migration. Reports keep the original level
  (`original_severity` in JSON).
- **Expiry reminders**: an entry still applies on its
  `expires` date; the next day it lapses, the finding
  resurfaces at its original severity, and a config notice is
  emitted. Entries expiring within 30 days earn a heads-up.
  Notices are consistent across formats (JSON
  `config.notices`, SARIF `toolExecutionNotifications`,
  GitHub `::warning`, human `[CONFIG]` lines). Expiry is judged
  by UTC date; `PIPEFIT_TODAY=YYYY-MM-DD` pins "today" for
  reproducible CI runs and tests.
- **Stale-entry reminders**: an in-scope entry that matched no
  finding in the run is reported — if the issue is fixed,
  delete the entry instead of letting config rot.
- **Scope**: `paths` matches skill-dir prefixes (relative to
  the config folder, as spelled on the command line, or
  absolute); `files` matches finding-file prefixes. When
  several entries match one finding, the first decides.
- **UTF-8 BOM is fine**: a BOM saved by Windows Notepad /
  PowerShell is stripped before parsing; it is not content.
- **Gate**: `strict = true` or `--strict` (either) makes
  warnings fail; the JSON `strict` field reports the effective
  gate.

### Guardrails (config errors, exit 2, never silent)

- Every entry needs a non-empty `reason`; `code` must be a
  real registry code — a typo errors out instead of becoming a
  dead suppression that never fires.
- Loading/safety-critical codes cannot be suppressed or
  downgraded: `PF-SKILL-E001`/`E002` (nothing to load),
  `E011`/`E043` (secrets and VCS/build entries must never
  ship), `E013` (symlinks can escape the folder), `E070`
  (cross-platform-illegal filenames). Making them louder is
  fine; silencing them is not — fix the finding.
- Unknown tables/keys, duplicate keys, duplicate entries with
  the same scope, impossible dates, unreadable config files:
  all exit 2. A broken config never degrades into "no config".
- A deliberate TOML subset only: tables, array-of-tables,
  strings, booleans, string arrays, comments. Anything outside
  it is an error naming the line, never a guess.

### Using it everywhere

- CI (GitHub Action): discovery is automatic; `config` /
  `no-config` inputs override. See `examples/skill-ci.yml`.
- pre-commit: the hook forwards args and discovery just works;
  see [docs/pre-commit.md](pre-commit.md) and
  `examples/pre-commit-config.yaml`.
- Editors: see `examples/editor/`.
- Sample config: `examples/team-config/pipefit.toml`.

Note: the MCP `skill_validate` tool does not read team config
(it lints one folder statelessly); use the CLI for gate
semantics.
