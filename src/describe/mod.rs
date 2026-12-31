//! describe — offline simulator (merged from descfit) of the skill/MCP listing an agent actually sees.
//!
//! Honest boundary: this simulates *visibility* under publicly documented
//! listing rules (see `RULES_VERSION`). It does not predict or guarantee
//! triggering; a fully visible description can still not trigger, and a
//! truncated one sometimes still does.

pub mod cli;
pub mod json;
pub mod probe;
pub mod tools;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Listing rules as publicly documented, captured 2026-12. Agents change
/// these without notice; treat output as a simulation, not ground truth.
pub const RULES_VERSION: &str = "2026-12 public docs";
pub const CLAUDE_PER_SKILL_CAP_CHARS: usize = 1536;
pub const CLAUDE_BUDGET_FRACTION: f64 = 0.01;
pub const CODEX_PER_ENTRY_CAP_CHARS: usize = 1024;
pub const CODEX_BUDGET_FRACTION: f64 = 0.02;
pub const CODEX_UNKNOWN_CONTEXT_BUDGET_CHARS: usize = 8000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Agent {
    ClaudeCode,
    Codex,
}

impl Agent {
    pub fn parse(s: &str) -> Result<Agent, String> {
        match s.to_ascii_lowercase().as_str() {
            "claude" | "claude-code" | "claudecode" => Ok(Agent::ClaudeCode),
            "codex" => Ok(Agent::Codex),
            other => Err(format!(
                "unknown agent '{other}' (expected claude-code or codex)"
            )),
        }
    }
    pub fn label(&self) -> &'static str {
        match self {
            Agent::ClaudeCode => "claude-code",
            Agent::Codex => "codex",
        }
    }
    pub fn per_skill_cap(&self) -> usize {
        match self {
            Agent::ClaudeCode => CLAUDE_PER_SKILL_CAP_CHARS,
            Agent::Codex => CODEX_PER_ENTRY_CAP_CHARS,
        }
    }
    /// Listing budget in estimated tokens. `None` context = unknown window.
    pub fn budget_tokens(&self, context_tokens: Option<u64>) -> u64 {
        match (self, context_tokens) {
            (Agent::ClaudeCode, Some(c)) => ((c as f64) * CLAUDE_BUDGET_FRACTION) as u64,
            // Claude Code with unknown window: assume 200k (documented default class).
            (Agent::ClaudeCode, None) => 2000,
            (Agent::Codex, Some(c)) => ((c as f64) * CODEX_BUDGET_FRACTION) as u64,
            // Codex unknown window: 8000 chars ≈ 2000 tokens at 4 chars/token.
            (Agent::Codex, None) => (CODEX_UNKNOWN_CONTEXT_BUDGET_CHARS / 4) as u64,
        }
    }
}

pub fn parse_context(s: &str) -> Result<Option<u64>, String> {
    let t = s.trim().to_ascii_lowercase().replace(['_', ','], "");
    if t == "unknown" || t == "?" {
        return Ok(None);
    }
    let (num, mult) = if let Some(n) = t.strip_suffix('k') {
        (n, 1_000u64)
    } else if let Some(n) = t.strip_suffix('m') {
        (n, 1_000_000u64)
    } else {
        (t.as_str(), 1u64)
    };
    let v: f64 = num
        .parse()
        .map_err(|_| format!("bad --context '{s}' (try 200k, 1000000, 1m, unknown)"))?;
    if !v.is_finite() || v <= 0.0 {
        return Err("--context must be a positive finite number".into());
    }
    let total = v * mult as f64;
    if total > 100_000_000.0 {
        return Err("--context is implausibly large (max 100m)".into());
    }
    Ok(Some(total as u64))
}

/// Rough token estimate: ~4 ASCII chars/token, ~1 non-ASCII char/token.
/// Deliberately labelled an estimate everywhere it is printed.
pub fn est_tokens(text: &str) -> u64 {
    let mut ascii = 0u64;
    let mut other = 0u64;
    for c in text.chars() {
        if c.is_ascii() {
            ascii += 1;
        } else {
            other += 1;
        }
    }
    ascii.div_ceil(4) + other
}

#[derive(Debug, Clone)]
pub struct Skill {
    pub name: String,
    pub description: String,
    pub when_to_use: String,
    pub path: PathBuf,
    pub source_root: String,
    pub missing_description: bool,
}

impl Skill {
    /// Text the listing is built from (before caps/budget).
    pub fn listing_text(&self) -> String {
        let mut s = self.description.trim().to_string();
        let w = self.when_to_use.trim();
        if !w.is_empty() {
            if !s.is_empty() {
                s.push(' ');
            }
            s.push_str(w);
        }
        s
    }
    pub fn synthetic(name: &str, desc_chars: usize) -> Skill {
        let unit = "filler skill for budget simulation; use when testing listing survival. ";
        let mut d = String::new();
        while d.chars().count() < desc_chars {
            d.push_str(unit);
        }
        let d: String = d.chars().take(desc_chars).collect();
        Skill {
            name: name.to_string(),
            description: d,
            when_to_use: String::new(),
            path: PathBuf::from(format!("<synthetic:{name}>")),
            source_root: "synthetic".into(),
            missing_description: false,
        }
    }
}

