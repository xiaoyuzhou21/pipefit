# Agent-first common standard (portfolio-wide)

pipefit is one of a small portfolio of AI-era tools. Every tool in the
series follows the same standard, so agents (and humans) can learn one
and predict the rest:

1. **Agent-first interface**
   - CLI with `--help`/`--version` exiting 0, usage errors exiting 2,
     check/gate failures exiting 1, internal/IO failures exiting 3.
   - `--json` machine-readable output on stdout; diagnostics on stderr;
     no ANSI codes when piped; never prompt when stdin is not a TTY.
   - A shipped `SKILL.md` (see `skills/pipefit/`) so agents can discover
     and drive the tool correctly. MCP server where it genuinely fits —
     pipefit ships one since v0.2.0 (`pipefit mcp`, stdio JSON-RPC).
2. **Tiny, measured** — single binary, zero external dependencies,
   release size measured and stated honestly (pipefit v0.2.0: about
   567 KiB stripped Linux x86_64 release asset, 580,960 bytes, measured 2026-12-26).
   No "Rust so it's fast/small" claims without numbers.
3. **One command to start** — one downloaded binary where a release
   provides one (pipefit: Linux/macOS/Windows, x86_64 + arm64), otherwise a Cargo
   source build; first useful result in seconds. Never document an
   install channel that does not exist yet (pipefit is not on
   crates.io as of v0.2.0).
4. **MIT license**, welcome forks, no noncommercial restrictions.
5. **Sibling cross-links** — README carries a "More from this series"
   section with real links to published siblings
   ([unpackvet](https://github.com/xiaoyuzhou21/unpackvet)); unpublished
   siblings are listed as "coming soon" without a link (Enclofit).
6. **One release checklist** — a shared release checklist is the
   gate: name clearance, license holder, version/tag consistency,
   CHANGELOG, self-check score, badge, checksums, smoke test, rollback.

## Dogfooding the portfolio

pipefit's rubric is deliberately generic: it must be able to probe its
own sibling tools (and itself — currently 100/100) with no special
casing, no allowlist, and no self-exemption. Under ruleset v2 the
siblings measured 77-83/100 locally (2026-12-26) — the gap to the
90-point bar is real work for their update cadence (documented
--yes/--quiet/--verbose switches, exit-code docs), not a waiver.
Any rule a sibling legitimately fails is a rubric discussion.
