//! skill test / skill lock — first step toward a Skill compatibility
//! test platform (pipefit-skill-tests/1 + pipefit-skill-lock/1).
//!
//! Honest boundary, stated everywhere this prints: the trigger
//! simulation is OFFLINE and LEXICAL. It reuses `describe::simulate`
//! to compute what listing text survives each host's per-skill cap
//! and listing budget, then scores prompt/listing token overlap.
//! It does not run Claude Code, Codex, or any model, and a passing
//! simulated rate is not a measured host trigger rate. Its value is
//! regression detection: if a description edit, a truncation cut,
//! or a budget squeeze stops the prompt's own words from matching
//! the visible listing, the simulated rate drops before users do.

use crate::describe::{self, Agent, Skill as DescribeSkill, Status};
use crate::sha256::sha256_hex;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub const CASES_FORMAT: &str = "pipefit-skill-tests/1";
pub const LOCK_FORMAT: &str = "pipefit-skill-lock/1";
pub const HOST_RUN_FORMAT: &str = "pipefit-host-run/1";
pub const LOCK_NAME: &str = "skill.lock";
pub const SIM_VERSION: &str = "lexical/1";
/// Minimum prompt-token coverage for a simulated trigger. Advisory
/// heuristic, versioned with SIM_VERSION; not a host constant.
pub const TRIGGER_THRESHOLD: f64 = 0.15;

#[derive(Debug, Clone, PartialEq)]
pub struct Case {
    pub id: String,
    pub prompt: String,
    /// `None` = expect no skill to trigger.
    pub expect: Option<String>,
    pub lang: Option<String>,
    /// `claude-code` / `codex` / `both`; `None` = CLI default.
    pub host: Option<String>,
}

/// Parse the pipefit-skill-tests/1 YAML subset (zero dependencies,
/// same stance as the frontmatter parser: a deliberate subset,
/// unknown keys are errors, nothing is guessed).
///
/// ```yaml
/// format: pipefit-skill-tests/1   # optional
/// version: 1                      # optional, must be 1
/// cases:
///   - prompt: "帮我检查这个 CSV"
///     expect_skill: csv-review
///     lang: zh                    # optional, recorded in reports
///     host: both                  # optional: claude-code|codex|both
///   - id: no-trigger-weather      # optional, default case-N
///     prompt: "明天天气怎么样"
///     expect_skill: none          # none|null|~ = expect no trigger
/// ```
/// A bare top-level list (no `cases:` header) is also accepted.
pub fn parse_cases(text: &str) -> Result<Vec<Case>, String> {
    let mut cases: Vec<Case> = Vec::new();
    let mut current: Option<Vec<(String, String, usize)>> = None;
    let mut seen_cases_header = false;

    let finish = |current: &mut Option<Vec<(String, String, usize)>>,
                  cases: &mut Vec<Case>|
     -> Result<(), String> {
        if let Some(fields) = current.take() {
            cases.push(case_from_fields(fields, cases.len() + 1)?);
        }
        Ok(())
    };

    for (idx, raw) in text.lines().enumerate() {
        let lineno = idx + 1;
        let line = raw.trim_end();
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if line.contains('\t') {
            return Err(format!("line {lineno}: tabs are not supported, use spaces"));
        }
        let indent = line.len() - line.trim_start().len();
        if let Some(rest) = trimmed.strip_prefix("- ") {
            finish(&mut current, &mut cases)?;
            current = Some(Vec::new());
            if !rest.trim().is_empty() {
                push_field(&mut current, rest, lineno)?;
            }
            continue;
        }
        if trimmed == "-" {
            finish(&mut current, &mut cases)?;
            current = Some(Vec::new());
            continue;
        }
        if indent == 0 && current.is_none() {
            // Top-level metadata before the case list.
            let (key, value) = split_kv(trimmed, lineno)?;
            match key.as_str() {
                "cases" => {
                    if !value.is_empty() {
                        return Err(format!("line {lineno}: `cases:` takes no inline value"));
                    }
                    seen_cases_header = true;
                }
                "format" => {
                    if value != CASES_FORMAT {
                        return Err(format!(
                            "line {lineno}: unknown format `{value}` (expected {CASES_FORMAT})"
                        ));
                    }
                }
                "version" => {
                    if value != "1" {
                        return Err(format!(
                            "line {lineno}: unsupported cases version `{value}` (expected 1)"
                        ));
                    }
                }
                other => {
                    return Err(format!(
                        "line {lineno}: unknown top-level key `{other}` (format|version|cases)"
                    ));
                }
            }
            continue;
        }
        if current.is_none() {
            return Err(format!(
                "line {lineno}: expected a `- prompt: ...` case item"
            ));
        }
        push_field(&mut current, trimmed, lineno)?;
    }
    finish(&mut current, &mut cases)?;
    let _ = seen_cases_header;
    if cases.is_empty() {
        return Err("no cases found (expected at least one `- prompt: ...` item)".into());
    }
    let mut ids = BTreeSet::new();
    for c in &cases {
        if !ids.insert(c.id.clone()) {
            return Err(format!("duplicate case id `{}`", c.id));
        }
    }
    Ok(cases)
}

fn split_kv(s: &str, lineno: usize) -> Result<(String, String), String> {
    let (k, v) = s
        .split_once(':')
        .ok_or_else(|| format!("line {lineno}: expected `key: value`, got `{s}`"))?;
    Ok((
        k.trim().to_string(),
        crate::skill::decode_yaml_scalar(v.trim()),
    ))
}

fn push_field(
    current: &mut Option<Vec<(String, String, usize)>>,
    s: &str,
    lineno: usize,
) -> Result<(), String> {
    let (key, value) = split_kv(s, lineno)?;
    let fields = match current {
        Some(f) => f,
        None => return Err(format!("line {lineno}: field outside a case item")),
    };
    if fields.iter().any(|(k, _, _)| *k == key) {
        return Err(format!("line {lineno}: duplicate key `{key}` in one case"));
    }
    fields.push((key, value, lineno));
    Ok(())
}

/// A skill reference in a case / host-run record: a name, or an
/// explicit `none`/`null`/`~` for "no skill". An empty value is
/// an unfilled placeholder, never a synonym for `none` — the
/// `--record` template ships `actual_skill: ""`, and treating
/// that as "nothing triggered" would let a half-filled template
/// parse as a measured no-trigger observation.
fn parse_skill_ref(value: &str, key: &str, lineno: usize) -> Result<Option<String>, String> {
    match value {
        "none" | "null" | "~" => Ok(None),
        _ if value.trim().is_empty() => Err(format!(
            "line {lineno}: `{key}` is empty (a skill name, or `none` for no skill)"
        )),
        _ => Ok(Some(value.to_string())),
    }
}

fn case_from_fields(fields: Vec<(String, String, usize)>, n: usize) -> Result<Case, String> {
    let mut id = None;
    let mut prompt = None;
    let mut expect: Option<Option<String>> = None;
    let mut lang = None;
    let mut host = None;
    for (key, value, lineno) in fields {
        match key.as_str() {
            "id" => id = Some(value),
            "prompt" => prompt = Some(value),
            "expect_skill" => expect = Some(parse_skill_ref(&value, "expect_skill", lineno)?),
            "lang" => lang = Some(value),
            "host" => {
                let h = value.to_ascii_lowercase();
                if !matches!(h.as_str(), "claude-code" | "claude" | "codex" | "both") {
                    return Err(format!(
                        "line {lineno}: unknown host `{value}` (claude-code|codex|both)"
                    ));
                }
                host = Some(if h == "claude" {
                    "claude-code".into()
                } else {
                    h
                });
            }
            other => {
                return Err(format!(
                    "line {lineno}: unknown case key `{other}` (id|prompt|expect_skill|lang|host)"
                ));
            }
        }
    }
    let prompt = prompt
        .filter(|p| !p.trim().is_empty())
        .ok_or_else(|| format!("case {n}: missing or empty `prompt`"))?;
    let expect = expect
        .ok_or_else(|| format!("case {n}: missing `expect_skill` (a skill name, or `none`)"))?;
    Ok(Case {
        id: id
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("case-{n}")),
        prompt,
        expect,
        lang,
        host,
    })
}

#[derive(Debug, Clone)]
pub struct SkillInfo {
    pub name: String,
    pub dir: PathBuf,
    pub describe: DescribeSkill,
    pub allowed_tools: Vec<String>,
    /// Frontmatter `version:` when declared (ecosystem field).
    pub version: Option<String>,
}

/// Load one skill folder for testing/locking. Read-only; a missing
/// SKILL.md is an error here (run `skill validate` for diagnostics).
pub fn load_skill(dir: &Path) -> Result<SkillInfo, String> {
    let md_path = dir.join("SKILL.md");
    let content = std::fs::read_to_string(&md_path)
        .map_err(|e| format!("cannot read {}: {e}", md_path.display()))?;
    let fallback = dir
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "skill".into());
    let describe = describe::parse_skill_md(&content, &fallback, &md_path, "skill-test");
    let allowed_tools = extract_allowed_tools(&content);
    let version = extract_frontmatter_scalar(&content, "version");
    Ok(SkillInfo {
        name: describe.name.clone(),
        dir: dir.to_path_buf(),
        describe,
        allowed_tools,
        version,
    })
}

/// One top-level frontmatter scalar (`version:` etc.), or `None`.
/// Indented lines are nested maps, not the field itself.
fn extract_frontmatter_scalar(content: &str, key: &str) -> Option<String> {
    let mut in_frontmatter = false;
    for line in content.lines() {
        let t = line.trim_end();
        if t.trim() == "---" {
            if in_frontmatter {
                break;
            }
            in_frontmatter = true;
            continue;
        }
        if !in_frontmatter || line.starts_with(|c: char| c.is_whitespace()) {
            continue;
        }
        if let Some(rest) = t.strip_prefix(key).and_then(|r| r.strip_prefix(':')) {
            let v = crate::skill::decode_yaml_scalar(rest.trim());
            return Some(v).filter(|s| !s.trim().is_empty());
        }
    }
    None
}

