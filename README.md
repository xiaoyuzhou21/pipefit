🌐 **语言 / Language: [简体中文](README.zh-CN.md) | English**

# pipefit

**pipefit is a CI checker for Claude Code and Codex skills.**
Lint your SKILL.md before it silently fails to trigger.

[![CI](https://img.shields.io/github/actions/workflow/status/xiaoyuzhou21/pipefit/ci.yml?branch=main&label=CI)](https://github.com/xiaoyuzhou21/pipefit/actions)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Release](https://img.shields.io/github/v/release/xiaoyuzhou21/pipefit)](https://github.com/xiaoyuzhou21/pipefit/releases)
[![GitHub Marketplace](https://img.shields.io/badge/GitHub%20Marketplace-pipefit-blue?logo=github)](https://github.com/marketplace/actions/pipefit-is-your-cli-agent-friendly)
[![xiaoyuzhou21/pipefit MCP server](https://glama.ai/mcp/servers/xiaoyuzhou21/pipefit/badges/score.svg)](https://glama.ai/mcp/servers/xiaoyuzhou21/pipefit)

```sh
pipefit skill validate ./my-skill
```

In CI, one step:

```yaml
# .github/workflows/skill-ci.yml
jobs:
  skill-lint:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: xiaoyuzhou21/pipefit@v0.2.69
        with:
          skill-dir: ./my-skill
          # fail-on-warning: "true"   # warnings fail too
```

Findings appear as PR inline annotations by default
(`annotations: "false"` turns them off). For Code Scanning,
`--format sarif` writes a SARIF 2.1.0 report — upload it with
`github/codeql-action/upload-sarif`; complete example:
[examples/skill-sarif.yml](examples/skill-sarif.yml).
Locally: `pipefit skill validate ./my-skill --format sarif`
(or `--format github` for workflow-command annotations).

> Strict supply-chain setups: pin the Action to a full commit SHA
> instead of a tag (`uses: xiaoyuzhou21/pipefit@<commit-sha>`), and
> verify release assets against `SHA256SUMS.txt` plus the build
> attestation — see [docs/security.md](docs/security.md).

A skill that never triggers is worse than no skill: bad frontmatter,
a description with no trigger phrasing, a referenced file that does
not exist, or a SKILL.md so long it eats the context budget — hosts
fail silently. pipefit checks frontmatter, trigger description,
referenced files, dangerous instructions and context budget with
stable diagnostic codes (`PF-SKILL-*`, error/warning/info, each with
a fix suggestion and docs link), then `pack`/`verify` share the
skill deterministically by hash. Zero dependencies, single binary
(~634 KiB stripped Linux x86_64, measured 2026-12-28), no network
by default (explicit `--host-exec` runs your local host), no
telemetry, read-only by default.

**Worried about skill supply-chain poisoning?** Audit a third-party
skill before installing it — pin the source commit, check for
dangerous instructions, and detect post-review drift with
`skill.lock`: [pre-install skill safety audit guide](docs/skill-supply-chain-safety.md).

## Install

Recommended, in order:

1. **Release package** (verifiable): download your platform's build
   from [Releases](https://github.com/xiaoyuzhou21/pipefit/releases),
   verify it against `SHA256SUMS.txt`
   (`sha256sum -c SHA256SUMS.txt`; macOS `shasum -a 256 -c`), unpack,
   put `pipefit` on your `PATH`, check `pipefit --version`.
   Desktop app installers (`.dmg` / `setup.exe` / `.deb` / AppImage,
   unsigned) are on the same release page — see
   [app/README.md](app/README.md) (Chinese).
2. **crates.io**: `cargo install pipefit`
3. **From source**: `git clone https://github.com/xiaoyuzhou21/pipefit && cd pipefit && cargo install --path .`

<details>
<summary>One-line script install (secondary — read it first)</summary>

```sh
# macOS / Linux: detects OS/arch, verifies SHA256, installs to ~/.local/bin
curl -fsSL https://raw.githubusercontent.com/xiaoyuzhou21/pipefit/main/install.sh | sh
```

```powershell
# Windows PowerShell
irm https://raw.githubusercontent.com/xiaoyuzhou21/pipefit/main/install.ps1 | iex
```

`curl | sh` runs remote code; for a security tool that should not be
your first choice. The scripts are short — read
[install.sh](install.sh) first, or use a release package above.

</details>

**Let your AI install it** — paste this one sentence to your AI agent:

> Please install pipefit for me: download the build for my OS from the latest Release at https://github.com/xiaoyuzhou21/pipefit, verify its SHA256, put it on my PATH, run `pipefit --version` to verify, then tell me how to use it (in one line: lint a Claude Code / Codex skill: `pipefit skill validate ./my-skill`).

## Skill CI check: validate, fix, pack, verify

Agent skills are usually a folder with a `SKILL.md` (YAML frontmatter:
`name`, `description`) plus scripts and references. pipefit checks that
structure, packs it deterministically, and verifies the result:

```sh
# Lint a skill folder: frontmatter present and well-formed, referenced
# files exist, no absolute paths or obvious secrets in shipped files.
pipefit skill validate ./my-skill
pipefit skill validate ./my-skill --strict   # CI gate: warnings also fail
pipefit skill validate skills/*              # lint a whole skills repo at once
pipefit skill audit ./my-skill               # pre-install: strict + skill.lock drift/source pin

# Preview mechanical frontmatter repairs as a diff (dry-run: writes
# nothing, exit 1 while repairs are pending). --apply writes.
pipefit skill fix ./my-skill
pipefit skill fix ./my-skill --apply

# Pack into a deterministic ZIP with an embedded MANIFEST.sha256
# (same input folder → byte-identical archive).
pipefit skill pack ./my-skill --out my-skill.zip

# Verify an archive against its manifest before installing or sharing.
pipefit skill verify ./my-skill.zip

# Simulated trigger regression test + release lock (offline lexical
# sim over the host-visible listing; not a measured trigger rate).
pipefit skill test ./my-skill --cases skill-tests.yaml
# Recorded real host runs vs the simulation: deviation report
# (agree / sim-overpredict / sim-underpredict / wrong-skill).
pipefit skill test ./my-skill --cases skill-tests.yaml --record host-run.yaml
pipefit skill test ./my-skill --cases skill-tests.yaml --host-run host-run.yaml
# Automatic host regression: pipefit drives your logged-in local
# codex/claude per case (explicit opt-in, fresh isolated temp
# workspace per case/attempt,
# may spend host quota; missing/not-logged-in host exits 3).
pipefit skill test ./my-skill --cases skill-tests.yaml --host-exec codex --host-out host-run.yaml
pipefit skill lock ./my-skill --cases skill-tests.yaml
# One-command onboarding: Action (static|sim|host) + cases + lock
# + pre-commit + SARIF wiring; existing files are never overwritten.
pipefit init --mode sim
pipefit skill lock --check ./my-skill
```

The lint rules are a public, versioned registry —
**skill-lint/1** with stable `PF-SKILL-*` codes (never reused or
redefined): [docs/skill-lint-rules.md](docs/skill-lint-rules.md).
`validate` is read-only and safe to run in CI on every skill change.
Diagnostics come in three severities — `error`, `warning`, `info`
(placeholder hints such as TODO left in the body; info never
fails) — and every diagnostic carries a fix suggestion plus a
docs link to its rule, and the rule's source (`fix`/`fix_zh`/
`docs`/`source` in JSON — spec vs host-doc vs advisory, so author
guidance is never mistaken for an official standard; printed
under each finding in human output). Warnings pass by default; `--strict` makes them fail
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

Teams record reviewed findings in `pipefit.toml` at the repo
root: suppress a rule or move its severity, always with a
reason and an optional expiry date after which the finding
resurfaces with a reminder. Suppressed findings stay visible
in human/JSON/SARIF/GitHub-annotation reports — they only stop
counting toward the gate — and loading/safety-critical codes
(secrets, symlinks, missing SKILL.md) cannot be silenced at
all. `validate`/`pack` discover the nearest `pipefit.toml`
upward automatically (`--config`/`--no-config` override):
[docs/team-config.md](docs/team-config.md).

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


- Rule registry (skill-lint/1): [docs/skill-lint-rules.md](docs/skill-lint-rules.md)
- Which host/spec each rule comes from: [docs/compatibility.md](docs/compatibility.md)
- Trigger test cases, skill.lock, compatibility matrix: [docs/skill-compat.md](docs/skill-compat.md) · example: [examples/skill-compat/](examples/skill-compat/)
- Five deliberately broken skills and what pipefit reports: [examples/broken-skills/](examples/broken-skills/)
- A skill that passes: [examples/sample-skill/](examples/sample-skill/) · CI template: [examples/skill-ci.yml](examples/skill-ci.yml) · pre-commit: [docs/pre-commit.md](docs/pre-commit.md)
- Team config `pipefit.toml` (rule suppression/severity with reason + expiry, team strict gate): [docs/team-config.md](docs/team-config.md) · sample: [examples/team-config/](examples/team-config/)
- pre-commit hook: [examples/pre-commit-config.yaml](examples/pre-commit-config.yaml) · Editors (VS Code tasks/problemMatcher, Neovim, JetBrains): [examples/editor/](examples/editor/)
- Real-world benchmark (201 public skills): [docs/benchmark/](docs/benchmark/pipefit-benchmark-2026-12-28.en.md)

## Secondary: Agent Automation Readiness (`probe`)

`pipefit probe <command>` checks whether a CLI's automation surface
(`--help`, `--version`, `--json`, exit codes, headless behaviour)
suits agents and scripts, scored 0–100 over 16 checks with safe
probes only. This is **automation readiness, not software quality**:
an excellent human-first interactive tool may score modestly, and
that is fine. Rubric, JSON/CI gates and badges:
[docs/probe.md](docs/probe.md).

## Secondary: MCP & describe

`pipefit mcp` exposes the skill validator (and probe) as MCP tools;
`pipefit describe` simulates the skill/MCP listing your agent
actually sees (truncation, lost trigger words, token bill), secrets
always redacted. Details: [docs/mcp.md](docs/mcp.md).

## Safety & trust

No uploads, no telemetry. `skill validate` is read-only and never
executes skill content; probing runs only allowlisted
`--help`/`--version`/one invalid flag with timeouts. The sole
exception is explicit `skill test --host-exec`, which drives your
logged-in local Claude Code/Codex per case in a fresh isolated
temp workspace per case/attempt, created exclusively and
removed on every exit path
(may spend host quota; the host may use the network or
call tools) — a measuring tool, not a sandbox. Release integrity: `SHA256SUMS.txt`, build
attestations and an SBOM per release; builds are not code-signed
(stated plainly). Full threat model, known limitations and
verification commands: [docs/security.md](docs/security.md) ·
reporting: [SECURITY.md](SECURITY.md).

## FAQ

**My tool scored low on probe. Is it a bad tool?**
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
- [Real host regression](docs/host-regression.md) · [Versioning policy](docs/versioning.md)
