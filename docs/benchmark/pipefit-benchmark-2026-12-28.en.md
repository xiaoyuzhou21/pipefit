# pipefit skill benchmark — English summary (2026-12-28)

> **Calibration fix (v0.2.29, 2026-12-28):** the prose-`license:` false
> positive this report identified is fixed — only a whitespace-free
> path-like token (e.g. `LICENSE.txt`) is checked as a file reference;
> prose such as "Complete terms in LICENSE.txt" or "Apache-2.0 / MIT"
> no longer raises E030. Recomputed on this sample, the pass rate moves
> from 145/201 (72.1%) to **154/201 (76.6%)** and anthropics/skills from
> 2/12 to 11/12; the strict rate is unchanged (those 9 packages still
> carry warnings). Figures below are the original pipefit 0.2.22 run,
> kept unrewritten as the pre-calibration baseline.


Full report (Chinese): `pipefit-benchmark-2026-12-28.zh-CN.md`. Data: `data/results.json`,
`data/sample-manifest.json`; reproduction: `scripts/collect.py` + `scripts/analyze.py`.

**Tool:** pipefit 0.2.22 (existing published build, skill-lint/1 rules; no pipefit code was changed).
**Sample:** 201 real public Agent Skill packages from 18 GitHub repos, commits pinned,
per-repo cap 12, stride-sampled from each repo's `*/SKILL.md` pool (root/example/test/nested skills
and re-hosting aggregators excluded), deduplicated by SKILL.md content hash. Only aggregate
statistics, repo names/links and diagnostic codes are reported; no skill content is copied.

| Metric | Result |
|---|---|
| `skill validate` pass (0 errors) | **145/201 = 72.1%** (Wilson 95% CI 65.6–77.9%) |
| Strict pass (0 errors, 0 warnings) | **50/201 = 24.9%** (95% CI 19.4–31.3%) |
| Errors per package | median 0, p90 2, max 37 |
| Warnings per package | median 1, p90 4, max 55 |

**Top failure modes (share of packages):** W041 high-risk pattern 31.8%, W025 weak trigger
description 27.4%, W010 unconventional top-level entries 25.9%; on the error side E040 dangerous
instruction pattern 15.9% (mostly "pipes remote content into a shell" install instructions,
27 packages) and E030 missing referenced file 12.4%.

**Calibration findings:** (1) 9 packages (all in anthropics/skills) fail *only* because a prose
`license:` value is parsed as a file reference (E030) — fixing that one class moves the pass rate
to 154/201 (76.6%) and the official repo from 2/12 to 11/12. (2) `when_to_use` is used by 0/201
packages; trigger text lives in `description` (median 251 chars, none over the 1024 cap).
(3) Hard-spec rules (frontmatter syntax, name validity, empty body) never fire in this sample —
no discriminative weight there. (4) W041 is too common (and often legitimate work content) to
penalize heavily; W025/W010 carry real signal. (5) A synthetic 201-package co-install
(`describe simulate`) leaves only 6 fully visible descriptions under Claude Code listing rules
and 8 under Codex — illustrative magnitude only, not a real trigger rate.

**Limitations:** star-sorted public GitHub repos (English-leaning, survivor-biased; pass rates are
optimistic), per-repo cap instead of population weighting, deterministic stride sampling, no human
ground truth (popular ≠ good, pass ≠ safe), snapshot of 2026-12-28 with pipefit 0.2.22.