fn extract_allowed_tools(content: &str) -> Vec<String> {
    // Frontmatter only: an `allowed-tools:` line in the body is
    // prose, not a permission declaration.
    let mut in_frontmatter = false;
    for line in content.lines() {
        let t = line.trim();
        if t == "---" {
            if in_frontmatter {
                break;
            }
            in_frontmatter = true;
            continue;
        }
        if !in_frontmatter {
            continue;
        }
        if let Some(rest) = t.strip_prefix("allowed-tools:") {
            let v = crate::skill::decode_yaml_scalar(rest.trim());
            let v = v.trim_matches(|c| c == '[' || c == ']');
            return v
                .split(|c: char| c == ',' || c.is_whitespace())
                .map(|s| s.trim().trim_matches('"').trim_matches('\'').to_string())
                .filter(|s| !s.is_empty())
                .collect();
        }
    }
    Vec::new()
}

const STOPWORDS: &[&str] = &[
    "the", "a", "an", "to", "for", "of", "and", "or", "please", "help", "me", "my", "this", "that",
    "with", "when", "use", "using", "used", "skill", "skills", "user", "users", "is", "are", "it",
    "in", "on", "how", "what", "can", "you", "i",
];

/// Tokenize for lexical overlap: ASCII words (len ≥ 2, stopwords
/// dropped) plus CJK character bigrams (unigram for a lone char).
/// Bigrams are what make Chinese prompts match Chinese descriptions
/// without a segmenter.
pub fn tokenize(text: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut word = String::new();
    let mut cjk: Vec<char> = Vec::new();
    let flush_word = |word: &mut String, out: &mut BTreeSet<String>| {
        if word.len() >= 2 && !STOPWORDS.contains(&word.as_str()) {
            out.insert(word.clone());
        }
        word.clear();
    };
    let flush_cjk = |cjk: &mut Vec<char>, out: &mut BTreeSet<String>| {
        if cjk.len() == 1 {
            out.insert(cjk[0].to_string());
        } else {
            for w in cjk.windows(2) {
                out.insert(w.iter().collect());
            }
        }
        cjk.clear();
    };
    for c in text.chars() {
        if c.is_ascii_alphanumeric() {
            flush_cjk(&mut cjk, &mut out);
            word.push(c.to_ascii_lowercase());
        } else if is_cjk(c) {
            flush_word(&mut word, &mut out);
            cjk.push(c);
        } else {
            flush_word(&mut word, &mut out);
            flush_cjk(&mut cjk, &mut out);
        }
    }
    flush_word(&mut word, &mut out);
    flush_cjk(&mut cjk, &mut out);
    out
}

fn is_cjk(c: char) -> bool {
    matches!(c as u32, 0x4E00..=0x9FFF | 0x3400..=0x4DBF | 0x3040..=0x30FF | 0xAC00..=0xD7AF)
}

#[derive(Debug, Clone)]
pub struct CaseResult {
    pub id: String,
    pub host: String,
    pub prompt: String,
    pub expect: Option<String>,
    pub predicted: Option<String>,
    /// Prompt-token coverage of the predicted (or best) skill.
    pub score: f64,
    pub pass: bool,
    /// Listing status of the expected skill under this host
    /// (visible/truncated/name-only/omitted), or "n/a".
    pub listing_status: String,
}

/// Run cases against the loaded skills. Hosts default to both;
/// a case-level `host:` narrows that case. Listing visibility per
/// host comes from `describe::simulate` (caps + budget), so a
/// description whose trigger words fall past the cut scores on
/// only what the host would actually show.
pub fn run_cases(
    cases: &[Case],
    skills: &[SkillInfo],
    default_hosts: &[Agent],
    context_tokens: Option<u64>,
) -> Vec<CaseResult> {
    let describe_skills: Vec<DescribeSkill> = skills.iter().map(|s| s.describe.clone()).collect();
    // Simulate once per host, reuse for every case.
    let sims: Vec<(Agent, describe::Simulation)> = [Agent::ClaudeCode, Agent::Codex]
        .iter()
        .map(|a| (*a, describe::simulate(&describe_skills, *a, context_tokens)))
        .collect();

    let mut results = Vec::new();
    for case in cases {
        let hosts: Vec<Agent> = match case.host.as_deref() {
            Some("claude-code") => vec![Agent::ClaudeCode],
            Some("codex") => vec![Agent::Codex],
            Some("both") => vec![Agent::ClaudeCode, Agent::Codex],
            _ => default_hosts.to_vec(),
        };
        let prompt_tokens = tokenize(&case.prompt);
        for host in hosts {
            let sim = &sims.iter().find(|(a, _)| *a == host).map(|(_, s)| s);
            let mut scored: Vec<(usize, f64)> = Vec::new();
            if let Some(sim) = sim {
                for (i, entry) in sim.entries.iter().enumerate() {
                    // Omitted = not in the listing at all: the host
                    // shows neither description nor name, so it
                    // cannot trigger. Name-only still lists the
                    // name and may match on it.
                    if entry.status == Status::Omitted {
                        scored.push((i, 0.0));
                        continue;
                    }
                    let listing =
                        format!("{} {}", entry.name.replace('-', " "), entry.visible_text);
                    let listing_tokens = tokenize(&listing);
                    let hits = prompt_tokens.intersection(&listing_tokens).count();
                    let score = if prompt_tokens.is_empty() {
                        0.0
                    } else {
                        hits as f64 / prompt_tokens.len() as f64
                    };
                    scored.push((i, score));
                }
            }
            scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            let best = scored.first().copied();
            let second = scored.get(1).map(|s| s.1).unwrap_or(0.0);
            // A tie at the top is ambiguity, not a trigger: hosts
            // would pick unpredictably, so predict nothing.
            let predicted = match best {
                Some((i, score)) if score >= TRIGGER_THRESHOLD && score > second + f64::EPSILON => {
                    Some(skills[i].name.clone())
                }
                _ => None,
            };
            let listing_status = match (&case.expect, sim) {
                (Some(name), Some(sim)) => sim
                    .entries
                    .iter()
                    .find(|e| &e.name == name)
                    .map(|e| e.status.label().to_string())
                    .unwrap_or_else(|| "not-loaded".into()),
                _ => "n/a".into(),
            };
            results.push(CaseResult {
                id: case.id.clone(),
                host: host.label().to_string(),
                prompt: case.prompt.clone(),
                expect: case.expect.clone(),
                pass: predicted == case.expect,
                predicted,
                score: best.map(|(_, s)| s).unwrap_or(0.0),
                listing_status,
            });
        }
    }
    results
}

#[derive(Debug, Clone)]
pub struct SkillRate {
    pub host: String,
    pub skill: String,
    pub expected: usize,
    pub passed: usize,
}

impl SkillRate {
    pub fn rate(&self) -> f64 {
        if self.expected == 0 {
            1.0
        } else {
            self.passed as f64 / self.expected as f64
        }
    }
}

/// Per-(host, skill) simulated trigger pass rate over cases that
/// expect that skill. `expect_skill: none` cases count only in the
/// overall total, not against any skill.
pub fn summarize(results: &[CaseResult]) -> Vec<SkillRate> {
    let mut out: Vec<SkillRate> = Vec::new();
    for r in results {
        if let Some(name) = &r.expect {
            match out
                .iter_mut()
                .find(|s| s.host == r.host && &s.skill == name)
            {
                Some(s) => {
                    s.expected += 1;
                    if r.pass {
                        s.passed += 1;
                    }
                }
                None => out.push(SkillRate {
                    host: r.host.clone(),
                    skill: name.clone(),
                    expected: 1,
                    passed: usize::from(r.pass),
                }),
            }
        }
    }
    out.sort_by(|a, b| a.host.cmp(&b.host).then(a.skill.cmp(&b.skill)));
    out
}

// ------------------------------------------------------------ host-run

/// One recorded REAL host observation (`pipefit-host-run/1`):
/// someone actually ran the case prompt in Claude Code / Codex
/// with the skills installed and wrote down what triggered.
/// pipefit never produces these itself — it only parses and
/// compares them against the offline simulation, so simulated
/// and measured data can never be silently mixed.
#[derive(Debug, Clone, PartialEq)]
pub struct HostRun {
    pub case_id: String,
    /// `claude-code` / `codex` — a real run happens on one host.
    pub host: String,
    pub host_version: String,
    pub model: String,
    /// Model version/build as shown by the host, when it shows one
    /// separately from the model id. Optional: many hosts fold the
    /// version into `model`, and inventing a split would be worse
    /// than recording only what was displayed.
    pub model_version: Option<String>,
    /// `YYYY-MM-DD`, the day the run was observed.
    pub date: String,
    /// The prompt exactly as sent, when recorded. Compared against
    /// the case prompt: a record whose prompt drifted from the
    /// case is flagged, not silently joined as if identical.
    pub prompt: Option<String>,
    /// Expected skill as recorded at run time. `None` = not
    /// recorded; `Some(None)` = recorded as expecting no trigger.
    pub expect_skill: Option<Option<String>>,
    /// Skill that actually triggered; `None` = none triggered.
    pub actual: Option<String>,
    /// Tools the host actually called during the run, in order.
    /// `None` = not recorded; `Some(vec![])` = recorded as none.
    pub tool_calls: Option<Vec<String>>,
    /// Whether the run's outcome matched what the case expected
    /// (beyond which skill triggered). `None` = not recorded.
    pub outcome_matches_expected: Option<bool>,
    pub lang: Option<String>,
    pub note: Option<String>,
}

