[简体中文](README.zh-CN.md) | English

# pipefit

**Is your CLI agent-friendly? Find out in 10 seconds.**

[![CI](https://img.shields.io/github/actions/workflow/status/xiaoyuzhou21/pipefit/ci.yml?branch=main&label=CI)](https://github.com/xiaoyuzhou21/pipefit/actions)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![pipefit score](https://img.shields.io/badge/pipefit-self--checked-brightgreen.svg)](#badge)

Coding agents, CI scripts, and shell pipelines all drive CLIs the same way:
no TTY, no human watching, output piped into a parser. Plenty of excellent
tools were designed for a person at a terminal first — interactive prompts,
colored spinners, progress bars on stdout, success with no output at all —
and those choices quietly break automation.

`pipefit` checks how well a CLI behaves when nobody is watching. It runs a
small set of safe probes (`--help`, `--version`, and friends), scores what it
finds against a published rubric, and tells you exactly what to fix. It also
ships `pipefit skill`, a validator/packer for agent skill folders
(`SKILL.md` + supporting files), so skills can be checked, packed
deterministically, and verified by hash before you share them.

pipefit is a single binary with zero external dependencies — about
472 KiB for the stripped Linux x86_64 release build (v0.1.0, measured
locally on 2026-12-26; other platforms will differ somewhat).

A low score is not a verdict on a tool's quality. It means "designed for
humans first" — which is a fine thing to be. pipefit just makes the
automation-facing surface visible, measurable, and easy to improve.

## Quick start

Download the prebuilt binary for your platform from the
[v0.1.0 release](https://github.com/xiaoyuzhou21/pipefit/releases/tag/v0.1.0),
verify it against the release's `SHA256SUMS.txt`
(`sha256sum -c SHA256SUMS.txt`, or `shasum -a 256 -c SHA256SUMS.txt` on
macOS), unpack it, and put `pipefit` (`pipefit.exe` on Windows) on your
`PATH`:

| Platform | Asset |
|---|---|
| Linux x86_64 | `pipefit-v0.1.0-x86_64-unknown-linux-gnu.tar.gz` |
| Linux arm64 | `pipefit-v0.1.0-aarch64-unknown-linux-gnu.tar.gz` |
| macOS Apple Silicon (arm64) | `pipefit-v0.1.0-aarch64-apple-darwin.tar.gz` |
| macOS Intel (x86_64) | `pipefit-v0.1.0-x86_64-apple-darwin.tar.gz` |
| Windows x86_64 | `pipefit-v0.1.0-x86_64-pc-windows-msvc.zip` |

**From source** (any platform with a Rust toolchain):

```sh
git clone https://github.com/xiaoyuzhou21/pipefit
cd pipefit
cargo install --path .
```

pipefit is not published on crates.io yet, so `cargo install pipefit`
does not work for now — use the release binary or the source build above.

Probe any CLI on your `PATH` (or pass a path to a binary):

```sh
pipefit probe git
pipefit probe ./target/release/my-tool
```

Example output (trimmed from a real local run, `pipefit probe git`):

```text
pipefit probe: git  ->  84/100  (grade B)

[PASS]  15/15  Help is available (--help exits 0 with real content)
       `git --help` exit=Some(0), 2126 bytes of output
[PART]   4/5   Help documents usage, options and examples
       usage section: true, options listed: true, examples: false
       fix: Include a Usage line, an options list and at least one example in --help.
[FAIL]   0/15  Structured output is offered (--json or equivalent, per --help)
       no --json / structured output mentioned in --help
       fix: Add --json (or --output json) so agents parse data, not prose.
...
```

## Scoring rubric

100 points across ten checks. Every rule is checked from safe probes
only (see [Safety](#safety)); pipefit never runs your tool's real
subcommands. Rules are heuristics — each finding comes with the evidence it
was based on, so you can judge for yourself.

| ID | Rule | Points | How it's checked |
|----|------|-------:|------------------|
| `help` | `--help` is available: exits 0 with real content | 15 | Runs `--help` (falls back to `-h`); partial credit if content prints but exit is non-zero |
| `help-quality` | Help documents usage, options, and examples | 5 | Help text contains a usage line, an options/flags listing, and an example |
| `version` | `--version` is machine-checkable: exits 0 with a number | 10 | Runs `--version` (falls back to `-V`); partial credit if a number prints but exit is non-zero |
| `structured-output` | Structured output is offered (`--json` or equivalent) | 15 | Judged from `--help` advertising — pipefit never executes a bare `--json` against an unknown tool; partial credit for mentioning JSON/`--output`/formats without a `--json` flag |
| `exit-codes` | Invalid usage fails loudly (non-zero exit, no silent success) | 15 | Runs one deliberately invalid flag (`--pipefit-invalid-flag-xyz`) and expects a non-zero exit |
| `actionable-errors` | Error messages tell the caller what to do next | 10 | The invalid-flag message names the problem / points at `--help`; partial credit for any non-empty message |
| `no-ansi` | No ANSI color/escape codes when stdout is not a TTY | 10 | Piped probe output (help, version, error) contains no escape sequences |
| `headless` | Headless-safe: probes finish with stdin closed, no prompts | 10 | No probe hangs past the timeout; partial credit if prompt-like text appears but probes complete |
| `stream-hygiene` | Help goes to stdout, errors go to stderr | 5 | Help text lands on stdout; the invalid-flag error lands on stderr |
| `speed` | Starts fast (`--help` under 1s) | 5 | Timed `--help` probe; partial credit under 3s |

Grades: **A** ≥ 90 · **B** ≥ 75 · **C** ≥ 60 · **D** ≥ 40 · **F** < 40.
Grades describe automation-friendliness at probe time, nothing more.
A human-first TUI can be a wonderful tool and still grade low here —
that's information, not an insult.

### Measured scores

Scores for a few well-known CLIs, measured with pipefit itself. Only tools
whose maintainers opted in, or that we probed locally for illustration, are
listed; the point is the rubric, not a ranking.

| CLI | Score | Grade | What cost points |
|-----|------:|-------|------------------|
| `pipefit` (self-check) | 100 | A | — |
| `curl` | 91 | A | no examples in `--help`; `--json` not advertised in help summary |
| `ls` (GNU coreutils) | 85 | B | no `--json` / structured output |
| `git` | 84 | B | no `--json`; no examples in `--help` |
| `python3` | 84 | B | no `--json`; no examples in `--help` |
| `fixtures/good-cli.sh` (reference fixture) | 100 | A | — |
| `fixtures/bad-cli.sh` (deliberately broken fixture) | 35 | F | silent success on bad flags, ANSI in pipes, no `--version`, no `--json` |

Measured locally on Linux x86_64 (2026-12-26) with the v0.1.0 release
binary; versions:
git 2.43.0, curl 8.5.0, GNU ls 9.4, Python 3.12.3. Reproduce with
`pipefit probe <cli> --json`. Scores describe the probed surface only —
`git` and `python3` are superb tools that simply don't offer `--json`.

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

```yaml
# .github/workflows/ci.yml
- name: Check CLI is agent-friendly
  run: |
    cargo install --git https://github.com/xiaoyuzhou21/pipefit --tag v0.1.0 pipefit
    pipefit probe ./target/release/my-tool --fail-under 80 --json > pipefit.json
```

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

## Skill folders: validate, pack, verify

Agent skills are usually a folder with a `SKILL.md` (YAML frontmatter:
`name`, `description`) plus scripts and references. pipefit checks that
structure, packs it deterministically, and verifies the result:

```sh
# Lint a skill folder: frontmatter present and well-formed, referenced
# files exist, no absolute paths or obvious secrets in shipped files.
pipefit skill validate ./my-skill

# Pack into a deterministic ZIP with an embedded MANIFEST.sha256
# (same input folder → byte-identical archive).
pipefit skill pack ./my-skill --out my-skill.zip

# Verify an archive against its manifest before installing or sharing.
pipefit skill verify ./my-skill.zip
```

`validate` is read-only and safe to run in CI on every skill change.
`verify` re-checks CRCs and manifest hashes, rejects path-traversal
entries, and fails loudly on any hash mismatch, missing file, or extra
file not listed in the manifest.

## Safety

Probing someone else's binary should be boring. pipefit is deliberately
conservative:

- **Allowlisted probes only.** pipefit runs `--help` (fallback `-h`), `--version`
  (fallback `-V`), and one deliberately invalid flag
  (`--pipefit-invalid-flag-xyz`). It never runs your
  tool's real subcommands, never passes file paths or user data, and never
  touches the network.
- **No TTY, no stdin.** Probes run with stdin closed and stdout/stderr
  piped — the same conditions an agent or CI job would create. A tool that
  waits for input simply times out and loses the relevant points.
- **Timeouts.** Each probe has a hard 3-second timeout; a process that
  overruns is killed, and the timeout itself is reported as evidence
  (that's the `headless` check failing, not pipefit hanging).
- **Output caps.** Captured output is capped (default 256 KiB per stream);
  anything beyond that is truncated and noted in the evidence.
- **Pager-neutral environment.** `PAGER`, `GIT_PAGER`, and `MANPAGER` are
  set to `cat` (and `EDITOR`/`VISUAL` to `false`), so a tool that pages
  its help can't hang the probe — the same courtesy CI environments
  extend. Color settings are deliberately left alone: whether a tool
  emits ANSI codes into a pipe is exactly what the `no-ansi` check
  measures.
- **Known limitation — detached grandchildren.** On Unix each probe runs
  in its own process group, and on timeout pipefit kills that group.
  A grandchild process that calls `setsid` (or otherwise leaves the
  group) escapes that kill: pipefit still returns within its bounded
  timeout instead of hanging, but such a detached process may keep
  running afterwards. pipefit does not claim to reap processes that
  deliberately detach themselves.

If even that is too much for a particular binary, don't probe it — pipefit
is a measuring tool, not a sandbox, and it makes no claims about what a
binary does outside the probes above.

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
- Enclofit — parametric enclosure generator. Coming soon.

An agent skill for driving pipefit ships in
[skills/pipefit/SKILL.md](skills/pipefit/SKILL.md).

## Contributing

Issues, rule proposals, and pull requests are welcome — forks especially.
Start with [CONTRIBUTING.md](CONTRIBUTING.md).

## License

MIT. See [LICENSE](LICENSE).