/// Parse SKILL.md YAML frontmatter (subset: scalar, quoted, `>`/`|` blocks).
pub fn parse_skill_md(content: &str, fallback_name: &str, path: &Path, root: &str) -> Skill {
    let mut name = String::new();
    let mut description = String::new();
    let mut when = String::new();
    let body = if let Some(rest) = content.strip_prefix("---") {
        // frontmatter until next --- line
        let mut fm = String::new();
        let mut body_start = rest.len();
        let mut offset = 0usize;
        for line in rest.lines() {
            let line_len = line.len() + 1;
            if line.trim() == "---" && offset > 0 {
                body_start = offset + line_len;
                break;
            }
            fm.push_str(line);
            fm.push('\n');
            offset += line_len;
        }
        parse_frontmatter(&fm, &mut name, &mut description, &mut when);
        &rest[body_start.min(rest.len())..]
    } else {
        content
    };
    let missing = description.trim().is_empty() && when.trim().is_empty();
    if missing {
        // Fall back to first non-heading paragraph so the skill still shows up.
        for para in body.split("\n\n") {
            let p = para.trim();
            if !p.is_empty() && !p.starts_with('#') {
                description = p.replace('\n', " ");
                break;
            }
        }
    }
    if name.trim().is_empty() {
        name = fallback_name.to_string();
    }
    Skill {
        name: name.trim().to_string(),
        description: description.trim().to_string(),
        when_to_use: when.trim().to_string(),
        path: path.to_path_buf(),
        source_root: root.to_string(),
        missing_description: missing,
    }
}

fn parse_frontmatter(fm: &str, name: &mut String, desc: &mut String, when: &mut String) {
    let lines: Vec<&str> = fm.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        i += 1;
        if line.starts_with(|c: char| c.is_whitespace()) || line.trim().is_empty() {
            continue;
        }
        // Quoted keys decode like in `skill validate`, so a
        // `"name":` skill is not nameless here and named there.
        let Some((key, raw_val)) = crate::skill::split_yaml_kv(line) else {
            continue;
        };
        let key = key.to_ascii_lowercase();
        let val = raw_val.trim();
        let value = if val == ">" || val == "|" || val == ">-" || val == "|-" {
            let mut parts: Vec<String> = Vec::new();
            while i < lines.len()
                && (lines[i].starts_with(|c: char| c.is_whitespace()) || lines[i].trim().is_empty())
            {
                parts.push(lines[i].trim().to_string());
                i += 1;
            }
            if val.starts_with('>') {
                parts.join(" ")
            } else {
                parts.join("\n")
            }
        } else {
            // Same YAML scalar decoding as `skill validate`, so
            // both commands measure the description the host
            // actually loads (escapes, '' quotes, trailing
            // comments), not two different approximations.
            crate::skill::decode_yaml_scalar(val)
        };
        match key.as_str() {
            "name" => *name = value,
            "description" => *desc = value,
            "when_to_use" | "when-to-use" | "whentouse" => *when = value,
            _ => {}
        }
    }
}

/// TOML basic/literal string values from Codex `config.toml`
/// (command/url/args). SKILL.md frontmatter goes through
/// `crate::skill::decode_yaml_scalar` instead — YAML and TOML
/// single-quote rules differ.
fn unquote(v: &str) -> String {
    let v = v.trim();
    if v.len() >= 2
        && ((v.starts_with('"') && v.ends_with('"')) || (v.starts_with('\'') && v.ends_with('\'')))
    {
        let inner = &v[1..v.len() - 1];
        if v.starts_with('"') {
            inner.replace("\\\"", "\"").replace("\\n", " ")
        } else {
            inner.replace("''", "'")
        }
    } else {
        v.to_string()
    }
}

// ---------- discovery ----------

pub struct ScanOptions {
    pub paths: Vec<PathBuf>,
    pub include_defaults: bool,
}

pub fn default_skill_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Ok(home) = std::env::var("HOME") {
        let h = PathBuf::from(home);
        roots.push(h.join(".claude/skills"));
        roots.push(h.join(".codex/skills"));
        roots.push(h.join(".agents/skills"));
        roots.push(h.join(".cursor/skills"));
    }
    if let Ok(cwd) = std::env::current_dir() {
        roots.push(cwd.join(".claude/skills"));
        roots.push(cwd.join(".codex/skills"));
        roots.push(cwd.join(".agents/skills"));
        roots.push(cwd.join("skills"));
    }
    roots
}

pub fn discover_skills(opts: &ScanOptions) -> Vec<Skill> {
    discover_skills_with_warnings(opts).0
}

/// Like `discover_skills`, plus warnings for SKILL.md files that exist but
/// could not be read/parsed as UTF-8 (never silently dropped).
pub fn discover_skills_with_warnings(opts: &ScanOptions) -> (Vec<Skill>, Vec<String>) {
    let mut roots: Vec<PathBuf> = opts.paths.clone();
    if opts.include_defaults || opts.paths.is_empty() {
        roots.extend(default_skill_roots());
    }
    let mut seen_files: BTreeSet<PathBuf> = BTreeSet::new();
    let mut skills = Vec::new();
    let mut warnings = Vec::new();
    for root in &roots {
        let mut found = Vec::new();
        collect_skill_files(root, 0, &mut found);
        found.sort();
        for file in found {
            let canon = std::fs::canonicalize(&file).unwrap_or_else(|_| file.clone());
            if !seen_files.insert(canon) {
                continue;
            }
            match std::fs::read_to_string(&file) {
                Ok(content) => {
                    let fallback = file
                        .parent()
                        .and_then(|p| p.file_name())
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_else(|| "unnamed".into());
                    skills.push(parse_skill_md(
                        &content,
                        &fallback,
                        &file,
                        &root.display().to_string(),
                    ));
                }
                Err(_) => {
                    warnings.push(format!("unreadable SKILL.md (skipped): {}", file.display()))
                }
            }
        }
    }
    (skills, warnings)
}