/// Parse the pipefit-host-run/1 YAML subset. Same stance as the
/// cases parser: unknown/duplicate keys and missing required
/// fields are errors, nothing is guessed — a half-filled record
/// must not enter the deviation data as if it were measured.
///
/// ```yaml
/// format: pipefit-host-run/1
/// runs:
///   - case: csv-zh
///     host: claude-code
///     host_version: "2.x.y"
///     model: "<model id as shown by the host>"
///     date: 2026-12-29
///     prompt: "帮我检查这个 CSV"   # optional, verbatim as sent
///     expect_skill: csv-review   # optional, expectation at run time
///     actual_skill: csv-review   # none|null|~ = nothing triggered
///     tool_calls: [Read, Bash]   # optional, [] = none called
///     outcome_matches_expected: true  # optional
///     model_version: "<build>"   # optional, if shown separately
///     lang: zh                   # optional
///     note: "fresh session, skills installed from ./skills"
/// ```
///
/// The same records may be imported as JSON
/// (`{"format":"pipefit-host-run/1","runs":[{...}]}` or a bare
/// array of record objects; `tool_calls` is then a string array,
/// `actual_skill`/`expect_skill` may be `null`, and
/// `outcome_matches_expected` a boolean). Both encodings go
/// through the same field validation — JSON is not a back door
/// around the required-field checks.
pub fn parse_host_runs(text: &str) -> Result<Vec<HostRun>, String> {
    let trimmed = text.trim_start();
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        return parse_host_runs_json(text);
    }
    let mut runs: Vec<HostRun> = Vec::new();
    let mut current: Option<Vec<(String, String, usize)>> = None;

    let finish = |current: &mut Option<Vec<(String, String, usize)>>,
                  runs: &mut Vec<HostRun>|
     -> Result<(), String> {
        if let Some(fields) = current.take() {
            runs.push(host_run_from_fields(fields, runs.len() + 1)?);
        }
        Ok(())
    };

    for (idx, raw) in text.lines().enumerate() {
        let lineno = idx + 1;
        let line = raw.trim_end();
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if line.contains('\t') {
            return Err(format!("line {lineno}: tabs are not supported, use spaces"));
        }
        let indent = line.len() - line.trim_start().len();
        if let Some(rest) = trimmed.strip_prefix("- ") {
            finish(&mut current, &mut runs)?;
            current = Some(Vec::new());
            if !rest.trim().is_empty() {
                push_field(&mut current, rest, lineno)?;
            }
            continue;
        }
        if trimmed == "-" {
            finish(&mut current, &mut runs)?;
            current = Some(Vec::new());
            continue;
        }
        if indent == 0 && current.is_none() {
            let (key, value) = split_kv(trimmed, lineno)?;
            match key.as_str() {
                "runs" => {
                    if !value.is_empty() {
                        return Err(format!("line {lineno}: `runs:` takes no inline value"));
                    }
                }
                "format" => {
                    if value != HOST_RUN_FORMAT {
                        return Err(format!(
                            "line {lineno}: unknown format `{value}` (expected {HOST_RUN_FORMAT})"
                        ));
                    }
                }
                "version" => {
                    if value != "1" {
                        return Err(format!(
                            "line {lineno}: unsupported host-run version `{value}` (expected 1)"
                        ));
                    }
                }
                other => {
                    return Err(format!(
                        "line {lineno}: unknown top-level key `{other}` (format|version|runs)"
                    ));
                }
            }
            continue;
        }
        if current.is_none() {
            return Err(format!(
                "line {lineno}: expected a `- case: ...` host-run item"
            ));
        }
        push_field(&mut current, trimmed, lineno)?;
    }
    finish(&mut current, &mut runs)?;
    if runs.is_empty() {
        return Err(
            "no host runs found (expected at least one `- case: ...` item with a real observed result)"
                .into(),
        );
    }
    Ok(runs)
}

/// Strict `YYYY-MM-DD` shape *and* a date that exists: a record
/// dated 2026-13-45 or 2026-02-30 was not observed on any day,
/// so it must not enter the deviation data as measured.
fn valid_calendar_date(value: &str) -> bool {
    let b = value.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    if !b
        .iter()
        .enumerate()
        .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
    {
        return false;
    }
    let num = |range: std::ops::Range<usize>| -> Option<u32> { value[range].parse().ok() };
    let (Some(year), Some(month), Some(day)) = (num(0..4), num(5..7), num(8..10)) else {
        return false;
    };
    if !(1..=12).contains(&month) || day == 0 {
        return false;
    }
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days_in_month = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        _ => 28,
    };
    day <= days_in_month
}

