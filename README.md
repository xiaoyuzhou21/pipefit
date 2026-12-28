🌐 **语言 / Language: [简体中文](README.zh-CN.md) | English**

# pipefit

**Lint your Claude Code / Codex skills before they silently fail to trigger.**

pipefit is a SKILL.md validator and skill lint tool for Claude Code skills and Codex skills (Agent Skills): frontmatter, trigger description, referenced files, dangerous instructions, and context budget — plus deterministic pack/verify. It also scores how agent-friendly any CLI is.

[![CI](https://img.shields.io/github/actions/workflow/status/xiaoyuzhou21/pipefit/ci.yml?branch=main&label=CI)](https://github.com/xiaoyuzhou21/pipefit/actions)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Release](https://img.shields.io/github/v/release/xiaoyuzhou21/pipefit)](https://github.com/xiaoyuzhou21/pipefit/releases)
[![pipefit score](https://img.shields.io/badge/pipefit-self--checked-brightgreen.svg)](#badge)
[![GitHub Marketplace](https://img.shields.io/badge/GitHub%20Marketplace-pipefit-blue?logo=github)](https://github.com/marketplace/actions/pipefit-is-your-cli-agent-friendly)
[![xiaoyuzhou21/pipefit MCP server](https://glama.ai/mcp/servers/xiaoyuzhou21/pipefit/badges/score.svg)](https://glama.ai/mcp/servers/xiaoyuzhou21/pipefit)
[![Indexed on TensorBlock MCP Index](https://mcp-index.tensorblock.co/v1/servers/github-xiaoyuzhou21-pipefit-59014cfd/badge.svg)](https://www.tensorblock.co/mcp/servers/github-xiaoyuzhou21-pipefit-59014cfd)

**16 checks · 100 points · ~634 KiB · zero dependencies.** Install: grab a [release binary](https://github.com/xiaoyuzhou21/pipefit/releases) (Linux/macOS/Windows), or `git clone https://github.com/xiaoyuzhou21/pipefit && cd pipefit && cargo install --path .`

A skill that never triggers is worse than no skill: bad frontmatter, a
description with no trigger phrasing, a referenced file that does not exist,
or a SKILL.md so long it eats the context budget — hosts fail silently.
`pipefit skill validate ./my-skill` lints a Claude Code / Codex skill folder
against the Agent Skills spec with stable diagnostic codes (`PF-SKILL-*`),
then `pack`/`verify` share it deterministically by hash. Run it in CI with
the GitHub Action (`skill-dir` input) on every skill change.

Installed a skill/MCP that never triggers? `pipefit describe check` simulates the listing Claude Code / Codex actually see — truncated, name-only and omitted descriptions, lost trigger words, and the per-turn MCP token bill (descfit, merged into pipefit).

Second capability: `pipefit <command>` scores how agent-friendly any CLI is
(16 checks, 100 points) with safe probes and exact fixes.

pipefit is a single binary with zero external dependencies — about
634 KiB for the stripped Linux x86_64 binary (local release
build, 649,024 bytes, measured 2026-12-28; builds vary by toolchain).

A low score is not a verdict on a tool's quality. It means "designed for
humans first" — which is a fine thing to be. pipefit just makes the
automation-facing surface visible, measurable, and easy to improve.

## Desktop app (no command line, direct install)

Drag a CLI executable into the window (or type a command name like `git`) for a 0-100 agent-friendliness score with per-check fixes. Drop a skill folder to validate its SKILL.md package.

**[⬇️ Download the desktop app (v0.2.32, same page as the CLI)](https://github.com/xiaoyuzhou21/pipefit/releases/tag/v0.2.32)**: macOS `.dmg` / Windows `setup.exe` / Linux `.deb` (plus a portable AppImage) — double-click to install, no tar.gz unpacking. Unsigned build (no certificate bought): macOS right-click → Open on first launch; Windows SmartScreen → More info → Run anyway. Intel Mac not covered yet. See [app/README.md](app/README.md) (Chinese).

## Install (one line / let your AI do it / manual)

macOS / Linux, one line (detects OS/arch, verifies SHA256, installs to `~/.local/bin`, no sudo):

```sh
curl -fsSL https://raw.githubusercontent.com/xiaoyuzhou21/pipefit/main/install.sh | sh
```

Windows PowerShell:

```powershell
irm https://raw.githubusercontent.com/xiaoyuzhou21/pipefit/main/install.ps1 | iex
```

> Wary of `curl | sh`? Fair. The script is short — read [install.sh](install.sh) first, or grab the package for your OS from [Releases](https://github.com/xiaoyuzhou21/pipefit/releases) and check it against `SHA256SUMS.txt`. Verify with `pipefit --version`.

**Let your AI install it** — paste this one sentence to your AI agent:

> Please install pipefit for me: download the build for my OS from the latest Release at https://github.com/xiaoyuzhou21/pipefit, verify its SHA256, put it on my PATH, run `pipefit --version` to verify, then tell me how to use it (in one line: lint a Claude Code / Codex skill: `pipefit skill validate ./my-skill`).

With a Rust toolchain, install from [crates.io](https://crates.io/crates/pipefit): `cargo install pipefit`

## Quick start

Download the prebuilt binary for your platform from the
[v0.2.32 release](https://github.com/xiaoyuzhou21/pipefit/releases/tag/v0.2.32),
verify it against the release's `SHA256SUMS.txt`
(`sha256sum -c SHA256SUMS.txt`, or `shasum -a 256 -c SHA256SUMS.txt` on
macOS), unpack it, and put `pipefit` (`pipefit.exe` on Windows) on your
`PATH`:

| Platform | Asset |
|---|---|
| Linux x86_64 | `pipefit-v0.2.32-x86_64-unknown-linux-gnu.tar.gz` |
| Linux arm64 | `pipefit-v0.2.32-aarch64-unknown-linux-gnu.tar.gz` |
| macOS Apple Silicon (arm64) | `pipefit-v0.2.32-aarch64-apple-darwin.tar.gz` |
| macOS Intel (x86_64) | `pipefit-v0.2.32-x86_64-apple-darwin.tar.gz` |
| Windows x86_64 | `pipefit-v0.2.32-x86_64-pc-windows-msvc.zip` |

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
Every rule is checked from safe probes only (see [Safety & trust](#safety--trust));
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

Or use the GitHub Action ([on the GitHub Marketplace](https://github.com/marketplace/actions/pipefit-is-your-cli-agent-friendly)) — it downloads and SHA-256-verifies the
prebuilt binary, probes, writes a job summary, and gates:

```yaml
# .github/workflows/ci.yml
- uses: xiaoyuzhou21/pipefit@v0.2.32
  with:
    command: ./target/release/my-tool
    fail-under: "80"
    badge-path: badge.svg   # optional
```

Outputs: `score`, `grade`, `json-path`.

Local pre-commit hook for skill packs: [docs/pre-commit.md](docs/pre-commit.md). GitHub Actions / GitLab CI templates for the whole vet family: [vetkit CI template pack](https://github.com/xiaoyuzhou21/vetkit/tree/main/examples/ci). `command` may list several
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
![agent-friendly](https://img.shields.io/endpoint?url=https://example.com/pipefit-endpoint.json)
```

Badge spec (fields, color bands, honest-use notes) and a real
self-probe example: [docs/skill-lint-rules.md](docs/skill-lint-rules.md)
· [examples/badge/](examples/badge/). A badge is a snapshot from
generation time, not live proof — gate in CI with `--fail-under`
and link both.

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

## Skill folders: validate, fix, pack, verify

Agent skills are usually a folder with a `SKILL.md` (YAML frontmatter:
`name`, `description`) plus scripts and references. pipefit checks that
structure, packs it deterministically, and verifies the result:

```sh
# Lint a skill folder: frontmatter present and well-formed, referenced
# files exist, no absolute paths or obvious secrets in shipped files.
pipefit skill validate ./my-skill
pipefit skill validate ./my-skill --strict   # CI gate: warnings also fail
pipefit skill validate skills/*              # lint a whole skills repo at once

# Preview mechanical frontmatter repairs as a diff (dry-run: writes
# nothing, exit 1 while repairs are pending). --apply writes.
pipefit skill fix ./my-skill
pipefit skill fix ./my-skill --apply

# Pack into a deterministic ZIP with an embedded MANIFEST.sha256
# (same input folder → byte-identical archive).
pipefit skill pack ./my-skill --out my-skill.zip

# Verify an archive against its manifest before installing or sharing.
pipefit skill verify ./my-skill.zip
```

The lint rules are a public, versioned registry —
**skill-lint/1** with stable `PF-SKILL-*` codes (never reused or
redefined): [docs/skill-lint-rules.md](docs/skill-lint-rules.md).
`validate` is read-only and safe to run in CI on every skill change.
Diagnostics come in three severities — `error`, `warning`, `info`
(placeholder hints such as TODO left in the body; info never
fails) — and every diagnostic carries a fix suggestion plus a
docs link to its rule (`fix`/`fix_zh`/`docs` in JSON, printed
under each finding in human output; probe checks carry the same
fields). Warnings pass by default; `--strict` makes them fail
too (exit 1, JSON `ok:false` with `"strict":true`), and
`pack --strict` refuses to pack a skill that still has warnings.
File names with control characters, Windows-illegal characters
(`<>"|?*`) or Windows reserved device names (`CON`, `NUL.txt`,
`COM1`–`COM9`, the superscript forms `COM¹`–`COM³` / `LPT¹`–`LPT³`,
`CONIN$`, `CONOUT$`, …) are errors (`PF-SKILL-E070`) at validate,
pack and verify alike — a newline in a name would corrupt the
line-based manifest, and Windows-illegal or reserved names cannot
be extracted there.
`skill fix` repairs only SKILL.md frontmatter and never touches the
body (byte-for-byte preserved): an over-long `description` is
shortened at sentence boundaries keeping the trigger sentence (no
invented text), a missing trigger phrase is completed from the
skill's own name for you to reword, frontmatter is reordered to the
canonical field order, duplicate keys are dropped and `name` is
aligned with the folder. It always previews a diff first (secrets
redacted) and writes only with explicit `--apply`; `--json` emits
the same plan machine-readably. What it cannot fix without
inventing content (e.g. a missing description) is reported as a
note, not fabricated. A symlinked `SKILL.md` is refused outright
(`PF-SKILL-E013`) rather than followed or replaced.

How do the rules behave on real skills? A 2026-12-28 benchmark ran
`skill validate` (pipefit 0.2.22) over 201 public skill packages
from 18 GitHub repos: 72.1% passed, 24.9% passed `--strict` — and
it caught a calibration bug (prose `license:` values parsed as
missing files) whose fix in v0.2.29 moves the pass rate to 76.6%.
Method, sample bias, data and reproduction scripts:
[docs/benchmark/](docs/benchmark/pipefit-benchmark-2026-12-28.en.md)
([Chinese full report](docs/benchmark/pipefit-benchmark-2026-12-28.zh-CN.md)).

Exit codes are uniform across commands: `0` pass/gate met
(warnings/info may exist), `1` findings or gate failure,
`2` usage error (or a probe target that could not be started),
`3` internal/IO failure — pipefit itself could not complete
(unwritable output, unreadable `--file`/baseline/verify pack,
broken MCP stdout, caught internal error), which is not a
verdict on the target and should alert separately in CI.
`verify` re-checks CRCs and manifest hashes, rejects path-traversal
entries, and fails loudly on any hash mismatch, missing file, or extra
file not listed in the manifest.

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

## Safety & trust

Probing someone else's binary should be boring. pipefit is deliberately
conservative — here is exactly what it does and does not do.

**Network, uploads, telemetry: none.** pipefit itself makes no network
connections, uploads nothing, and has no telemetry, analytics, or crash
reporting. It is a single binary with zero external dependencies, so
there is no HTTP client in it to phone home with. The only network
traffic in the whole install story is you (or `install.sh` /
`install.ps1`) downloading the release from GitHub; reports, `--json`
output, and badges are local files/stdout under your control.

**Execution: allowlisted probes only.** Probing runs `--help`
(fallback `-h`), `--version` (fallback `-V`), and one deliberately
invalid flag (`--pipefit-invalid-flag-xyz`) — never your tool's real
subcommands, never file paths or user data as arguments. Probes run
with stdin closed, stdout/stderr piped, a hard 3-second timeout per
probe (overruns are killed and reported as evidence), captured output
capped (default 256 KiB per stream), an isolated scratch working
directory, and a pager-neutral environment (`PAGER`/`GIT_PAGER`/
`MANPAGER` set to `cat`, `EDITOR`/`VISUAL` to `false`) so a tool that
pages its help can't hang the probe. Color settings are deliberately
left alone: whether a tool emits ANSI codes into a pipe is exactly
what the `no-ansi` check measures.

One explicit exception: `pipefit describe mcp --probe` spawns the MCP
server command *from your own config* and sends it `initialize` +
`tools/list` to measure the real tool-definition bill. That only ever
happens behind the explicit `--probe` flag — by default `describe`
never executes configured commands, and remote (URL) servers are
never probed.

**File modification: read-only unless you ask for a write.**
`probe`, `skill validate`, `skill verify`, and `describe` do not
modify your files (probe scratch directories under the system temp
dir are created and removed). Writes happen only where you name them:
`skill fix` is a dry-run diff by default and writes `SKILL.md` only
with `--apply` (via a same-directory temp file + rename, refusing a
symlinked `SKILL.md`); `skill pack --out`, `badge --out`, `--badge`,
and `--endpoint` write exactly the output file you specified.

**Threat model.** pipefit assumes the probed binary, the skill
folder, and MCP configs may be untrusted — but a probe is still real
code running with your privileges. A malicious binary can do anything
in its `--help`; pipefit limits *what it asks for*, it does not
sandbox what the target does. Only probe binaries you trust, ideally
in CI, a container, or a VM. Likewise, skill validation is a lint over
known dangerous patterns, not a safety proof, and a pack's
`MANIFEST.sha256` proves integrity, not trustworthiness. Probe
evidence quotes whatever the target printed — glance at a report
before sharing it publicly.

**Known limitations.** On Unix each probe runs in its own process
group and pipefit kills that group on timeout, but a grandchild that
calls `setsid` (or otherwise leaves the group) escapes that kill:
pipefit still returns within its bounded timeout instead of hanging,
but such a detached process may keep running afterwards. Scores and
lint findings are heuristics with evidence attached, not verdicts.

**Release integrity — checksums yes, signatures no.** Every release
ships `SHA256SUMS.txt` covering all assets on the page; verify before
installing (`sha256sum -c SHA256SUMS.txt`, macOS:
`shasum -a 256 -c SHA256SUMS.txt`). `install.sh` / `install.ps1`
verify the checksum automatically and refuse to install on mismatch.
Plainly stated: builds are **not code-signed** — no Apple Developer
ID signature or notarization for the macOS app (ad-hoc signature
only), no Windows Authenticode signature, and `SHA256SUMS.txt` itself
carries no GPG/cosign signature. A checksum proves the file you got
matches the release page; it does not independently prove who
published it. If that bar is too low, build from source
(`cargo install pipefit` or clone and `cargo build --release`).

**Reporting a security issue.** Please report privately via GitHub
Private Vulnerability Reporting — see [SECURITY.md](SECURITY.md) —
instead of opening a public issue.

If even the allowlisted probes are too much for a particular binary,
don't probe it — pipefit is a measuring tool, not a sandbox, and it
makes no claims about what a binary does outside the probes above.

## FAQ

**My tool scored low. Is it a bad tool?**
No. It means its interface was designed for interactive human use first.
Many beloved tools score modestly. The per-rule fixes are usually small
(honor `NO_COLOR`, add `--json`, send errors to stderr) and each one also
helps scripts and CI, not just agents.

**Why not actually run subcommands to test `--json` output for real?**
Because that would mean executing arbitrary operations with side effects.
pipefit checks what's documented and how the safe surface behaves. If you
want deeper contract tests, run your own test suite and gate on
`pipefit probe --fail-under` for the surface checks.

**Can I probe a tool that isn't installed?**
Pass a path: `pipefit probe ./path/to/binary`. pipefit only needs it to be
executable.

**Does pipefit phone home or upload results?**
No. Everything runs locally; `--json` and the badge are files/stdout you
control.

**Can I add a rule or dispute one?**
Yes — the rubric is the product, and it's meant to be argued with. See
[CONTRIBUTING.md](CONTRIBUTING.md); each check has a matching good-first-issue
template with acceptance criteria.

**Why "pipefit"?**
Because the test is whether your CLI fits in a pipe: piped output, piped
input, no human in the loop.

## More from this series

pipefit is one of a small portfolio of agent-first tools: tiny single
binaries, `--json` everywhere, MIT, one command to start. The shared
standard lives in [docs/agent-first.md](docs/agent-first.md), and pipefit
probes its own sibling tools with the same rubric — no special casing.

- [unpackvet](https://github.com/xiaoyuzhou21/unpackvet) — pre-extraction
  safety check for ZIP/TAR archives: path traversal, zip bombs, and
  filename-encoding problems, caught before you unpack.
- [enclofit](https://github.com/xiaoyuzhou21/enclofit) — parametric
  electronics enclosure generator: JSON in, single-manifold STL base + lid
  and an acceptance report out.
- [sendvet](https://github.com/xiaoyuzhou21/sendvet) — vet an Office file
  (docx/xlsx/pptx) for hidden content before you send it.
- [allowvet](https://github.com/xiaoyuzhou21/allowvet) — cross-agent
  allowlist audit: simulate 24 dangerous commands against Claude Code /
  Codex / Cursor permission rules and score the blast radius.

An agent skill for driving pipefit ships in
[skills/pipefit/SKILL.md](skills/pipefit/SKILL.md).

## Contributing

Issues, rule proposals, and pull requests are welcome — forks especially.
Start with [CONTRIBUTING.md](CONTRIBUTING.md).

## License

MIT. See [LICENSE](LICENSE).

## MCP Registry

- MCP Registry name: `mcp-name: io.github.xiaoyuzhou21/pipefit`
- 作为 MCP 服务器运行 / Run as an MCP server (stdio): `pipefit mcp`
