# Agent Skill supply-chain safety: audit a skill before installing it

🌐 [简体中文](skill-supply-chain-safety.zh-CN.md) | English

A skill pack is not just documentation. A `SKILL.md` can instruct an
agent to run commands, read files, or call tools, and a skill that
passed review yesterday can be replaced or edited tomorrow. Rankings,
install counts, and a green "safe" badge are not proof that the copy
you are about to install is the copy that was reviewed.

This guide is a pre-install audit workflow for Claude Code / Codex /
Agent Skills packs, using pipefit's offline checks. It is defense in
depth, not a guarantee: pipefit is not antivirus software and cannot
prove a skill is safe.

## 1. Pin what you reviewed

- Install from a specific repository **and commit**, not a floating
  branch or a look-alike name. Check the owner and repository name
  character by character — typosquatted skill names are a real
  distribution trick.
- Record the source before installing:

```sh
pipefit skill lock ./my-skill
pipefit skill lock --check ./my-skill   # later: fail if anything drifted
```

`skill.lock` pins the source repository, commit, every file's
SHA-256, allowed tools, and the rules version. If the skill is
edited, swapped, or gains new files after review, `--check` reports
the drift instead of silently accepting the new content.

## 2. Audit before the agent ever sees it

```sh
pipefit skill audit ./my-skill
```

`skill audit` is the pre-install gate: strict validate (warnings
fail) plus the `skill.lock` pin — missing lock (W049), drift from
locked file hashes/source/allowed-tools (E048), and a lock that
pins files but no source repository/commit (W046). The validate
rules also cover permission/body mismatch (E044), load-time or
silent execution (E045), impersonation/source anomalies (W046),
and hidden or disguised executables and opaque blobs (W047).
These are heuristics with synthetic-sample tests, not a safety
proof: obfuscation can evade them and a clean audit does not mean
the skill is safe.

This runs offline, read-only, with no network and no telemetry. It
checks, among other things:

- frontmatter shape, name/description rules, and trigger phrasing;
- referenced files that are missing or escape the skill directory;
- dangerous instructions and embedded secrets in `SKILL.md`;
- symlinks and path tricks that point outside the pack;
- context-budget size, so a bloated skill cannot silently crowd out
  your instructions.

Findings carry stable `PF-SKILL-*` codes with fix suggestions, and
`--format sarif` / `--format github` feed the same audit into CI and
PR annotations.

## 3. Read the executable parts yourself

Static checks catch shapes, not intent. Before installing a
third-party skill, manually read:

- every script the skill tells the agent to run;
- instructions that ask the agent to act silently, skip confirmation,
  or hide output from you;
- anything that touches credentials, browser data, wallets, or
  network uploads — a formatting skill has no business doing any of
  that.

If the declared permissions (`allowed-tools`) and the body text
disagree, treat the wider one as the truth and do not install until
the author explains it.

## 4. Keep the gate in CI

For a skills repository you maintain, run the same audit on every
change so a compromised or careless edit cannot land unreviewed:

```yaml
- uses: actions/checkout@v4
- uses: xiaoyuzhou21/pipefit@v0.2.48   # pin a full commit SHA for strict setups
  with:
    skill-dir: ./my-skill
```

`pipefit init` generates this workflow plus `skill-tests.yaml`,
pre-commit, and `skill.lock` in one step.

## What pipefit does not do

- It does not scan binaries like antivirus software, and a clean
  report is not a safety certification.
- It does not execute the skill; `--host-exec` real-host regression
  is explicit opt-in, may consume model quota, and is not a sandbox.
- It cannot judge whether a plausible-looking instruction is
  malicious in intent — that is why pinning, drift detection, and
  reading the scripts still matter.

See also: [security model](security.md),
[skill pack format](skill-pack.md),
[host regression](host-regression.md).