/// Parse an inline list scalar: `[Read, Bash]`, `Read, Bash`, or
/// `none`/`[]` for an explicitly empty list.
fn parse_inline_list(value: &str) -> Vec<String> {
    let v = value.trim().trim_matches(|c| c == '[' || c == ']');
    if v.is_empty() || matches!(v, "none" | "null" | "~") {
        return Vec::new();
    }
    v.split(',')
        .map(|s| s.trim().trim_matches('"').trim_matches('\'').to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

fn host_run_from_fields(fields: Vec<(String, String, usize)>, n: usize) -> Result<HostRun, String> {
    let mut case_id = None;
    let mut host = None;
    let mut host_version = None;
    let mut model = None;
    let mut model_version = None;
    let mut date = None;
    let mut prompt = None;
    let mut expect_skill: Option<Option<String>> = None;
    let mut actual: Option<Option<String>> = None;
    let mut tool_calls: Option<Vec<String>> = None;
    let mut outcome_matches_expected: Option<bool> = None;
    let mut lang = None;
    let mut note = None;
    for (key, value, lineno) in fields {
        match key.as_str() {
            "case" => case_id = Some(value),
            "host" => {
                let h = value.to_ascii_lowercase();
                if !matches!(h.as_str(), "claude-code" | "claude" | "codex") {
                    return Err(format!(
                        "line {lineno}: unknown host `{value}` (claude-code|codex; a real run is one host, never `both`)"
                    ));
                }
                host = Some(if h == "claude" {
                    "claude-code".into()
                } else {
                    h
                });
            }
            "host_version" => host_version = Some(value),
            "model" => model = Some(value),
            "date" => {
                if !valid_calendar_date(&value) {
                    return Err(format!(
                        "line {lineno}: date must be a real YYYY-MM-DD calendar date, got `{value}`"
                    ));
                }
                date = Some(value);
            }
            "actual_skill" => actual = Some(parse_skill_ref(&value, "actual_skill", lineno)?),
            "model_version" => model_version = Some(value).filter(|s| !s.trim().is_empty()),
            "prompt" => {
                if value.trim().is_empty() {
                    return Err(format!(
                        "line {lineno}: `prompt` is empty (record the prompt verbatim, or omit the field)"
                    ));
                }
                prompt = Some(value);
            }
            "expect_skill" => expect_skill = Some(parse_skill_ref(&value, "expect_skill", lineno)?),
            "tool_calls" => tool_calls = Some(parse_inline_list(&value)),
            "outcome_matches_expected" => {
                outcome_matches_expected = Some(match value.to_ascii_lowercase().as_str() {
                    "true" | "yes" => true,
                    "false" | "no" => false,
                    _ => {
                        return Err(format!(
                            "line {lineno}: `outcome_matches_expected` must be true or false, got `{value}`"
                        ))
                    }
                });
            }
            "lang" => lang = Some(value).filter(|s| !s.trim().is_empty()),
            "note" => note = Some(value).filter(|s| !s.trim().is_empty()),
            other => {
                return Err(format!(
                    "line {lineno}: unknown host-run key `{other}` (case|host|host_version|model|model_version|date|prompt|expect_skill|actual_skill|tool_calls|outcome_matches_expected|lang|note)"
                ));
            }
        }
    }
    let required = |v: Option<String>, key: &str| -> Result<String, String> {
        v.filter(|s| !s.trim().is_empty())
            .ok_or_else(|| format!("host run {n}: missing or empty `{key}`"))
    };
    Ok(HostRun {
        case_id: required(case_id, "case")?,
        host: required(host, "host")?,
        host_version: required(host_version, "host_version")?,
        model: required(model, "model")?,
        date: required(date, "date")?,
        actual: actual.ok_or_else(|| {
            format!(
                "host run {n}: missing `actual_skill` (the skill that really triggered, or `none`)"
            )
        })?,
        model_version,
        prompt,
        expect_skill,
        tool_calls,
        outcome_matches_expected,
        lang,
        note,
    })
}

/// JSON encoding of the same records. Converted to the field list
/// the YAML path validates, so both encodings enforce identical
/// rules (required fields, real dates, one host per run).
fn parse_host_runs_json(text: &str) -> Result<Vec<HostRun>, String> {
    let value = crate::json::parse(text).map_err(|e| format!("host-run JSON: {e}"))?;
    let items: &[crate::json::Json] = match &value {
        crate::json::Json::Arr(a) => a,
        crate::json::Json::Obj(_) => {
            if let Some(f) = value.get("format") {
                if f.as_str() != Some(HOST_RUN_FORMAT) {
                    return Err(format!(
                        "unknown host-run format (expected {HOST_RUN_FORMAT})"
                    ));
                }
            }
            for (k, _) in match &value {
                crate::json::Json::Obj(pairs) => pairs,
                _ => unreachable!(),
            } {
                if !matches!(k.as_str(), "format" | "version" | "runs") {
                    return Err(format!(
                        "unknown top-level host-run key `{k}` (format|version|runs)"
                    ));
                }
            }
            value
                .get("runs")
                .and_then(|r| r.as_arr())
                .ok_or("host-run JSON object needs a `runs` array")?
        }
        _ => return Err("host-run JSON must be an object with `runs` or a bare array".into()),
    };
    if items.is_empty() {
        return Err(
            "no host runs found (expected at least one record with a real observed result)".into(),
        );
    }
    let mut runs = Vec::new();
    for (idx, item) in items.iter().enumerate() {
        let n = idx + 1;
        let crate::json::Json::Obj(pairs) = item else {
            return Err(format!("host run {n}: each record must be a JSON object"));
        };
        let mut fields: Vec<(String, String, usize)> = Vec::new();
        for (key, v) in pairs {
            if fields.iter().any(|(k, _, _)| k == key) {
                return Err(format!("host run {n}: duplicate key `{key}`"));
            }
            let scalar = match (key.as_str(), v) {
                (_, crate::json::Json::Str(s)) => s.clone(),
                ("actual_skill" | "expect_skill", crate::json::Json::Null) => "none".into(),
                ("outcome_matches_expected", crate::json::Json::Bool(b)) => b.to_string(),
                ("tool_calls", crate::json::Json::Arr(a)) => {
                    let mut names = Vec::new();
                    for t in a {
                        names.push(
                            t.as_str()
                                .ok_or_else(|| {
                                    format!("host run {n}: `tool_calls` must be strings")
                                })?
                                .to_string(),
                        );
                    }
                    format!("[{}]", names.join(", "))
                }
                _ => {
                    return Err(format!(
                        "host run {n}: `{key}` has the wrong JSON type (strings; null only for actual_skill/expect_skill; boolean only for outcome_matches_expected; string array only for tool_calls)"
                    ))
                }
            };
            fields.push((key.clone(), scalar, n));
        }
        runs.push(host_run_from_fields(fields, n)?);
    }
    Ok(runs)
}

/// Render a fill-in host-run skeleton from the cases (`skill test
/// --record <file>`): one entry per (case, host) with the prompt
/// and expectation prefilled from the case file and every
/// observation field left as a placeholder that the parser
/// rejects (empty required fields, a non-date `date`). A template
/// that parsed as-is would be fake measured data, so this one
/// cannot: it only becomes a record after a human runs the case
/// in a real host and fills in what actually happened.
pub fn render_host_run_template(cases: &[Case], hosts: &[&str]) -> String {
    let mut s = String::new();
    s.push_str("# pipefit-host-run/1 记录骨架 / record skeleton — 这是模板，不是数据。\n");
    s.push_str("# This is a template, not data: pipefit did not run any host.\n");
    s.push_str("# 把 skill 装进真实宿主、开新会话、原样发送 prompt 后，逐条填入\n");
    s.push_str("# 宿主版本/模型/日期/实际触发；未填的占位会被解析器拒绝。\n");
    s.push_str("# Fill each entry after a real run; placeholders fail parsing\n");
    s.push_str("# on purpose, so an unfilled template can never pose as measured.\n");
    s.push_str(&format!("format: {HOST_RUN_FORMAT}\n"));
    s.push_str("runs:\n");
    for case in cases {
        let case_hosts: Vec<&str> = match case.host.as_deref() {
            Some("claude-code") => vec!["claude-code"],
            Some("codex") => vec!["codex"],
            _ => hosts.to_vec(),
        };
        for host in case_hosts {
            s.push_str(&format!("  - case: {}\n", lock_scalar(&case.id)));
            s.push_str(&format!("    host: {host}\n"));
            s.push_str("    host_version: \"\"  # 填宿主 --version 输出 / fill host --version\n");
            s.push_str("    model: \"\"  # 填会话显示的模型标识 / fill model id shown\n");
            s.push_str("    # model_version: \"\"  # 可选：宿主单独显示的模型版本\n");
            s.push_str("    date: \"\"  # 填观测日期 YYYY-MM-DD / fill observation date\n");
            s.push_str(&format!("    prompt: {}\n", lock_scalar(&case.prompt)));
            s.push_str(&format!(
                "    expect_skill: {}\n",
                case.expect.as_deref().unwrap_or("none")
            ));
            s.push_str("    actual_skill: \"\"  # 填实际触发的 skill，没触发填 none\n");
            s.push_str("    # tool_calls: []  # 可选：实际调用的工具，如 [Read, Bash]\n");
            s.push_str("    # outcome_matches_expected: true  # 可选：结果是否符合预期\n");
            if let Some(lang) = &case.lang {
                s.push_str(&format!("    lang: {}\n", lock_scalar(lang)));
            }
            s.push_str("    # note: \"\"  # 可选：安装方式/会话条件\n");
        }
    }
    s
}

/// How one simulated prediction deviates from one real host
/// observation. Deviation is sim-vs-host; whether the host did
/// the *expected* thing is tracked separately (`host_pass`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deviation {
    /// Simulation predicted exactly what the host did.
    Agree,
    /// Simulation predicted a trigger; the host triggered nothing.
    SimOverpredict,
    /// Simulation predicted nothing; the host triggered a skill.
    SimUnderpredict,
    /// Both triggered, but different skills.
    WrongSkill,
}

impl Deviation {
    pub fn label(self) -> &'static str {
        match self {
            Deviation::Agree => "agree",
            Deviation::SimOverpredict => "sim-overpredict",
            Deviation::SimUnderpredict => "sim-underpredict",
            Deviation::WrongSkill => "wrong-skill",
        }
    }
}

pub fn classify_deviation(predicted: &Option<String>, actual: &Option<String>) -> Deviation {
    match (predicted, actual) {
        (None, None) => Deviation::Agree,
        (Some(p), Some(a)) if p == a => Deviation::Agree,
        (Some(_), None) => Deviation::SimOverpredict,
        (None, Some(_)) => Deviation::SimUnderpredict,
        (Some(_), Some(_)) => Deviation::WrongSkill,
    }
}

#[derive(Debug, Clone)]
pub struct DeviationRow {
    pub run: HostRun,
    pub expect: Option<String>,
    pub predicted: Option<String>,
    pub deviation: Deviation,
    /// The host did what the case expected (independent of sim).
    pub host_pass: bool,
    /// Recorded prompt vs case prompt; `None` = not recorded.
    /// `Some(false)` means the run sent a different prompt than
    /// the case defines — the deviation row is still reported,
    /// but it is not evidence about this case as written.
    pub prompt_matches: Option<bool>,
    /// Recorded expectation vs case expectation; `None` = not
    /// recorded.
    pub expect_matches: Option<bool>,
}

/// Join host-run records onto simulated results by (case id,
/// host). Records with no matching simulated result are returned
/// as unmatched — reported, never silently dropped, so an
/// accumulation file can hold cases outside the current run.
pub fn compare_host_runs(
    results: &[CaseResult],
    runs: &[HostRun],
) -> (Vec<DeviationRow>, Vec<HostRun>) {
    let mut rows = Vec::new();
    let mut unmatched = Vec::new();
    for run in runs {
        match results
            .iter()
            .find(|r| r.id == run.case_id && r.host == run.host)
        {
            Some(r) => rows.push(DeviationRow {
                deviation: classify_deviation(&r.predicted, &run.actual),
                host_pass: run.actual == r.expect,
                prompt_matches: run.prompt.as_ref().map(|p| p == &r.prompt),
                expect_matches: run.expect_skill.as_ref().map(|e| e == &r.expect),
                expect: r.expect.clone(),
                predicted: r.predicted.clone(),
                run: run.clone(),
            }),
            None => unmatched.push(run.clone()),
        }
    }
    (rows, unmatched)
}

// ---------------------------------------------------------------- lock

#[derive(Debug, Clone, PartialEq)]
pub struct LockFile {
    pub path: String,
    pub sha256: String,
    pub bytes: u64,
}

/// A remote resource the skill depends on, pinned by hash. The
/// hash is a declaration recorded at lock time; pipefit never
/// fetches the URL to verify it (no network, ever) — `--check`
/// validates the pin's shape and reports drift against a
/// re-declared value, it does not claim the remote still matches.
#[derive(Debug, Clone, PartialEq)]
pub struct RemoteResource {
    pub url: String,
    pub sha256: String,
}

/// Where the locked skill came from. Every field is optional and
/// old locks without any of them parse unchanged. `repository` /
/// `commit` / `skill_path` are auto-detected read-only from the
/// enclosing git checkout when locking (`.git` is parsed, `git`
/// is never executed, and URL userinfo is stripped so a token in
/// a remote URL can never leak into a committed lock). `version`
/// comes from the SKILL.md frontmatter when present.
/// `dependencies` / `network` / `remote_resources` are author
/// declarations: hand-edit them into the lock once and re-locking
/// preserves them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LockSource {
    pub repository: Option<String>,
    pub commit: Option<String>,
    /// Skill folder relative to the repository root (`.` = root).
    pub skill_path: Option<String>,
    pub version: Option<String>,
    pub dependencies: Vec<String>,
    /// `none` | `optional` | `required` — declared network need.
    pub network: Option<String>,
    pub remote_resources: Vec<RemoteResource>,
}

#[derive(Debug, Clone)]
pub struct Lock {
    pub name: String,
    pub allowed_tools: Vec<String>,
    pub files: Vec<LockFile>,
    pub source: LockSource,
}

/// Hash every regular file under `dir` (sorted, `.git/` and the
/// lock file itself excluded). Symlinks are an error, never
/// followed — same stance as validate/pack.
pub fn hash_skill_files(dir: &Path) -> Result<Vec<LockFile>, String> {
    let mut out = Vec::new();
    walk(dir, dir, &mut out)?;
    out.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(out)
}