fn collect_skill_files(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > 5 {
        return;
    }
    if dir.is_file() {
        if dir.file_name().map(|n| n == "SKILL.md").unwrap_or(false) {
            out.push(dir.to_path_buf());
        }
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if p.is_dir() {
            if matches!(name.as_str(), ".git" | "target" | "node_modules" | ".venv") {
                continue;
            }
            collect_skill_files(&p, depth + 1, out);
        } else if name == "SKILL.md" {
            out.push(p);
        }
    }
}

// ---------- simulation ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Visible,
    Truncated, // per-skill cap cut it
    Shortened, // budget pressure shrank it (Codex)
    NameOnly,  // description dropped (Claude budget overflow)
    Omitted,   // not in the listing at all
}

impl Status {
    pub fn label(&self) -> &'static str {
        match self {
            Status::Visible => "visible",
            Status::Truncated => "truncated",
            Status::Shortened => "shortened",
            Status::NameOnly => "name-only",
            Status::Omitted => "omitted",
        }
    }
    pub fn is_problem(&self) -> bool {
        matches!(self, Status::NameOnly | Status::Omitted)
    }
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub status: Status,
    pub full_chars: usize,
    pub visible_chars: usize,
    pub visible_text: String,
    pub lost_text: String,
    pub lost_triggers: Vec<String>,
    pub est_tokens: u64,
}

#[derive(Debug, Clone)]
pub struct Simulation {
    pub agent: Agent,
    pub context_tokens: Option<u64>,
    pub budget_tokens: u64,
    pub used_tokens: u64,
    pub entries: Vec<Entry>,
}

impl Simulation {
    pub fn count(&self, s: Status) -> usize {
        self.entries.iter().filter(|e| e.status == s).count()
    }
    pub fn problems(&self) -> usize {
        self.entries
            .iter()
            .filter(|e| e.status.is_problem())
            .count()
    }
}

/// Simulate the listing. Order assumption (documented, not hidden): entries
/// keep discovery order; under budget pressure the *tail* loses first.
/// Claude Code really drops least-used first — usage is unknowable offline,
/// so tail-loss is the pessimistic, reproducible stand-in. `stress` puts
/// your skill at the tail on purpose.
pub fn simulate(skills: &[Skill], agent: Agent, context_tokens: Option<u64>) -> Simulation {
    let cap = agent.per_skill_cap();
    let budget = agent.budget_tokens(context_tokens);
    // (skill idx, visible desc text, capped?)
    let mut descs: Vec<(String, bool)> = skills
        .iter()
        .map(|s| {
            let full = s.listing_text();
            if full.chars().count() > cap {
                (full.chars().take(cap).collect(), true)
            } else {
                (full, false)
            }
        })
        .collect();
    let mut omitted = vec![false; skills.len()];
    // Precomputed per-entry token costs, maintained incrementally so the
    // budget loops stay O(n) even at 1000+ skills (stress binary search).
    let entry_cost =
        |i: usize, desc: &str| -> u64 { est_tokens(&format!("- {}: {}\n", skills[i].name, desc)) };
    let mut costs: Vec<u64> = (0..skills.len())
        .map(|i| entry_cost(i, &descs[i].0))
        .collect();
    let mut total: u64 = costs.iter().sum();
    let set_desc = |descs: &mut Vec<(String, bool)>,
                    costs: &mut Vec<u64>,
                    total: &mut u64,
                    i: usize,
                    new: String| {
        *total -= costs[i];
        descs[i].0 = new;
        costs[i] = entry_cost(i, &descs[i].0);
        *total += costs[i];
    };

    match agent {
        Agent::ClaudeCode => {
            // Overflow: drop descriptions from the tail (name-only), then omit.
            let mut i = skills.len();
            while total > budget && i > 0 {
                i -= 1;
                if !descs[i].0.is_empty() {
                    set_desc(&mut descs, &mut costs, &mut total, i, String::new());
                }
            }
            let mut i = skills.len();
            while total > budget && i > 0 {
                i -= 1;
                omitted[i] = true;
                total -= costs[i];
                costs[i] = 0;
            }
        }
        Agent::Codex => {
            // Overflow: first shorten (longest first, floor 40 chars), then omit tail.
            loop {
                if total <= budget {
                    break;
                }
                let longest = (0..skills.len())
                    .filter(|&i| !omitted[i] && descs[i].0.chars().count() > 40)
                    .max_by_key(|&i| descs[i].0.chars().count());
                match longest {
                    Some(i) => {
                        let cur = descs[i].0.chars().count();
                        let next = (cur / 2).max(40);
                        let shortened: String = descs[i].0.chars().take(next).collect();
                        set_desc(&mut descs, &mut costs, &mut total, i, shortened);
                    }
                    None => break,
                }
            }
            let mut i = skills.len();
            while total > budget && i > 0 {
                i -= 1;
                omitted[i] = true;
                total -= costs[i];
                costs[i] = 0;
            }
        }
    }

    let mut entries = Vec::new();
    for (i, s) in skills.iter().enumerate() {
        let full = s.listing_text();
        let full_chars = full.chars().count();
        let (visible, capped) = &descs[i];
        let visible_chars = if omitted[i] {
            0
        } else {
            visible.chars().count()
        };
        let status = if omitted[i] {
            Status::Omitted
        } else if visible.is_empty() && full_chars > 0 {
            Status::NameOnly
        } else if visible_chars < full_chars {
            if *capped && visible_chars == cap {
                Status::Truncated
            } else if agent == Agent::Codex {
                Status::Shortened
            } else {
                Status::Truncated
            }
        } else {
            Status::Visible
        };
        // Lost text = the part of the full text not visible. Visible text is
        // always a prefix (caps/shortening cut the tail), so this is exact.
        let lost: String = if omitted[i] || visible.is_empty() {
            full.clone()
        } else {
            full.chars().skip(visible_chars).collect()
        };
        let lost_triggers = if lost.is_empty() {
            Vec::new()
        } else {
            extract_triggers(&lost)
        };
        entries.push(Entry {
            name: s.name.clone(),
            path: s.path.clone(),
            status,
            full_chars,
            visible_chars,
            visible_text: if omitted[i] {
                String::new()
            } else {
                visible.clone()
            },
            lost_text: lost,
            lost_triggers,
            est_tokens: costs[i],
        });
    }
    let used = entries.iter().map(|e| e.est_tokens).sum();
    Simulation {
        agent,
        context_tokens,
        budget_tokens: budget,
        used_tokens: used,
        entries,
    }
}

