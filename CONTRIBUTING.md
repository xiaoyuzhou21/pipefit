# Contributing to pipefit

Thanks for stopping by. pipefit is a small tool with a public rubric, and
both halves — the code and the rubric — are meant to be argued with,
improved, and forked. This guide covers how.

## Ground rules

- **Be kind about other people's tools.** pipefit scores how a CLI behaves
  in a pipe, not whether it's a good tool. Issues, docs, and examples
  should never mock or rank-shame a probed project. "Designed for humans
  first" is a description, not a criticism.
- **Don't overclaim.** A check is a heuristic over safe probes. If a rule
  can't be decided from `--help` / `--version`-class probes, it doesn't
  belong in the rubric — propose it as a discussion instead.
- **Safety is non-negotiable.** No contribution may make pipefit run a
  probed tool's real subcommands, pass it file paths or user data, give it
  a TTY/stdin, or remove the timeout/output caps. See the Safety section
  of the README.
- **Forks are welcome.** MIT means MIT. If you take the rubric in a
  different direction, we'd love a link back, but it's not required.

## Getting set up

```sh
git clone https://github.com/xiaoyuzhou21/pipefit
cd pipefit
cargo test
cargo run -- probe git
```

Before opening a PR:

```sh
cargo fmt --check
cargo clippy -- -D warnings
cargo test
```

## How the rubric changes

The scoring rubric (sixteen checks, ruleset v2 since v0.2.0, see README)
is versioned with the tool.
Changing a rule's points, meaning, or evidence standard changes everyone's
scores, so:

1. Open an issue first, with: the rule ID, what you'd change, a real CLI
   that illustrates why, and how scores would move.
2. New rules need a safe-probe decision procedure and a fix hint a
   maintainer could act on in an afternoon.
3. Accepted rubric changes land with a CHANGELOG entry under
   `### Changed` and, if scores shift materially, a minor version bump.

Disagreeing with a rule is a contribution. Bring evidence.

## Good first issues: one per check

Each rubric check has a matching starter issue. Pick one, comment to claim
it, and open a PR that meets the acceptance criteria. All of them share
the same shape: implement or harden the check, add fixture-based tests
(fake CLI scripts under `fixtures/`), and make sure the finding's
evidence and fix text are clear enough to act on without reading code.

Shared acceptance criteria for every check issue:

- [ ] Check runs only allowlisted safe probes (`--help`/`-h`,
      `--version`/`-V`, one deliberately invalid flag; no real
      subcommands, no TTY/stdin, 3s timeout and 256 KiB output caps
      respected).
- [ ] At least two fixtures: one CLI that passes the check, one that
      fails it, with tests asserting points awarded and status.
- [ ] `--json` output for the check includes its `id`, score, max,
      status, evidence, and a non-empty fix hint when points are lost.
- [ ] README rubric table and this file stay in sync if wording changes.
- [ ] `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test` pass.

### `help` — Help is available (12 pts)
Harden the `--help` probe with the `-h` fallback.
Acceptance: a fixture whose `--help` exits 1 but prints real content
earns partial credit; one that only supports `-h` earns full points with
evidence naming which form worked; a fixture that hangs on `--help`
times out instead of hanging pipefit.

### `help-quality` — Help documents usage, options, examples (4 pts)
Detect a usage line, an options/flags listing, and an example in help
text.
Acceptance: bare one-line help scores near 0; typical
clap/argparse/cobra-style help scores full points; detection is
case-insensitive and doesn't require English beyond `usage`.

### `version` — Version is machine-checkable (8 pts)
Probe `--version`, fall back to `-V`, sanity-check the output shape.
Acceptance: `my-tool 1.2.3` and bare `1.2.3` pass; empty output or a
non-zero exit with no number scores 0; a number with a non-zero exit
earns partial credit, per the rubric.

### `structured-output` — Structured output is offered (12 pts)
Detect `--json` (full points) or JSON/`--output`/format mentions
(partial) in help text. Never execute a bare `--json` against the target.
Acceptance: common spellings are recognized; evidence quotes the matched
line; no false positive on words merely containing "json" (e.g. a
subcommand named `jsonlint`).

