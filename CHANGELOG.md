# Changelog

All notable changes to pipefit are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

Rubric changes that move scores are called out explicitly under
`### Changed`, since a score is only comparable within the same rubric
version.

## [Unreleased]

### Added

- Multi-platform prebuilt binaries on the v0.1.0 GitHub Release:
  Linux x86_64 / arm64, macOS arm64 / x86_64, and Windows x86_64
  (assets backfilled for the existing v0.1.0 tag; no code change).

## [0.1.0] - 2026-12-26

First public release. Is your CLI agent-friendly? Find out in 10 seconds.

### Added

- `pipefit probe <cli>`: scores a CLI's agent/automation-friendliness
  (0–100, grades A–F) against the published 10-check rubric (see README), with
  per-rule evidence and fix hints.
  - Safe probes only: `--help` (fallback `-h`), `--version` (fallback
    `-V`), and one deliberately invalid flag. No real subcommands, no
    TTY, stdin closed, 3-second per-probe timeout, 256 KiB output cap
    per stream, pager-neutral environment (`PAGER=cat` et al.).
  - `--json` for machine-readable results (score, grade, per-rule
    `id` / `name` / `score` / `max` / `status` / `detail` / `fix`,
    plus the raw probe runs).
  - `--fail-under <n>` CI gate: exits 1 below the threshold, 0 at or
    above it, 2 on usage errors or when the target cannot be run.
- `pipefit badge <cli> --out badge.svg`: generates a self-contained SVG
  score badge for READMEs; no third-party service involved.
- `pipefit skill validate <dir>`: lints an agent skill folder
  (`SKILL.md` frontmatter, referenced files, no absolute paths or
  obvious secrets in shipped files). Read-only.
- `pipefit skill pack <dir> --out <file>`: packs a skill folder into a
  deterministic ZIP with an embedded `MANIFEST.sha256` — same input folder,
  byte-identical output.
- `pipefit skill verify <file>`: verifies a packed skill (CRCs,
  manifest hashes, path-traversal entries); fails on hash mismatch,
  missing files, or unlisted extras.
- Documentation: English README, Simplified Chinese README
  (`README.zh-CN.md`), contributing guide with a good-first-issue list
  mapped one-to-one to the ten rubric checks.

### Notes

- The v0.1.0 GitHub Release ships prebuilt binaries for Linux
  x86_64 / arm64, macOS arm64 / x86_64, and Windows x86_64 (the Linux
  x86_64 build is about 472 KiB, stripped, measured locally); building
  from source with Cargo also works. pipefit is not on crates.io yet.
- Known limitation: a probed tool's grandchild process that calls
  `setsid` escapes pipefit's process-group cleanup on timeout.
  pipefit still returns within its bounded timeout, but the detached
  process may keep running. See the Safety section of the README.

[Unreleased]: https://github.com/xiaoyuzhou21/pipefit/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/xiaoyuzhou21/pipefit/releases/tag/v0.1.0