const STOPWORDS: &[&str] = &[
    "the", "and", "for", "with", "when", "use", "using", "used", "this", "that", "from", "into",
    "your", "you", "are", "will", "can", "all", "any", "not", "but", "also", "then", "than",
    "such", "each", "per", "via", "etc", "skill", "skills", "user", "users", "asks", "ask",
];

/// Keywords that fell past the cut: quoted phrases first, then content words
/// (incl. CJK runs), de-duplicated, capped at 12.
pub fn extract_triggers(lost: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut push = |w: String, out: &mut Vec<String>| {
        let key = w.to_ascii_lowercase();
        if seen.insert(key) && out.len() < 12 {
            out.push(w);
        }
    };
    // quoted phrases
    let mut chars = lost.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '"' || c == '`' || c == '「' {
            let close = if c == '「' { '」' } else { c };
            let phrase: String = chars.by_ref().take_while(|&x| x != close).collect();
            let p = phrase.trim().to_string();
            if p.chars().count() >= 2 && p.chars().count() <= 40 {
                push(p, &mut out);
            }
        }
    }
    // words
    let mut word = String::new();
    let flush = |word: &mut String, out: &mut Vec<String>, seen: &mut BTreeSet<String>| {
        if word.chars().count() >= 3 {
            let lower = word.to_ascii_lowercase();
            if !STOPWORDS.contains(&lower.as_str()) && seen.insert(lower) && out.len() < 12 {
                out.push(word.clone());
            }
        }
        word.clear();
    };
    for c in lost.chars() {
        if c.is_alphanumeric() || c == '-' || c == '_' {
            word.push(c);
        } else {
            flush(&mut word, &mut out, &mut seen);
        }
    }
    flush(&mut word, &mut out, &mut seen);
    out
}

// ---------- duplicates ----------

pub fn duplicate_names<'a>(names: impl Iterator<Item = &'a str>) -> Vec<(String, usize)> {
    let mut counts: BTreeMap<String, (String, usize)> = BTreeMap::new();
    for n in names {
        let e = counts
            .entry(n.to_ascii_lowercase())
            .or_insert_with(|| (n.to_string(), 0));
        e.1 += 1;
    }
    counts.into_values().filter(|(_, c)| *c > 1).collect()
}

// ---------- MCP config discovery ----------

#[derive(Debug, Clone)]
pub struct McpServer {
    pub name: String,
    pub config_path: PathBuf,
    pub dialect: String,
    pub command: Option<String>,
    pub args: Vec<String>,
    pub url: Option<String>,
    pub env_keys: usize,
    pub header_keys: usize,
    pub enabled: bool,
}

pub fn default_mcp_config_paths() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        v.push(cwd.join(".mcp.json"));
        v.push(cwd.join(".cursor/mcp.json"));
        v.push(cwd.join(".vscode/mcp.json"));
        v.push(cwd.join(".codex/config.toml"));
    }
    if let Ok(home) = std::env::var("HOME") {
        let h = PathBuf::from(home);
        v.push(h.join(".claude.json"));
        v.push(h.join(".cursor/mcp.json"));
        v.push(h.join(".codex/config.toml"));
    }
    v
}

pub fn discover_mcp_servers(opts: &ScanOptions, extra_configs: &[PathBuf]) -> Vec<McpServer> {
    discover_mcp_servers_with_warnings(opts, extra_configs).0
}

