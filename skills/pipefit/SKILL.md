---
name: pipefit
description: Lint Claude Code / Codex skill folders, audit why installed skills/MCP never trigger (listing visibility), and check whether a CLI is agent-friendly. Use when the user asks to validate, pack, or verify a skill folder, diagnose a skill that does not trigger or MCP token cost, audit a CLI for agent or CI use, or generate a score badge.
---

# pipefit

`pipefit` probes a CLI the way an agent experiences it (no TTY, stdin
closed, piped output) and scores it 0-100 with concrete fixes. It also
validates and deterministically packs agent skill folders.

## Probe a CLI

```sh
pipefit probe <command>            # human-readable report (ruleset v2)
pipefit probe <command> --json     # machine-readable; parse .score / .checks[]
pipefit probe git curl ls          # leaderboard for several CLIs
pipefit probe <command> --fail-under 80   # CI gate: exit 1 below threshold
pipefit probe <command> --baseline last.json --fail-on-regression
pipefit probe <command> --fix --lang zh   # copy-pasteable fixes, Chinese
pipefit badge <command> --out badge.svg
pipefit badge <command> --endpoint ep.json  # shields.io endpoint JSON
pipefit mcp                        # MCP server over stdio (probe_cli tool)
```

- Only safe probes run: `--help`/`-h`, `--version`/`-V`, one invalid flag.
  Each has a 3s timeout and capped output. Probing still executes the
  target binary — only probe tools the user trusts.
- Exit codes: 0 ok/gate passed, 1 check or gate failed, 2 usage error.
- A low score means "designed for humans first", not "bad tool". Report
  the per-check `fix` fields; do not disparage the tool or its author.
- Scores are only comparable within one ruleset: v2 (0.2.0+) runs
  5-15 points lower than v1 for mature tools. JSON carries `ruleset`
  and `score_v1`; `--ruleset v1` reproduces the old score.
- Do not publish scores for tools whose maintainers did not opt in.

## Validate / pack / verify a skill folder

```sh
pipefit skill validate <dir>... [--json] [--strict]   # many dirs OK; --strict: warnings also fail
pipefit skill fix <dir> [--json] [--apply]   # dry-run diff preview; --apply writes frontmatter only
pipefit skill pack <dir> --out <name>.zip   # deterministic, embedded SHA-256 manifest
pipefit skill verify <name>.zip
```

- `validate` checks SKILL.md frontmatter (`name`, `description`),
  referenced files exist, and scans for dangerous instructions
  (e.g. pipe-to-shell, recursive delete). Findings are a lint, not a
  safety proof: "no findings" means no known patterns matched.
- `pack` refuses folders with validation errors. Same input produces a
  byte-identical ZIP; it prints the archive SHA-256.
- `verify` re-checks CRCs and manifest hashes and rejects
  path-traversal entries. Hash match proves integrity, not trust.

## Describe: installed but never triggers?

```sh
pipefit describe check [--path <dir>] [--json]   # one-screen listing bill
pipefit describe simulate --agent codex --context 200k
pipefit describe mcp [--probe]                   # MCP token bill
pipefit describe stress <skill> --installed 15,30,60
```

- Simulates the skill listing Claude Code / Codex actually see
  (truncated / name-only / omitted, lost trigger words) plus the
  estimated per-turn MCP tool-definition bill. Read-only, offline;
  configured MCP commands run only behind explicit `--probe`.
- Config secrets are always redacted (presence/counts only).
- Visibility simulation under documented rules — not a trigger
  guarantee. Exit 0 clean/degraded, 1 findings, 2 usage error.