fn walk(root: &Path, dir: &Path, out: &mut Vec<LockFile>) -> Result<(), String> {
    let entries =
        std::fs::read_dir(dir).map_err(|e| format!("cannot read {}: {e}", dir.display()))?;
    let mut paths: Vec<PathBuf> = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| format!("cannot read {}: {e}", dir.display()))?;
        paths.push(entry.path());
    }
    paths.sort();
    for path in paths {
        let meta = std::fs::symlink_metadata(&path)
            .map_err(|e| format!("cannot stat {}: {e}", path.display()))?;
        let rel = path
            .strip_prefix(root)
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .unwrap_or_else(|_| path.display().to_string());
        if meta.file_type().is_symlink() {
            return Err(format!(
                "symlink in skill folder: {rel} (refusing to follow)"
            ));
        }
        if meta.is_dir() {
            if rel != ".git" {
                walk(root, &path, out)?;
            }
        } else if meta.is_file() {
            if rel == LOCK_NAME {
                continue;
            }
            let bytes =
                std::fs::read(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
            out.push(LockFile {
                path: rel,
                sha256: sha256_hex(&bytes),
                bytes: bytes.len() as u64,
            });
        }
    }
    Ok(())
}

/// Render one lock scalar so `parse_lock` reads back the exact
/// string. Plain form is kept when it round-trips unchanged (old
/// locks stay byte-identical); anything YAML would reinterpret —
/// ` #` comment tails, leading quotes/`#`, surrounding spaces,
/// control characters such as a newline in a filename — is
/// double-quoted with escapes `decode_yaml_scalar` reverses.
/// Without this, a file named `notes #1.md` locked as path
/// `notes` and the freshly written lock failed its own `--check`.
fn lock_scalar(s: &str) -> String {
    let plain_ok = !s.is_empty()
        && crate::skill::decode_yaml_scalar(s) == s
        && !s.chars().any(|c| c.is_control());
    if plain_ok {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c if c.is_control() => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Render a deterministic skill.lock (no timestamps: same folder +
/// same options = byte-identical lock, so CI diffs mean drift).
pub fn render_lock(
    info: &SkillInfo,
    files: &[LockFile],
    pipefit_version: &str,
    cases_sha256: Option<&str>,
    last_test: Option<&str>,
    source: &LockSource,
) -> String {
    let mut s = String::new();
    s.push_str("# skill.lock — generated by `pipefit skill lock`; verify with `pipefit skill lock --check <dir>`.\n");
    s.push_str(
        "# Hashes pin the shipped files; a diff here means the skill changed after locking.\n",
    );
    s.push_str(&format!("format: {LOCK_FORMAT}\n"));
    s.push_str(&format!("name: {}\n", lock_scalar(&info.name)));
    s.push_str(&format!("pipefit: {pipefit_version}\n"));
    s.push_str(&format!(
        "rules: skill-lint/1 + listing ({}) + sim {SIM_VERSION}\n",
        describe::RULES_VERSION
    ));
    s.push_str("platforms: [claude-code, codex]\n");
    s.push_str(&format!(
        "allowed-tools: [{}]\n",
        info.allowed_tools.join(", ")
    ));
    if let Some(h) = cases_sha256 {
        s.push_str(&format!("cases-sha256: {h}\n"));
    }
    if let Some(t) = last_test {
        s.push_str(&format!("last-test: \"{}\"\n", t.replace('"', "'")));
    }
    // Source pinning: only present fields are written, so a lock
    // with no source information stays byte-identical to old locks.
    if let Some(v) = &source.repository {
        s.push_str(&format!("source-repository: {}\n", lock_scalar(v)));
    }
    if let Some(v) = &source.commit {
        s.push_str(&format!("source-commit: {}\n", lock_scalar(v)));
    }
    if let Some(v) = &source.skill_path {
        s.push_str(&format!("source-skill-path: {}\n", lock_scalar(v)));
    }
    if let Some(v) = &source.version {
        s.push_str(&format!("source-version: {}\n", lock_scalar(v)));
    }
    if !source.dependencies.is_empty() {
        s.push_str(&format!(
            "dependencies: [{}]\n",
            source
                .dependencies
                .iter()
                .map(|d| lock_scalar(d))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    if let Some(v) = &source.network {
        s.push_str(&format!("network: {}\n", lock_scalar(v)));
    }
    if !source.remote_resources.is_empty() {
        s.push_str("remote-resources:\n");
        for r in &source.remote_resources {
            s.push_str(&format!(
                "  - url: {}\n    sha256: {}\n",
                lock_scalar(&r.url),
                r.sha256
            ));
        }
    }
    s.push_str("files:\n");
    for f in files {
        s.push_str(&format!(
            "  - path: {}\n    sha256: {}\n    bytes: {}\n",
            lock_scalar(&f.path),
            f.sha256,
            f.bytes
        ));
    }
    s
}

pub fn parse_lock(text: &str) -> Result<Lock, String> {
    let mut name = String::new();
    let mut allowed_tools = Vec::new();
    let mut files: Vec<LockFile> = Vec::new();
    let mut source = LockSource::default();
    // (path, sha256, bytes); sha/bytes start unset so a truncated
    // entry is an error, not a silent empty hash / zero size.
    let mut current: Option<(String, Option<String>, Option<u64>)> = None;
    // (url, sha256) for a remote-resources entry, same discipline.
    let mut current_remote: Option<(String, Option<String>)> = None;
    #[derive(PartialEq)]
    enum Section {
        Top,
        Remote,
        Files,
    }
    let mut section = Section::Top;
    let mut format_ok = false;

    fn finish_remote(
        current: &mut Option<(String, Option<String>)>,
        out: &mut Vec<RemoteResource>,
    ) -> Result<(), String> {
        if let Some((url, h)) = current.take() {
            let sha256 =
                h.ok_or_else(|| format!("remote resource `{url}` is missing its sha256"))?;
            if sha256.len() != 64 || !sha256.bytes().all(|c| c.is_ascii_hexdigit()) {
                return Err(format!(
                    "remote resource `{url}` has a malformed sha256 (expected 64 hex chars)"
                ));
            }
            if out.iter().any(|r| r.url == url) {
                return Err(format!("duplicate remote resource `{url}` in lock"));
            }
            out.push(RemoteResource { url, sha256 });
        }
        Ok(())
    }

    fn finish_entry(
        current: &mut Option<(String, Option<String>, Option<u64>)>,
        files: &mut Vec<LockFile>,
    ) -> Result<(), String> {
        if let Some((p, h, b)) = current.take() {
            let sha256 = h.ok_or_else(|| format!("file entry `{p}` is missing its sha256"))?;
            if sha256.len() != 64 || !sha256.bytes().all(|c| c.is_ascii_hexdigit()) {
                return Err(format!(
                    "file entry `{p}` has a malformed sha256 (expected 64 hex chars)"
                ));
            }
            let bytes = b.ok_or_else(|| format!("file entry `{p}` is missing its bytes"))?;
            if files.iter().any(|f| f.path == p) {
                return Err(format!("duplicate file entry `{p}` in lock"));
            }
            files.push(LockFile {
                path: p,
                sha256,
                bytes,
            });
        }
        Ok(())
    }
    for (idx, raw) in text.lines().enumerate() {
        let lineno = idx + 1;
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("- ") {
            let (k, v) = split_kv(rest, lineno)?;
            match section {
                Section::Files => {
                    finish_entry(&mut current, &mut files)?;
                    if k != "path" {
                        return Err(format!("line {lineno}: file entry must start with `path:`"));
                    }
                    if v.is_empty() {
                        return Err(format!("line {lineno}: file entry has an empty `path:`"));
                    }
                    current = Some((v, None, None));
                }
                Section::Remote => {
                    finish_remote(&mut current_remote, &mut source.remote_resources)?;
                    if k != "url" {
                        return Err(format!(
                            "line {lineno}: remote resource entry must start with `url:`"
                        ));
                    }
                    if v.is_empty() {
                        return Err(format!(
                            "line {lineno}: remote resource entry has an empty `url:`"
                        ));
                    }
                    current_remote = Some((v, None));
                }
                Section::Top => {
                    return Err(format!(
                        "line {lineno}: list entry before `remote-resources:`/`files:`"
                    ));
                }
            }
            continue;
        }
        let (key, value) = split_kv(trimmed, lineno)?;
        match key.as_str() {
            "format" => {
                if value != LOCK_FORMAT {
                    return Err(format!(
                        "line {lineno}: unknown lock format `{value}` (expected {LOCK_FORMAT})"
                    ));
                }
                format_ok = true;
            }
            "name" => name = value,
            "allowed-tools" => {
                let v = value.trim_matches(|c| c == '[' || c == ']');
                allowed_tools = v
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
            }
            "files" => {
                finish_remote(&mut current_remote, &mut source.remote_resources)?;
                section = Section::Files;
            }
            "remote-resources" => {
                if section == Section::Files {
                    return Err(format!(
                        "line {lineno}: `remote-resources:` must come before `files:`"
                    ));
                }
                section = Section::Remote;
            }
            "source-repository" | "source-commit" | "source-skill-path" | "source-version"
            | "network" => {
                if value.trim().is_empty() {
                    return Err(format!("line {lineno}: `{key}:` is empty"));
                }
                let slot = match key.as_str() {
                    "source-repository" => &mut source.repository,
                    "source-commit" => &mut source.commit,
                    "source-skill-path" => &mut source.skill_path,
                    "source-version" => &mut source.version,
                    _ => &mut source.network,
                };
                if slot.is_some() {
                    return Err(format!("line {lineno}: duplicate `{key}:` in lock"));
                }
                if key == "source-commit"
                    && !((7..=64).contains(&value.len())
                        && value.bytes().all(|c| c.is_ascii_hexdigit()))
                {
                    return Err(format!(
                        "line {lineno}: `source-commit` must be a hex commit SHA (7-64 chars), got `{value}`"
                    ));
                }
                if key == "network" && !matches!(value.as_str(), "none" | "optional" | "required") {
                    return Err(format!(
                        "line {lineno}: `network` must be none|optional|required, got `{value}`"
                    ));
                }
                *slot = Some(value);
            }
            "dependencies" => {
                if !source.dependencies.is_empty() {
                    return Err(format!("line {lineno}: duplicate `dependencies:` in lock"));
                }
                source.dependencies = parse_inline_list(&value);
            }
            "sha256" if section == Section::Remote => match &mut current_remote {
                Some(c) if c.1.is_none() => c.1 = Some(value),
                Some(_) => {
                    return Err(format!(
                        "line {lineno}: duplicate `sha256:` in one remote resource entry"
                    ))
                }
                None => {
                    return Err(format!(
                        "line {lineno}: `sha256:` outside a remote resource entry"
                    ))
                }
            },
            "sha256" => match &mut current {
                Some(c) if c.1.is_none() => c.1 = Some(value),
                Some(_) => {
                    return Err(format!(
                        "line {lineno}: duplicate `sha256:` in one file entry"
                    ))
                }
                None => return Err(format!("line {lineno}: `sha256:` outside a file entry")),
            },
            "bytes" => match &mut current {
                Some(c) if c.2.is_none() => {
                    c.2 = Some(
                        value
                            .parse()
                            .map_err(|_| format!("line {lineno}: bad bytes value `{value}`"))?,
                    )
                }
                Some(_) => {
                    return Err(format!(
                        "line {lineno}: duplicate `bytes:` in one file entry"
                    ))
                }
                None => return Err(format!("line {lineno}: `bytes:` outside a file entry")),
            },
            // Informational fields are accepted and ignored on check:
            // pipefit/rules/platforms/cases-sha256/last-test.
            "pipefit" | "rules" | "platforms" | "cases-sha256" | "last-test" => {}
            other => return Err(format!("line {lineno}: unknown lock key `{other}`")),
        }
    }
    finish_entry(&mut current, &mut files)?;
    finish_remote(&mut current_remote, &mut source.remote_resources)?;
    if !format_ok {
        return Err(format!("missing `format: {LOCK_FORMAT}`"));
    }
    if name.is_empty() {
        return Err("missing `name:` in lock".into());
    }
    Ok(Lock {
        name,
        allowed_tools,
        files,
        source,
    })
}

/// Compare a parsed lock against the folder as it is now, plus
/// the currently detected source (when the folder is in a git
/// checkout / declares a version). Source drift is only reported
/// for fields detectable *now*: checking an extracted copy with
/// no `.git` cannot verify the pinned commit, and claiming drift
/// there would be a false failure — the pin stays recorded for
/// the checkout that can verify it. Declared fields
/// (dependencies/network/remote hashes) have no local truth to
/// compare against; they are shape-validated at parse time and
/// never fetched.
/// Returns human-readable drift lines; empty = no drift.
pub fn check_lock(
    lock: &Lock,
    dir: &Path,
    current_source: Option<&LockSource>,
) -> Result<Vec<String>, String> {
    let now = hash_skill_files(dir)?;
    let mut drift = Vec::new();
    for locked in &lock.files {
        match now.iter().find(|f| f.path == locked.path) {
            None => drift.push(format!("missing: {}", locked.path)),
            Some(f)
                if !f.sha256.eq_ignore_ascii_case(&locked.sha256) || f.bytes != locked.bytes =>
            {
                drift.push(format!("changed: {}", locked.path))
            }
            _ => {}
        }
    }
    for f in &now {
        if !lock.files.iter().any(|l| l.path == f.path) {
            drift.push(format!("added: {}", f.path));
        }
    }
    if let Some(cur) = current_source {
        let pinned = &lock.source;
        fn field(drift: &mut Vec<String>, label: &str, old: &Option<String>, new: &Option<String>) {
            if let (Some(o), Some(n)) = (old, new) {
                if o != n {
                    drift.push(format!("changed: {label} {o} -> {n}"));
                }
            }
        }
        field(
            &mut drift,
            "source-repository",
            &pinned.repository,
            &cur.repository,
        );
        // Commit is provenance, not content: a lock committed to
        // its own repo can never contain the commit that adds it,
        // so HEAD moving alone must not fail the check (the file
        // hashes are what pin content). Reported as a note.
        if let (Some(o), Some(n)) = (&pinned.commit, &cur.commit) {
            if o != n {
                drift.push(format!(
                    "note: source-commit {o} -> {n} (provenance moved; content is pinned by file hashes)"
                ));
            }
        }
        field(
            &mut drift,
            "source-skill-path",
            &pinned.skill_path,
            &cur.skill_path,
        );
        field(&mut drift, "source-version", &pinned.version, &cur.version);
    }
    drift.sort();
    Ok(drift)
}

/// Strip userinfo from a repository URL so credentials embedded
/// in a git remote (`https://user:token@host/...`) can never be
/// written into a committed lock. SCP-style `git@host:path` has
/// no secret and is kept as-is.
fn scrub_repo_url(url: &str) -> String {
    if let Some((scheme, rest)) = url.split_once("://") {
        if let Some((_, host_path)) = rest.rsplit_once('@') {
            return format!("{scheme}://{host_path}");
        }
    }
    url.to_string()
}

/// Read-only source detection: walk up from `dir` to the enclosing
/// git checkout and parse `.git` directly (HEAD, refs,
/// packed-refs, config origin URL). `git` is never executed and
/// nothing is written. Any missing piece simply stays `None` —
/// detection failure must never block locking. `version` is the
/// SKILL.md frontmatter version, passed in by the caller.
pub fn detect_source(dir: &Path, version: Option<&str>) -> LockSource {
    let mut source = LockSource {
        version: version.map(|v| v.to_string()),
        ..LockSource::default()
    };
    let Ok(abs) = std::fs::canonicalize(dir) else {
        return source;
    };
    let mut cur: &Path = &abs;
    let (root, git_dir) = loop {
        let dot = cur.join(".git");
        if dot.is_dir() {
            break (cur.to_path_buf(), dot);
        }
        if dot.is_file() {
            // Worktree/submodule: `.git` file points at the real dir.
            if let Ok(text) = std::fs::read_to_string(&dot) {
                if let Some(p) = text.trim().strip_prefix("gitdir:") {
                    let p = Path::new(p.trim());
                    let resolved = if p.is_absolute() {
                        p.to_path_buf()
                    } else {
                        cur.join(p)
                    };
                    break (cur.to_path_buf(), resolved);
                }
            }
        }
        match cur.parent() {
            Some(parent) => cur = parent,
            None => return source,
        }
    };
    source.skill_path = Some(
        abs.strip_prefix(&root)
            .map(|p| {
                let s = p.to_string_lossy().replace('\\', "/");
                if s.is_empty() {
                    ".".to_string()
                } else {
                    s
                }
            })
            .unwrap_or_else(|_| ".".into()),
    );
    // HEAD: detached SHA, or `ref: refs/heads/<branch>`.
    if let Ok(head) = std::fs::read_to_string(git_dir.join("HEAD")) {
        let head = head.trim();
        if let Some(refname) = head.strip_prefix("ref:") {
            let refname = refname.trim();
            // commondir (worktrees) holds the shared refs/config.
            let common = std::fs::read_to_string(git_dir.join("commondir"))
                .map(|t| {
                    let p = Path::new(t.trim());
                    if p.is_absolute() {
                        p.to_path_buf()
                    } else {
                        git_dir.join(p)
                    }
                })
                .unwrap_or_else(|_| git_dir.clone());
            let loose = std::fs::read_to_string(common.join(refname))
                .ok()
                .map(|t| t.trim().to_string())
                .filter(|t| !t.is_empty());
            let packed = loose.or_else(|| {
                std::fs::read_to_string(common.join("packed-refs"))
                    .ok()
                    .and_then(|text| {
                        text.lines().find_map(|line| {
                            let (sha, name) = line.split_once(' ')?;
                            (name.trim() == refname).then(|| sha.trim().to_string())
                        })
                    })
            });
            source.commit = packed.filter(|sha| {
                (7..=64).contains(&sha.len()) && sha.bytes().all(|c| c.is_ascii_hexdigit())
            });
            source.repository = read_origin_url(&common);
        } else if (7..=64).contains(&head.len()) && head.bytes().all(|c| c.is_ascii_hexdigit()) {
            source.commit = Some(head.to_string());
            source.repository = read_origin_url(&git_dir);
        }
    }
    source
}

/// `remote "origin"` URL from a git config file, userinfo stripped.
fn read_origin_url(git_dir: &Path) -> Option<String> {
    let text = std::fs::read_to_string(git_dir.join("config")).ok()?;
    let mut in_origin = false;
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            in_origin = t == "[remote \"origin\"]";
            continue;
        }
        if in_origin {
            if let Some(rest) = t.strip_prefix("url") {
                if let Some((_, v)) = rest.split_once('=') {
                    let v = v.trim();
                    if !v.is_empty() {
                        return Some(scrub_repo_url(v));
                    }
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_cases_full_and_bare() {
        let cases = parse_cases(
            "format: pipefit-skill-tests/1\nversion: 1\ncases:\n  - prompt: \"帮我检查这个 CSV\"\n    expect_skill: csv-review\n    lang: zh\n  - id: none-1\n    prompt: 明天天气怎么样\n    expect_skill: none\n",
        )
        .expect("parse");
        assert_eq!(cases.len(), 2);
        assert_eq!(cases[0].id, "case-1");
        assert_eq!(cases[0].expect.as_deref(), Some("csv-review"));
        assert_eq!(cases[1].expect, None);
        let bare = parse_cases("- prompt: compress this image\n  expect_skill: image-compress\n")
            .expect("bare");
        assert_eq!(bare[0].expect.as_deref(), Some("image-compress"));
    }

    #[test]
    fn parse_cases_rejects_unknown_and_missing() {
        assert!(parse_cases("- prompt: x\n  expect_skill: y\n  bogus: z\n").is_err());
        assert!(parse_cases("- expect_skill: y\n").is_err());
        assert!(parse_cases("- prompt: x\n").is_err());
        assert!(parse_cases("version: 2\ncases:\n  - prompt: x\n    expect_skill: y\n").is_err());
        assert!(parse_cases("").is_err());
    }

    fn info(name: &str, desc: &str) -> SkillInfo {
        SkillInfo {
            name: name.into(),
            dir: PathBuf::from(name),
            describe: describe::parse_skill_md(
                &format!("---\nname: {name}\ndescription: {desc}\n---\nbody\n"),
                name,
                Path::new("SKILL.md"),
                "test",
            ),
            allowed_tools: vec![],
            version: None,
        }
    }

    #[test]
    fn trigger_simulation_picks_matching_skill_both_hosts() {
        let skills = vec![
            info(
                "csv-review",
                "检查 CSV 表格数据质量。当用户想检查 CSV、清洗表格、找重复行时使用。",
            ),
            info(
                "image-compress",
                "压缩图片到指定大小。当用户想压缩图片、减小图片体积时使用。",
            ),
        ];
        let cases = parse_cases(
            "- prompt: 帮我检查这个 CSV 表格\n  expect_skill: csv-review\n- prompt: 把这张图片压缩到 1MB\n  expect_skill: image-compress\n- prompt: 明天天气怎么样\n  expect_skill: none\n",
        )
        .expect("cases");
        let results = run_cases(&cases, &skills, &[Agent::ClaudeCode, Agent::Codex], None);
        assert_eq!(results.len(), 6);
        assert!(results.iter().all(|r| r.pass), "{results:?}");
        let rates = summarize(&results);
        assert_eq!(rates.len(), 4);
        assert!(rates.iter().all(|r| r.rate() == 1.0));
    }

    #[test]
    fn truncated_trigger_words_drop_the_simulated_rate() {
        // Trigger words past the Codex 1024-char cap are invisible
        // to the simulation, exactly as to the host listing.
        let filler = "filler ".repeat(200);
        let skills = vec![info(
            "deep-skill",
            &format!("{filler}当用户想校对合同条款时使用。"),
        )];
        let cases =
            parse_cases("- prompt: 帮我校对合同条款\n  expect_skill: deep-skill\n").expect("cases");
        let results = run_cases(&cases, &skills, &[Agent::Codex], None);
        assert_eq!(results[0].listing_status, "truncated");
        assert!(!results[0].pass, "{results:?}");
    }

    #[test]
    fn omitted_skill_cannot_trigger_on_its_name() {
        // Budget pressure omits the tail skill from the listing
        // entirely: the host shows neither its description nor its
        // name, so the simulation must not score the name. A
        // name-only entry (description dropped, name still listed)
        // may still match on the name; an omitted one may not.
        let mut skills: Vec<SkillInfo> = (0..160)
            .map(|i| info(&format!("filler-{i:03}"), &"x".repeat(400)))
            .collect();
        skills.push(info(
            "csv-review",
            "检查 CSV 表格数据质量。当用户想检查 CSV 时使用。",
        ));
        let cases = parse_cases("- prompt: csv review please\n  expect_skill: csv-review\n")
            .expect("cases");
        let results = run_cases(&cases, &skills, &[Agent::ClaudeCode], Some(20_000));
        assert_eq!(results[0].listing_status, "omitted", "{results:?}");
        assert_eq!(results[0].predicted, None, "{results:?}");
        assert!(!results[0].pass, "{results:?}");
    }

    #[test]
    fn lock_round_trip_and_drift() {
        let dir = std::env::temp_dir().join(format!("pipefit-lock-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("references")).expect("mkdir");
        std::fs::write(
            dir.join("SKILL.md"),
            "---\nname: demo\ndescription: demo skill, use when testing locks.\nallowed-tools: Read Bash(git:*)\n---\nbody\n",
        )
        .expect("write");
        std::fs::write(dir.join("references/a.md"), "hello\n").expect("write");
        let info = load_skill(&dir).expect("load");
        assert_eq!(info.allowed_tools, vec!["Read", "Bash(git:*)"]);
        let files = hash_skill_files(&dir).expect("hash");
        let text = render_lock(
            &info,
            &files,
            "0.0.0",
            None,
            Some("cases=1 passed=1"),
            &LockSource::default(),
        );
        let lock = parse_lock(&text).expect("parse lock");
        assert_eq!(lock.files.len(), 2);
        assert!(check_lock(&lock, &dir, None).expect("check").is_empty());
        std::fs::write(dir.join("references/a.md"), "tampered\n").expect("write");
        std::fs::write(dir.join("references/b.md"), "new\n").expect("write");
        let drift = check_lock(&lock, &dir, None).expect("check");
        assert_eq!(
            drift,
            vec!["added: references/b.md", "changed: references/a.md"]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn lock_round_trips_yaml_hostile_filenames() {
        // ` #` would read back as a YAML comment, a leading quote
        // as a quoted scalar, trailing spaces would trim: the lock
        // must quote those paths so a fresh lock passes its own
        // check instead of reporting added+missing drift.
        let dir = std::env::temp_dir().join(format!("pipefit-lock-hostile-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("references")).expect("mkdir");
        std::fs::write(
            dir.join("SKILL.md"),
            "---\nname: demo\ndescription: demo skill, use when testing locks.\n---\nbody\n",
        )
        .expect("write");
        // `notes #1.md` is legal everywhere; quotes, trailing
        // spaces, and newlines in filenames are Unix-only (Windows
        // rejects/strips them — E070 territory for validate).
        std::fs::write(dir.join("references").join("notes #1.md"), "hi\n").expect("write");
        #[cfg(unix)]
        for name in ["\"quoted\".md", "trailing .md ", "two\nlines.md"] {
            std::fs::write(dir.join("references").join(name), "hi\n").expect("write");
        }
        let info = load_skill(&dir).expect("load");
        let files = hash_skill_files(&dir).expect("hash");
        let text = render_lock(&info, &files, "0.0.0", None, None, &LockSource::default());
        let lock = parse_lock(&text).expect("parse lock");
        assert_eq!(lock.files.len(), files.len());
        assert!(
            check_lock(&lock, &dir, None).expect("check").is_empty(),
            "fresh lock must pass its own check:\n{text}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parse_lock_rejects_crafted_entries() {
        let sha = "a".repeat(64);
        let good = format!(
            "format: {LOCK_FORMAT}\nname: demo\nfiles:\n  - path: SKILL.md\n    sha256: {sha}\n    bytes: 3\n"
        );
        assert!(parse_lock(&good).is_ok());
        // Duplicate path, malformed sha, missing bytes, missing
        // name: each must be an error, never a silent pass.
        let dup = format!("{good}  - path: SKILL.md\n    sha256: {sha}\n    bytes: 3\n");
        assert!(parse_lock(&dup).is_err(), "duplicate path");
        assert!(
            parse_lock(&good.replace(&sha, "xyz")).is_err(),
            "malformed sha"
        );
        assert!(
            parse_lock(&good.replace("    bytes: 3\n", "")).is_err(),
            "missing bytes"
        );
        assert!(
            parse_lock(&good.replace("name: demo\n", "")).is_err(),
            "missing name"
        );
    }

    #[test]
    fn parse_host_runs_and_deviation_classes() {
        // Synthetic records exercising the parser/classifier only;
        // they are test fixtures, not measured host data.
        let runs = parse_host_runs(
            "format: pipefit-host-run/1\nruns:\n  - case: csv-zh\n    host: claude-code\n    host_version: \"0.0.0-test\"\n    model: test-model\n    date: 2026-01-01\n    actual_skill: csv-review\n    lang: zh\n  - case: image-en\n    host: codex\n    host_version: \"0.0.0-test\"\n    model: test-model\n    date: 2026-01-01\n    actual_skill: none\n",
        )
        .expect("parse host runs");
        assert_eq!(runs.len(), 2);
        assert_eq!(runs[0].actual.as_deref(), Some("csv-review"));
        assert_eq!(runs[1].actual, None);

        let s = |v: &str| Some(v.to_string());
        assert_eq!(classify_deviation(&s("a"), &s("a")), Deviation::Agree);
        assert_eq!(classify_deviation(&None, &None), Deviation::Agree);
        assert_eq!(
            classify_deviation(&s("a"), &None),
            Deviation::SimOverpredict
        );
        assert_eq!(
            classify_deviation(&None, &s("a")),
            Deviation::SimUnderpredict
        );
        assert_eq!(classify_deviation(&s("a"), &s("b")), Deviation::WrongSkill);
    }

    #[test]
    fn parse_host_runs_rejects_incomplete_records() {
        // A record missing host_version/model/date/actual_skill is
        // not measured data and must not parse as if it were.
        let base = "- case: csv-zh\n  host: claude-code\n  host_version: \"1.0\"\n  model: m\n  date: 2026-01-01\n  actual_skill: none\n";
        assert!(parse_host_runs(base).is_ok());
        assert!(parse_host_runs(&base.replace("  model: m\n", "")).is_err());
        assert!(parse_host_runs(&base.replace("  host_version: \"1.0\"\n", "")).is_err());
        assert!(parse_host_runs(&base.replace("2026-01-01", "Jan 1")).is_err());
        // Shape alone is not enough: impossible calendar dates
        // (month 13, Feb 30, Feb 29 in a non-leap year) are not
        // observation days and must not parse as measured data.
        assert!(parse_host_runs(&base.replace("2026-01-01", "2026-13-01")).is_err());
        assert!(parse_host_runs(&base.replace("2026-01-01", "2026-02-30")).is_err());
        assert!(parse_host_runs(&base.replace("2026-01-01", "2026-02-29")).is_err());
        assert!(parse_host_runs(&base.replace("2026-01-01", "2026-04-31")).is_err());
        assert!(parse_host_runs(&base.replace("2026-01-01", "2024-02-29")).is_ok());
        assert!(parse_host_runs(&base.replace("claude-code", "both")).is_err());
        assert!(parse_host_runs(&base.replace("actual_skill: none", "bogus: none")).is_err());
        assert!(parse_host_runs("format: pipefit-host-run/1\nruns:\n").is_err());
        // Empty is an unfilled placeholder, not `none`: the
        // --record template's `actual_skill: ""` must stay
        // rejected even after every other field is filled in,
        // or a half-filled template poses as a measured
        // no-trigger run. Same for a recorded expectation and
        // for a case's expect_skill.
        assert!(
            parse_host_runs(&base.replace("actual_skill: none", "actual_skill: \"\"")).is_err()
        );
        assert!(parse_host_runs(&base.replace("actual_skill: none", "actual_skill:")).is_err());
        assert!(parse_host_runs(&format!("{base}  expect_skill: \"\"\n")).is_err());
        assert!(parse_cases("- id: x\n  prompt: p\n  expect_skill: \"\"\n").is_err());
        assert!(parse_cases("- id: x\n  prompt: p\n  expect_skill: none\n").is_ok());
    }

    #[test]
    fn compare_host_runs_joins_and_reports_unmatched() {
        let skills = vec![info(
            "csv-review",
            "检查 CSV 表格数据质量。当用户想检查 CSV、找重复行时使用。",
        )];
        let cases = parse_cases(
            "- id: csv-zh\n  prompt: 帮我检查这个 CSV 表格\n  expect_skill: csv-review\n",
        )
        .expect("cases");
        let results = run_cases(&cases, &skills, &[Agent::ClaudeCode], None);
        let runs = parse_host_runs(
            "- case: csv-zh\n  host: claude-code\n  host_version: \"0.0.0-test\"\n  model: test-model\n  date: 2026-01-01\n  actual_skill: none\n- case: not-in-this-run\n  host: codex\n  host_version: \"0.0.0-test\"\n  model: test-model\n  date: 2026-01-01\n  actual_skill: csv-review\n",
        )
        .expect("runs");
        let (rows, unmatched) = compare_host_runs(&results, &runs);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].deviation, Deviation::SimOverpredict);
        assert!(!rows[0].host_pass);
        assert_eq!(unmatched.len(), 1);
        assert_eq!(unmatched[0].case_id, "not-in-this-run");
    }

    #[test]
    fn host_run_extended_fields_yaml_and_json() {
        // Synthetic fixture records (parser exercise only, not
        // measured host data) covering the optional observation
        // fields in both encodings.
        let yaml = "- case: csv-zh\n  host: claude-code\n  host_version: \"0.0.0-test\"\n  model: test-model\n  model_version: \"2026-01\"\n  date: 2026-01-01\n  prompt: \"帮我检查这个 CSV\"\n  expect_skill: csv-review\n  actual_skill: csv-review\n  tool_calls: [Read, Bash]\n  outcome_matches_expected: true\n";
        let runs = parse_host_runs(yaml).expect("yaml extended");
        assert_eq!(runs[0].model_version.as_deref(), Some("2026-01"));
        assert_eq!(runs[0].prompt.as_deref(), Some("帮我检查这个 CSV"));
        assert_eq!(runs[0].expect_skill, Some(Some("csv-review".to_string())));
        assert_eq!(
            runs[0].tool_calls,
            Some(vec!["Read".to_string(), "Bash".to_string()])
        );
        assert_eq!(runs[0].outcome_matches_expected, Some(true));

        let json = r#"{"format":"pipefit-host-run/1","runs":[{"case":"csv-zh","host":"codex","host_version":"0.0.0-test","model":"test-model","date":"2026-01-01","expect_skill":null,"actual_skill":null,"tool_calls":[],"outcome_matches_expected":false}]}"#;
        let runs = parse_host_runs(json).expect("json extended");
        assert_eq!(runs[0].expect_skill, Some(None));
        assert_eq!(runs[0].actual, None);
        assert_eq!(runs[0].tool_calls, Some(vec![]));
        assert_eq!(runs[0].outcome_matches_expected, Some(false));

        // JSON is not a back door: missing fields, wrong types and
        // unknown keys fail exactly like YAML.
        assert!(parse_host_runs(r#"[{"case":"x"}]"#).is_err());
        assert!(parse_host_runs(
            r#"[{"case":"x","host":"codex","host_version":"1","model":"m","date":"2026-01-01","actual_skill":42}]"#
        )
        .is_err());
        assert!(parse_host_runs(
            r#"[{"case":"x","host":"codex","host_version":"1","model":"m","date":"2026-01-01","actual_skill":null,"bogus":1}]"#
        )
        .is_err());
        assert!(parse_host_runs(&yaml.replace("true", "maybe")).is_err());
    }

    #[test]
    fn host_run_template_cannot_parse_as_data() {
        let cases = parse_cases(
            "- id: csv-zh\n  prompt: 帮我检查这个 CSV\n  expect_skill: csv-review\n  lang: zh\n",
        )
        .expect("cases");
        let template = render_host_run_template(&cases, &["claude-code", "codex"]);
        assert!(template.contains("case: csv-zh"));
        assert!(template.contains("expect_skill: csv-review"));
        // Unfilled placeholders must be rejected, never measured.
        assert!(parse_host_runs(&template).is_err());
    }

    #[test]
    fn lock_source_round_trip_and_old_lock_compat() {
        let dir = std::env::temp_dir().join(format!("pipefit-lock-src-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        std::fs::write(
            dir.join("SKILL.md"),
            "---\nname: demo\ndescription: demo skill for tests, use when testing\nversion: 1.2.3\n---\nbody\n",
        )
        .expect("write skill");
        let info = load_skill(&dir).expect("load");
        assert_eq!(info.version.as_deref(), Some("1.2.3"));
        let files = hash_skill_files(&dir).expect("hash");
        let source = LockSource {
            repository: Some("https://github.com/example/demo".into()),
            commit: Some("0123456789abcdef0123456789abcdef01234567".into()),
            skill_path: Some("skills/demo".into()),
            version: Some("1.2.3".into()),
            dependencies: vec!["python3".into(), "jq".into()],
            network: Some("optional".into()),
            remote_resources: vec![RemoteResource {
                url: "https://example.com/data.json".into(),
                sha256: "a".repeat(64),
            }],
        };
        let text = render_lock(&info, &files, "0.0.0", None, None, &source);
        let lock = parse_lock(&text).expect("parse source lock");
        assert_eq!(lock.source, source);
        assert!(check_lock(&lock, &dir, Some(&source))
            .expect("check")
            .is_empty());
        // A moved commit is a provenance note, not a failure; an
        // undetectable source reports nothing.
        let mut moved = source.clone();
        moved.commit = Some("f".repeat(40));
        let drift = check_lock(&lock, &dir, Some(&moved)).expect("check moved");
        assert!(
            drift.iter().any(|d| d.starts_with("note: source-commit")),
            "{drift:?}"
        );
        assert!(check_lock(&lock, &dir, Some(&LockSource::default()))
            .expect("check undetectable")
            .is_empty());
        // Old locks (no source fields) parse with an empty source
        // and re-render byte-identical source-wise.
        let old = render_lock(&info, &files, "0.0.0", None, None, &LockSource::default());
        assert!(!old.contains("source-"));
        assert_eq!(
            parse_lock(&old).expect("old lock").source,
            LockSource::default()
        );
        // Malformed pins are errors, not silent declarations.
        assert!(parse_lock(&text.replace("optional", "sometimes")).is_err());
        assert!(
            parse_lock(&text.replace("0123456789abcdef0123456789abcdef01234567", "not-a-sha"))
                .is_err()
        );
        assert!(parse_lock(&text.replace(&"a".repeat(64), "xyz")).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn detect_source_reads_git_dir_and_scrubs_credentials() {
        let root = std::env::temp_dir().join(format!("pipefit-detect-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let skill = root.join("skills/demo");
        std::fs::create_dir_all(&skill).expect("mkdir skill");
        std::fs::create_dir_all(root.join(".git/refs/heads")).expect("mkdir git");
        std::fs::write(root.join(".git/HEAD"), "ref: refs/heads/main\n").expect("head");
        let sha = "b".repeat(40);
        std::fs::write(root.join(".git/refs/heads/main"), format!("{sha}\n")).expect("ref");
        std::fs::write(
            root.join(".git/config"),
            "[remote \"origin\"]\n\turl = https://user:secret-token@github.com/example/demo.git\n",
        )
        .expect("config");
        let source = detect_source(&skill, Some("2.0.0"));
        assert_eq!(
            source.repository.as_deref(),
            Some("https://github.com/example/demo.git")
        );
        assert_eq!(source.commit.as_deref(), Some(sha.as_str()));
        assert_eq!(source.skill_path.as_deref(), Some("skills/demo"));
        assert_eq!(source.version.as_deref(), Some("2.0.0"));
        // Outside a checkout: only the version survives.
        // "/" has no enclosing checkout (temp_dir may, in CI sandboxes).
        let bare = detect_source(Path::new("/"), None);
        assert!(bare.repository.is_none() && bare.commit.is_none());
        let _ = std::fs::remove_dir_all(&root);
    }
}