### `exit-codes` — Invalid usage fails loudly (12 pts)
Run one deliberately invalid flag; expect a non-zero exit.
Acceptance: exit 0 on an unknown flag scores 0 (silent success is the
failure mode agents can't detect); the invalid flag used is vanishingly
unlikely to be real (document the choice); the probe stays bound by the
timeout/output caps.

### `actionable-errors` — Errors say what to do next (8 pts)
Judge whether the invalid-flag message names the problem or points at
`--help`.
Acceptance: "unknown option: --xyz, try --help" scores full; any
non-empty message scores partial; empty output scores 0. The check must
not require English beyond common error keywords — propose additions
with real-world examples.

### `no-ansi` — No ANSI codes when piped (8 pts)
Scan piped probe output (help, version, error) for escape sequences.
Acceptance: color/bold/cursor sequences in piped output score 0 with the
evidence naming which probe was polluted; plain output scores full;
color settings in the environment are left untouched on purpose — the
check measures what the tool does into a pipe.

### `headless` — Probes finish with stdin closed, no prompts (8 pts)
Detect probes that hang or prompt under automation conditions.
Acceptance: a fixture reading from stdin scores 0 and doesn't hang
pipefit; prompt-like text (`[y/n]`, "press enter", …) with completing
probes scores partial; evidence distinguishes "hung" from "prompt-like".

### `stream-hygiene` — Help to stdout, errors to stderr (4 pts)
Check which stream help text and the invalid-flag error land on.
Acceptance: help on stdout + error on stderr scores full; each half is
scored independently; a fixture printing everything to stdout loses
exactly the error half.

### `speed` — Starts fast (4 pts)
Time the `--help` probe: full points under 1s, partial under 3s.
Acceptance: timing uses a monotonic clock; a fixture sleeping 2s scores
partial, not zero; the check never extends the 3s probe timeout to
measure a slower tool.

### `noninteractive-switch` — Unattended use is documented (5 pts)
Detect `--yes`/`--no-input`/... on option lines, or a "never prompts"
statement. Acceptance: prose mentions don't count; negated mentions
("does not support --yes") don't count; `--force` alone is partial.

### `color-control` — Color can be turned off (3 pts)
Detect `--no-color` / `NO_COLOR` documentation. Acceptance: bare
`--color` is partial; documented opt-out is full.

### `verbosity-control` — Output volume is controllable (3 pts)
Detect `--quiet`/`--silent` and `--verbose` on option lines.
Acceptance: bare `-q`/`-v` don't count (too ambiguous across tools).

### `command-surface` — Command surface is discoverable (3 pts)
Subcommands listed with descriptions, or a usage line showing the
operand. Acceptance: single-purpose tools (curl-style) can score full.

### `docs-discoverability` — Docs are discoverable (3 pts)
Count signal classes: examples, environment, config, external docs.
Acceptance: two classes full, one partial; URL + man page is one class.

### `help-economy` — Help is token-lean (3 pts)
Measure default `--help` size. Acceptance: thresholds in README;
detail belongs in subcommand help or `--help-all`.

## Other welcome contributions

- **Skill-pack checks**: new `pipefit skill validate` lints (with a
  fixture skill folder that trips each one), pack/verify edge cases
  (symlinks, empty dirs, duplicate names, non-UTF-8 filenames).
- **Badge themes**: additional SVG styles that stay self-contained and
  readable at README size.
- **Docs and translations**: README improvements; new translations
  following the `README.<lang>.md` pattern (zh-CN exists).
- **Fixture CLIs**: tiny fake tools that mimic real-world quirks
  (pager-happy help, silent success, color-everywhere) for the test suite.

## Pull requests

- One rule or one concern per PR; small is beautiful.
- Include the fixture/test changes in the same PR as the code.
- If your change moves scores, say so in the PR description and add a
  CHANGELOG entry under `Unreleased`.
- CI must be green: fmt, clippy, tests.

## Reporting issues

For a wrong score, include: the tool and version, your OS, the exact
`pipefit probe <tool> --json` output, and which rule you think misjudged
(and why). For a safety concern — anything where pipefit ran more than
the allowlisted probes, or any other vulnerability — please report it
privately via GitHub Private Vulnerability Reporting as described in
[SECURITY.md](SECURITY.md), not in a public issue.

## License

By contributing, you agree your contributions are licensed under the
project's MIT license.
