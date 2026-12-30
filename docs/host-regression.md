# 真实宿主回归 / Real host regression

品牌一句话：在 Agent 使用技能包之前，先验证它能否被正确发现、正确触发、正确回归。
Before an agent uses a skill pack, verify it can be discovered, triggered, and regression-tested correctly.

## 四种模式 / Four modes

| 模式 Mode | 命令 Command | 证明什么 / What it proves |
|---|---|---|
| 静态验证 Static | `pipefit skill validate ./my-skill` | 结构、引用、危险指令、预算是否规范 |
| 离线模拟 Offline sim | `pipefit skill test ./my-skill --cases skill-tests.yaml` | 词法模拟预测（不是实测触发率） |
| 本机 Claude Code 回归 | `pipefit skill test ./my-skill --cases skill-tests.yaml --host-exec claude-code --host-out host-run.yaml` | 真实宿主会话里实际触发了什么 |
| 本机 Codex 回归 | `pipefit skill test ./my-skill --cases skill-tests.yaml --host-exec codex --host-out host-run.yaml` | 同上（Codex） |

导入已有实测记录：`--host-run host-run.yaml`（与模拟做偏差对比）。
Import recorded runs with `--host-run` for sim-vs-real deviation.

## 重复运行与通过率门禁 / Repeat runs and pass-rate gate

Agent 结果有随机性，单次通过不代表稳定：

```bash
pipefit skill test ./my-skill --cases skill-tests.yaml \
  --host-exec codex --host-repeat 10 --host-min-pass-rate 0.8 \
  --host-out host-run.yaml
```

- 每条用例重复运行，统计正确 / 未触发（never_triggered）/ 误触发其他 skill（wrong_skill）。
- 分类：`never`（0 次正确）/ `sometimes`（偶尔）/ `always`（每次）。
- 低于 `--host-min-pass-rate` 直接 exit 1 阻断；设了门禁却零条对比记录也失败，不假通过。
- 不设最低通过率时，任一次实际与期望不符即 exit 1。
- 看 rate 必须连同 runs 数一起看（n=1 的 always 与单次无异）。

## 每条记录的审计字段 / Audit fields per record

`pipefit-host-run/1` 记录可被他人重新读取审计。`--host-exec` 自动填写：
宿主与版本、模型、OS、pipefit 版本、期望 skill 的声明版本与所在 git commit
（只读解析 `.git`，不执行 git；未提交改动不反映在 commit 里）、
提示词 SHA-256、实际触发 skill、工具调用、权限模式、网络模式、
退出原因、结果（宿主 stdout）SHA-256、重复序号 attempt、日期。
旧记录缺少这些可选字段仍可导入；新记录被旧版 pipefit 严格解析会因未知键被拒，
请用同版或更新版读取。证据口径：同一调用被宿主重复报告（Codex
`item.started`/`item.completed` 同 id、Claude 重复 `tool_use` 同 id）
只记一次；被宿主拒绝的调用（`permission_denials`）不算触发、不计工具调用。
用例 `expect_skill` 不在被测集合内时，跑宿主前即退出 2，不消耗额度。
Evidence rules: repeated reports of one call (same item/tool id)
count once; denied calls never claim a trigger; an `expect_skill`
outside the set under test fails with exit 2 before any host runs.

## 安全默认值 / Safety defaults

`--host-exec` 是显式 opt-in，运行前打印警告：**可能消耗模型额度、可能访问网络、
可能调用本机工具、不是安全沙箱。** 默认每条用例/每次重复全新隔离临时工作区
（隔离 HOME 同样每条全新，上一条的写入不污染下一条）、skill 项目本地安装、
stdin 关闭、超时杀进程树（Unix 进程组 / Windows `taskkill /T`）、输出上限；Codex 只读 sandbox + ephemeral +
ignore-user-config；Claude Code 默认权限（永不 bypass）。

企业模式 `--host-enterprise`：临时工作区 + 临时 HOME + 环境清洗
（只放行 PATH/locale 与宿主鉴权 key，且拒绝 `--host-cmd`/`--host-bin`，
key 只传内置宿主命令）+ Claude 只读 plan 权限模式。
网络仍由宿主决定、pipefit 不禁用；无持久化密钥与专用 CI runner 需你在
runner 侧配置。真实宿主回归不要默认放进普通公共 CI（登录状态、额度、权限），
应放在自托管 runner。

---

English summary: four modes (static / offline sim / local Claude Code /
local Codex); `--host-repeat N --host-min-pass-rate R` gates on measured
trigger rate with never/sometimes/always classification; every generated
record carries host/model/OS/pipefit/skill versions, skill git commit,
prompt and result SHA-256, tool calls, permission/network modes, exit
reason and attempt number for re-audit. Each case/attempt runs in a
fresh isolated workspace (and fresh isolated HOME when requested).
`--host-exec` is opt-in, may spend
quota, may access the network, may call local tools, and is not a sandbox;
`--host-enterprise` adds isolated HOME, scrubbed environment and read-only
permission mode, and refuses custom host commands.

证据：`--evidence-out artifacts/pipefit-evidence.json` 写 pipefit-evidence/1（技能确定性指纹、prompt 只存 SHA-256、payload_sha256 可复核）；`--repeat 1-100` 为 `--host-repeat` 别名。Evidence is a record of what ran, not a safety certification.