/// Like `discover_mcp_servers`, plus warnings for config files that exist
/// but are malformed/unreadable (never silently treated as "no servers").
pub fn discover_mcp_servers_with_warnings(
    opts: &ScanOptions,
    extra_configs: &[PathBuf],
) -> (Vec<McpServer>, Vec<String>) {
    let mut files: Vec<PathBuf> = extra_configs.to_vec();
    for p in &opts.paths {
        if p.is_file() {
            files.push(p.clone());
        } else {
            files.push(p.join(".mcp.json"));
            files.push(p.join(".cursor/mcp.json"));
            files.push(p.join(".vscode/mcp.json"));
            files.push(p.join(".codex/config.toml"));
            files.push(p.join(".claude.json"));
        }
    }
    if opts.include_defaults || (opts.paths.is_empty() && extra_configs.is_empty()) {
        files.extend(default_mcp_config_paths());
    }
    let mut seen: BTreeSet<PathBuf> = BTreeSet::new();
    let mut servers = Vec::new();
    let mut warnings = Vec::new();
    for f in files {
        let canon = std::fs::canonicalize(&f).unwrap_or_else(|_| f.clone());
        if !seen.insert(canon) || !f.is_file() {
            continue;
        }
        match std::fs::read_to_string(&f) {
            Ok(content) => match parse_mcp_config_checked(&content, &f) {
                Ok(found) => servers.extend(found),
                Err(_) => warnings.push(format!(
                    "malformed MCP config (not parsed): {}",
                    f.display()
                )),
            },
            Err(_) => warnings.push(format!("unreadable MCP config (skipped): {}", f.display())),
        }
    }
    (servers, warnings)
}

/// Parse one MCP config file, any of the five dialects:
/// claude `.mcp.json` / `~/.claude.json` (+projects.*), cursor, vscode
/// (`servers`), codex `config.toml` (`[mcp_servers.*]`).
pub fn parse_mcp_config(content: &str, path: &Path) -> Vec<McpServer> {
    parse_mcp_config_checked(content, path).unwrap_or_default()
}

/// `Err` when a JSON-dialect config is malformed (content is never
/// included in any error, so secrets cannot leak through diagnostics).
pub fn parse_mcp_config_checked(
    content: &str,
    path: &Path,
) -> Result<Vec<McpServer>, &'static str> {
    let fname = path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    if fname.ends_with(".toml") {
        return Ok(parse_codex_toml(content, path));
    }
    let v = json::parse(content).map_err(|_| "malformed JSON config")?;
    let mut out = Vec::new();
    let dialect = if path.to_string_lossy().contains(".cursor") {
        "cursor"
    } else if path.to_string_lossy().contains(".vscode") {
        "vscode"
    } else if fname == ".claude.json" {
        "claude-home"
    } else {
        "claude-project"
    };
    for key in ["mcpServers", "servers"] {
        if let Some(obj) = v.get(key).and_then(|x| x.as_obj()) {
            for (name, cfg) in obj {
                out.push(server_from_json(name, cfg, path, dialect));
            }
        }
    }
    // ~/.claude.json: projects.<path>.mcpServers
    if let Some(projects) = v.get("projects").and_then(|x| x.as_obj()) {
        for (proj, pcfg) in projects {
            if let Some(obj) = pcfg.get("mcpServers").and_then(|x| x.as_obj()) {
                let _ = proj; // project path is never echoed (may be private)
                for (name, cfg) in obj {
                    out.push(server_from_json(name, cfg, path, "claude-home-project"));
                }
            }
        }
    }
    Ok(out)
}

fn server_from_json(name: &str, cfg: &json::Value, path: &Path, dialect: &str) -> McpServer {
    let args = cfg
        .get("args")
        .and_then(|a| a.as_arr())
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    McpServer {
        name: name.to_string(),
        config_path: path.to_path_buf(),
        dialect: dialect.to_string(),
        command: cfg
            .get("command")
            .and_then(|c| c.as_str())
            .map(|s| s.to_string()),
        args,
        url: cfg
            .get("url")
            .or_else(|| cfg.get("serverUrl"))
            .and_then(|u| u.as_str())
            .map(|s| s.to_string()),
        env_keys: cfg
            .get("env")
            .and_then(|e| e.as_obj())
            .map(|o| o.len())
            .unwrap_or(0),
        header_keys: cfg
            .get("headers")
            .and_then(|e| e.as_obj())
            .map(|o| o.len())
            .unwrap_or(0),
        enabled: !matches!(cfg.get("disabled"), Some(json::Value::Bool(true))),
    }
}

