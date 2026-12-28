# MCP 与 describe / MCP & describe

> 次要入口：主业是 Skill CI 检查，见 [README](../README.md)。
> Secondary surface; the main job is skill CI linting.

## MCP server

`pipefit mcp` serves the probe and skill validator as MCP tools over
stdio (JSON-RPC, zero dependencies), so an agent can check a CLI
before deciding how to drive it:

```json
{"mcpServers": {"pipefit": {"command": "pipefit", "args": ["mcp"]}}}
```

Tools: `probe_cli` (`{command}` → score report),
`skill_validate` (`{dir}` → validation summary), and
`describe_check` / `describe_simulate` / `describe_scan`
(skill/MCP listing visibility, read-only, secrets redacted). Probing still
executes the target with safe probes only — only ask about tools
you trust.

## describe: skill/MCP listing visibility bill (descfit merged in)

Skill triggering runs on the listing an agent builds from every installed skill's name+description, and that listing has a hard budget (Claude Code ~1% of context, 1536-char per-skill cap; Codex ~2%, 1024-char cap; public docs as of 2026-12). `describe` does set-level simulation + lost trigger words + the MCP token bill:

```sh
pipefit describe check                 # one-screen bill (both agents)
pipefit describe check --path examples/describe-demo
pipefit describe scan                  # discovered skills + MCP servers
pipefit describe simulate --agent codex --context 200k
pipefit describe mcp                   # MCP bill (estimate; --probe measures tools/list)
pipefit describe stress ./my-skill --installed 15,30,60
```

Options: `--path/--mcp-config/--include-defaults/--agent/--context/--lang/--json/--no-fail`. Exit 0 clean/degraded-only, 1 findings, 2 usage error — CI-ready. Read-only and offline by default; configured MCP commands are never executed unless you pass `--probe`; **secrets are always redacted** (URL/command/args/env/header values never printed, only presence and counts). This simulates visibility; it does not guarantee triggering. MCP tools `describe_check/describe_simulate/describe_scan` ship with `pipefit mcp` (legacy `descfit_*` names still accepted).


---

## MCP server

`pipefit mcp` 通过 stdio（JSON-RPC，零依赖）把体检和 skill 校验
作为 MCP 工具提供，agent 可以先查一个 CLI 再决定怎么驱动它：

```json
{"mcpServers": {"pipefit": {"command": "pipefit", "args": ["mcp"]}}}
```

工具：`probe_cli`（`{command}` → 分数报告）、`skill_validate`
（`{dir}` → 校验摘要）、`describe_check`/`describe_simulate`/`describe_scan`
（技能/MCP 清单可见性，只读、密钥脱敏）。探测依然只跑安全探针——只查你信任的工具。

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

