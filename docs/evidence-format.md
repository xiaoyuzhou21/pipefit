# Evidence envelopes / 证据包

`pipefit-host-run/1` is the small, editable interchange format for one real
host observation. `pipefit-evidence/1` is the CI artifact for a complete
`skill test` run: it binds the skill tree, case prompts, simulation result
and observed host runs by SHA-256, so a reviewer can prove what ran without
the artifact copying prompt text or host output content.

`pipefit-host-run/1` 是单次真实宿主观测的小型可编辑交换格式；
`pipefit-evidence/1` 是完整 `skill test` 运行的 CI 证据包：用 SHA-256
绑定技能树、用例 prompt、模拟结果与宿主实测，证明跑了什么，
但不复制 prompt 原文或宿主输出内容。

```text
pipefit skill test ./my-skill \
  --cases skill-tests.yaml \
  --host-exec codex \
  --repeat 3 \
  --host-out artifacts/host-run.yaml \
  --evidence-out artifacts/pipefit-evidence.json
```

## What is bound / 绑定内容

- Each skill: deterministic tree fingerprint (`tree_sha256`, same value as
  `fingerprint_sha256`; symlinks hashed by target, never followed),
  `skill_md_sha256`, file/byte counts.
- Each case: `prompt_sha256` only (never prompt text), expected/predicted
  skill, score, pass, listing status.
- Each host run: host/version/model/date, prompt hash, expected/actual,
  tool call names, attempt, exit reason, result hash, deviation class,
  and `event_log` — stdout/stderr SHA-256, byte counts and truncation
  flags. Stream content is never stored.
- Unmatched imported records are kept and labelled `unmatched`, never
  silently dropped. `host_summary` counts compared/passed/failed/unmatched.
- `mode`: `simulated` (prediction only), `replay` (imported `--host-run`
  records), or `host` (live `--host-exec` observation this run).
- `policy`: prompt/event streams are `sha256-only`, network is
  `host-controlled`, telemetry is `false`. Host execution is a measuring
  operation, not a sandbox.
- `payload_sha256` covers the payload object; any later edit breaks it.

- 每个技能：确定性树指纹（`tree_sha256`，与 `fingerprint_sha256` 同值；
  符号链接按目标哈希、不跟随）、`skill_md_sha256`、文件/字节数。
- 每个用例：只有 `prompt_sha256`（永不存原文）、期望/预测技能、分数、
  通过与否、列表可见状态。
- 每次宿主运行：宿主/版本/模型/日期、prompt 哈希、期望/实际、工具名、
  attempt、退出原因、结果哈希、偏差类别，以及 `event_log`——
  stdout/stderr 的 SHA-256、字节数、截断标记。流内容永不落盘。
- 未匹配的导入记录保留并标注 `unmatched`，不静默丢弃；
  `host_summary` 统计 compared/passed/failed/unmatched。
- `mode`：`simulated` 只是预测，`replay` 是导入记录，`host` 是本次
  `--host-exec` 真实观测。
- `policy`：prompt 与事件流只存哈希，网络由宿主控制，无遥测。
  宿主执行是测量，不是沙箱。
- `payload_sha256` 覆盖 payload，事后改动即失效。

The artifact is local: pipefit never uploads it. A CI system may attach it
to a build under its own retention/access policy. Evidence records what
ran; it is not a safety certification.

证据包只在本地，pipefit 不上传。CI 可按自己的保留/访问策略挂到构建上。
证据记录跑了什么，不是安全认证。

See `examples/evidence-workflow.yml` for a CI contract: offline evidence on
every PR, real host regression only on manual dispatch in a trusted runner.