/// Codex config.toml subset: `[mcp_servers.<name>]` sections with
/// command / args / url / enabled / env keys. Best-effort, never panics.
pub fn parse_codex_toml(content: &str, path: &Path) -> Vec<McpServer> {
    let mut out: Vec<McpServer> = Vec::new();
    let mut cur: Option<McpServer> = None;
    let mut in_env = false;
    for raw in content.lines() {
        let line = raw.trim();
        if line.starts_with('[') && line.ends_with(']') {
            if let Some(s) = cur.take() {
                out.push(s);
            }
            in_env = false;
            let inner = &line[1..line.len() - 1];
            if let Some(rest) = inner.strip_prefix("mcp_servers.") {
                let sub = rest
                    .strip_suffix(".env")
                    .map(|n| (n, false))
                    .or_else(|| rest.strip_suffix(".http_headers").map(|n| (n, true)))
                    .or_else(|| rest.strip_suffix(".headers").map(|n| (n, true)));
                if let Some((env_of, is_header)) = sub {
                    // env sub-table of an already-seen / upcoming server: remember by name
                    cur = Some(McpServer {
                        name: format!("\0{}:{env_of}", if is_header { "hdr" } else { "env" }),
                        config_path: path.to_path_buf(),
                        dialect: "codex".into(),
                        command: None,
                        args: vec![],
                        url: None,
                        env_keys: 0,
                        header_keys: 0,
                        enabled: true,
                    });
                    in_env = true;
                } else {
                    cur = Some(McpServer {
                        name: rest.trim_matches('"').to_string(),
                        config_path: path.to_path_buf(),
                        dialect: "codex".into(),
                        command: None,
                        args: vec![],
                        url: None,
                        env_keys: 0,
                        header_keys: 0,
                        enabled: true,
                    });
                }
            }
            continue;
        }
        let Some(s) = cur.as_mut() else { continue };
        let Some((key, val)) = line.split_once('=') else {
            continue;
        };
        let (key, val) = (key.trim(), val.trim());
        if in_env {
            if s.name.starts_with("\0hdr:") {
                s.header_keys += 1;
            } else {
                s.env_keys += 1;
            }
            continue;
        }
        match key {
            "command" => s.command = Some(unquote(val)),
            "url" => s.url = Some(unquote(val)),
            "enabled" => s.enabled = val != "false",
            "args" => {
                s.args = val
                    .trim_start_matches('[')
                    .trim_end_matches(']')
                    .split(',')
                    .map(|a| unquote(a.trim()))
                    .filter(|a| !a.is_empty())
                    .collect();
            }
            _ => {}
        }
    }
    if let Some(s) = cur.take() {
        out.push(s);
    }
    // fold env markers into their servers
    let mut env_counts: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    out.retain(|s| {
        let marker = s
            .name
            .strip_prefix("\0env:")
            .or_else(|| s.name.strip_prefix("\0hdr:"));
        if let Some(n) = marker {
            let e = env_counts.entry(n.to_string()).or_default();
            e.0 += s.env_keys;
            e.1 += s.header_keys;
            false
        } else {
            true
        }
    });
    for s in &mut out {
        if let Some((env_c, hdr_c)) = env_counts.get(&s.name) {
            s.env_keys = *env_c;
            s.header_keys = *hdr_c;
        }
    }
    out
}

// ---------- secret redaction (P0) ----------
//
// Config values are never echoed. A URL can carry userinfo, a query token
// or a fragment; a command string can embed a token; args/env/headers
// routinely hold API keys. Output therefore reports only presence and
// counts, plus an allowlisted launcher basename (npx/node/...) that cannot
// be a secret because it must match the allowlist exactly.

const KNOWN_LAUNCHERS: &[&str] = &[
    "npx",
    "node",
    "nodejs",
    "python",
    "python3",
    "uv",
    "uvx",
    "pipx",
    "docker",
    "podman",
    "deno",
    "bun",
    "bunx",
    "cargo",
    "go",
    "java",
    "ruby",
    "php",
    "dotnet",
    "sh",
    "bash",
    "zsh",
    "cmd",
    "powershell",
    "pwsh",
    "env",
];

/// Allowlisted launcher basename, or `None` for a custom command (whose
/// text is never printed). Strips directories and a `.exe` suffix.
pub fn command_launcher(command: &str) -> Option<&'static str> {
    let base = command
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(command)
        .trim()
        .to_ascii_lowercase();
    let base = base.strip_suffix(".exe").unwrap_or(&base);
    KNOWN_LAUNCHERS.iter().find(|&&k| k == base).copied()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UrlFacts {
    /// Only http/https/ws/wss are reported; anything else is `None`.
    pub scheme: Option<&'static str>,
    pub has_credentials: bool,
    pub query_params: usize,
    pub has_fragment: bool,
}

/// Presence/count facts about a URL — never host, path, userinfo or values.
pub fn url_facts(url: &str) -> UrlFacts {
    let (scheme, rest) = match url.split_once("://") {
        Some((sch, rest)) => {
            let known = ["http", "https", "ws", "wss"]
                .into_iter()
                .find(|k| sch.eq_ignore_ascii_case(k));
            (known, rest)
        }
        None => (None, url),
    };
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    let has_credentials = authority.contains('@');
    let query_params = match rest.split_once('?') {
        Some((_, q)) => {
            let q = q.split('#').next().unwrap_or("");
            if q.is_empty() {
                0
            } else {
                q.split('&').filter(|x| !x.is_empty()).count()
            }
        }
        None => 0,
    };
    UrlFacts {
        scheme,
        has_credentials,
        query_params,
        has_fragment: rest.contains('#'),
    }
}

/// Assumptions that must travel with every report (never hidden).
pub fn assumptions() -> Vec<&'static str> {
    vec![
        "visibility simulation under 2026-12 public docs; not a trigger-rate guarantee",
        "budget overflow drops from the tail of discovery order (Claude Code really drops least-used first; usage is unknowable offline)",
        "token numbers are estimates (~4 ASCII chars/token, ~1 non-ASCII char/token)",
        "Codex shortening is modelled as longest-first halving to a 40-char floor; the real algorithm is not fully public",
        "MCP bill without --probe is an assumption (tools/server x tokens/tool, with a range), not a measurement",
        "config secrets are redacted: URLs/commands/args/env/header values are never printed, only presence and counts",
    ]
}

// ---------- MCP bill estimate (no probe) ----------

#[derive(Debug, Clone)]
pub struct McpEstimate {
    pub servers: usize,
    pub enabled: usize,
    pub assumed_tools_per_server: u64,
    pub assumed_tokens_per_tool: u64,
    pub est_tools: u64,
    pub est_tokens_per_turn: u64,
    pub low_tokens: u64,
    pub high_tokens: u64,
}

pub fn estimate_mcp_bill(
    servers: &[McpServer],
    tools_per: u64,
    tokens_per_tool: u64,
) -> McpEstimate {
    let enabled = servers.iter().filter(|s| s.enabled).count();
    let tools = enabled as u64 * tools_per;
    McpEstimate {
        servers: servers.len(),
        enabled,
        assumed_tools_per_server: tools_per,
        assumed_tokens_per_tool: tokens_per_tool,
        est_tools: tools,
        est_tokens_per_turn: tools * tokens_per_tool,
        low_tokens: tools * tokens_per_tool / 2,
        high_tokens: tools * tokens_per_tool * 2,
    }
}

// ---------- stress ----------

#[derive(Debug, Clone)]
pub struct StressRow {
    pub installed: usize,
    pub status: Status,
    pub visible_chars: usize,
    pub full_chars: usize,
    pub lost_triggers: Vec<String>,
}

/// Put `target` last among `installed` synthetic fillers (worst case) and
/// report its survival per count. Also returns the largest installed count
/// (0..=1000) at which it is still more than name-only, if any.
pub fn stress(
    target: &Skill,
    counts: &[usize],
    filler_chars: usize,
    agent: Agent,
    context_tokens: Option<u64>,
) -> (Vec<StressRow>, Option<usize>) {
    let run = |installed: usize| -> StressRow {
        let mut skills: Vec<Skill> = (0..installed)
            .map(|i| Skill::synthetic(&format!("filler-{i:03}"), filler_chars))
            .collect();
        skills.push(target.clone());
        let sim = simulate(&skills, agent, context_tokens);
        // Target was pushed last, so an entry exists; if simulate
        // ever changes that, report name-only instead of panicking.
        match sim.entries.last() {
            Some(e) => StressRow {
                installed,
                status: e.status,
                visible_chars: e.visible_chars,
                full_chars: e.full_chars,
                lost_triggers: e.lost_triggers.clone(),
            },
            None => StressRow {
                installed,
                status: Status::NameOnly,
                visible_chars: 0,
                full_chars: 0,
                lost_triggers: Vec::new(),
            },
        }
    };
    let rows: Vec<StressRow> = counts.iter().map(|&c| run(c)).collect();
    // binary search survival ceiling (status is monotone worsening in count)
    let survives = |n: usize| !run(n).status.is_problem();
    let ceiling = if !survives(0) {
        None
    } else if survives(1000) {
        Some(1000)
    } else {
        let (mut lo, mut hi) = (0usize, 1000usize);
        while lo + 1 < hi {
            let mid = (lo + hi) / 2;
            if survives(mid) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        Some(lo)
    };
    (rows, ceiling)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn skill(name: &str, desc: String) -> Skill {
        Skill {
            name: name.into(),
            description: desc,
            when_to_use: String::new(),
            path: PathBuf::from(format!("/tmp/{name}/SKILL.md")),
            source_root: "test".into(),
            missing_description: false,
        }
    }

    #[test]
    fn claude_1536_cap_and_lost_triggers() {
        let mut desc = "a ".repeat(800); // 1600 chars
        desc.push_str("Use for \"invoice reconciliation\" and zebra-quoting.");
        let sim = simulate(&[skill("big", desc)], Agent::ClaudeCode, Some(200_000));
        let e = &sim.entries[0];
        assert_eq!(e.status, Status::Truncated);
        assert_eq!(e.visible_chars, 1536);
        assert!(e.lost_triggers.iter().any(|t| t.contains("invoice")));
    }

    #[test]
    fn claude_budget_drops_tail_to_name_only_then_omits() {
        // 160 skills × ~400 chars: listing far exceeds 1% of 200k (2000 tok).
        let skills: Vec<Skill> = (0..160)
            .map(|i| skill(&format!("skill-{i:03}"), "x".repeat(400)))
            .collect();
        let sim = simulate(&skills, Agent::ClaudeCode, Some(200_000));
        assert_eq!(sim.budget_tokens, 2000);
        assert!(
            sim.used_tokens <= sim.budget_tokens + 200,
            "used {}",
            sim.used_tokens
        );
        assert!(sim.count(Status::NameOnly) > 0, "expected name-only tail");
        // head survives with description, tail does not
        assert_eq!(sim.entries[0].status, Status::Visible);
        assert!(sim.entries[159].status.is_problem());
        // monotone: once problem, stays problem
        let first_problem = sim
            .entries
            .iter()
            .position(|e| e.status.is_problem())
            .unwrap();
        assert!(sim.entries[first_problem..]
            .iter()
            .all(|e| e.status.is_problem()));
    }

    #[test]
    fn codex_shortens_before_omitting_and_caps_1024() {
        let skills: Vec<Skill> = (0..60)
            .map(|i| skill(&format!("s{i}"), "y".repeat(2000)))
            .collect();
        let sim = simulate(&skills, Agent::Codex, Some(200_000));
        assert_eq!(sim.budget_tokens, 4000);
        assert!(sim.entries.iter().all(|e| e.visible_chars <= 1024));
        assert!(sim.count(Status::Shortened) > 0);
        assert!(sim.used_tokens <= sim.budget_tokens + 200);
    }

    #[test]
    fn codex_unknown_context_budget_8000_chars() {
        let sim = simulate(&[skill("a", "hi".into())], Agent::Codex, None);
        assert_eq!(sim.budget_tokens, 2000); // 8000 chars / 4
    }

    #[test]
    fn frontmatter_folded_and_when_to_use() {
        let md = "---\nname: pdf-tools\ndescription: >\n  Extract text from PDFs\n  and merge files.\nwhen_to_use: \"when user mentions invoice\"\n---\n# Body\n";
        let s = parse_skill_md(md, "fallback", Path::new("/x/SKILL.md"), "t");
        assert_eq!(s.name, "pdf-tools");
        assert!(s.description.contains("Extract text from PDFs and merge"));
        assert_eq!(s.when_to_use, "when user mentions invoice");
        assert!(s.listing_text().contains("invoice"));
    }

    #[test]
    fn frontmatter_quoted_escapes_match_skill_validate() {
        // describe must read the same description `skill validate`
        // measures: YAML escapes and trailing comments decoded.
        let md = "---\nname: demo-skill\ndescription: 'Use when it''s demo time.' # note\nwhen_to_use: \"say \\\"hi\\\" \\u4e2d\\u6587\"\n---\n# Body\n";
        let s = parse_skill_md(md, "fallback", Path::new("/x/SKILL.md"), "t");
        assert_eq!(s.description, "Use when it's demo time.");
        assert_eq!(s.when_to_use, "say \"hi\" 中文");
    }

    #[test]
    fn duplicates_case_insensitive() {
        let d = duplicate_names(["Deploy", "deploy", "other"].into_iter());
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].1, 2);
    }

    #[test]
    fn mcp_five_dialects() {
        let p = Path::new("/proj/.mcp.json");
        let s = parse_mcp_config(
            r#"{"mcpServers":{"fs":{"command":"npx","args":["-y","srv"],"env":{"A":"1"}}}}"#,
            p,
        );
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].dialect, "claude-project");
        assert_eq!(s[0].env_keys, 1);

        let s = parse_mcp_config(
            r#"{"mcpServers":{"a":{"url":"https://x/mcp"}},"projects":{"/p":{"mcpServers":{"b":{"command":"node"}}}}}"#,
            Path::new("/home/u/.claude.json"),
        );
        assert_eq!(s.len(), 2);

        let s = parse_mcp_config(
            r#"{"mcpServers":{"c":{"command":"uvx"}}}"#,
            Path::new("/proj/.cursor/mcp.json"),
        );
        assert_eq!(s[0].dialect, "cursor");

        let s = parse_mcp_config(
            r#"{"servers":{"d":{"type":"stdio","command":"python","args":["s.py"]}}}"#,
            Path::new("/proj/.vscode/mcp.json"),
        );
        assert_eq!(s[0].dialect, "vscode");
        assert_eq!(s[0].command.as_deref(), Some("python"));

        let toml = "[mcp_servers.docs]\ncommand = \"npx\"\nargs = [\"-y\", \"docs-mcp\"]\nenabled = true\n\n[mcp_servers.docs.env]\nKEY = \"secret\"\n\n[mcp_servers.remote]\nurl = \"https://example.com/mcp\"\n";
        let s = parse_mcp_config(toml, Path::new("/home/u/.codex/config.toml"));
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].name, "docs");
        assert_eq!(s[0].args.len(), 2);
        assert_eq!(s[0].env_keys, 1);
        assert_eq!(s[1].url.as_deref(), Some("https://example.com/mcp"));
    }

    #[test]
    fn stress_survival_ceiling() {
        let target = skill("mine", "z".repeat(300));
        let (rows, ceiling) = stress(
            &target,
            &[0, 15, 60, 300],
            400,
            Agent::ClaudeCode,
            Some(200_000),
        );
        assert_eq!(rows[0].status, Status::Visible);
        assert!(rows[3].status.is_problem());
        let c = ceiling.expect("some ceiling");
        assert!((5..300).contains(&c), "ceiling {c}");
    }

    #[test]
    fn context_parse() {
        assert_eq!(parse_context("200k").unwrap(), Some(200_000));
        assert_eq!(parse_context("1m").unwrap(), Some(1_000_000));
        assert_eq!(parse_context("unknown").unwrap(), None);
        assert!(parse_context("banana").is_err());
    }

    #[test]
    fn redaction_facts_never_carry_values() {
        let f = url_facts("https://user:secret@host.example/mcp?token=abc&x=1#frag");
        assert_eq!(f.scheme, Some("https"));
        assert!(f.has_credentials);
        assert_eq!(f.query_params, 2);
        assert!(f.has_fragment);
        assert_eq!(url_facts("ftp://host/x").scheme, None);
        assert_eq!(command_launcher("/usr/local/bin/npx"), Some("npx"));
        assert_eq!(command_launcher("C:\\tools\\node.exe"), Some("node"));
        assert_eq!(command_launcher("/opt/secret-token-123/run.sh"), None);
        assert_eq!(command_launcher("my-custom-server"), None);
    }

    #[test]
    fn malformed_config_is_an_error_not_empty() {
        assert!(parse_mcp_config_checked("{bad", Path::new("/p/.mcp.json")).is_err());
        assert!(parse_mcp_config_checked("{}", Path::new("/p/.mcp.json")).is_ok());
        // per-project dialect must not embed the project path
        let s = parse_mcp_config(
            r#"{"projects":{"/private/proj":{"mcpServers":{"b":{"command":"node"}}}}}"#,
            Path::new("/home/u/.claude.json"),
        );
        assert_eq!(s[0].dialect, "claude-home-project");
    }

    #[test]
    fn token_estimate_cjk_heavier() {
        assert!(est_tokens("中文中文中文中文") > est_tokens("abcdefgh"));
    }
}
