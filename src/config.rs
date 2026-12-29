//! Team config: `pipefit.toml` rule suppression / severity
//! overrides for `skill validate` and `skill pack`.
//!
//! A team that has reviewed a finding can record that decision
//! next to the code instead of re-arguing it in every review:
//!
//! ```toml
//! [skill]
//! strict = true
//!
//! [[skill.rules]]
//! code = "PF-SKILL-W028"
//! action = "off"            # off | error | warning | info
//! reason = "Legacy skill, split scheduled for Q3"
//! expires = "2026-09-30"    # optional; after this date it lapses
//! paths = ["skills/legacy"] # optional skill-dir scope
//! files = ["references/"]   # optional finding-file scope
//! ```
//!
//! Ground rules, enforced as config errors (exit 2) rather than
//! silent no-ops: every entry needs a non-empty `reason`; codes
//! must exist; unknown keys/sections are rejected; safety and
//! loading-critical codes (`skill::is_protected_code`) cannot be
//! suppressed or downgraded. An expired entry stops applying and
//! the finding resurfaces at its original severity, with a
//! notice; an entry that matches nothing is reported as stale.
//! Suppressed findings stay visible in every report format,
//! marked with the reason — they only stop counting toward the
//! gate. See docs/team-config.md.
//!
//! The parser is a deliberately small TOML subset (tables,
//! array-of-tables, strings, booleans, string arrays, comments)
//! so the zero-dependency promise holds; anything outside the
//! subset is an error naming the line, never a guess.

use crate::skill::{is_known_code, is_protected_code, ConfigMark, Severity, Validation};
use std::path::{Path, PathBuf};

pub const CONFIG_NAME: &str = "pipefit.toml";
/// Entries expiring within this many days earn a heads-up notice.
const EXPIRING_SOON_DAYS: i64 = 30;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RuleAction {
    Off,
    Error,
    Warning,
    Info,
}

impl RuleAction {
    fn severity(&self) -> Option<Severity> {
        match self {
            RuleAction::Off => None,
            RuleAction::Error => Some(Severity::Error),
            RuleAction::Warning => Some(Severity::Warning),
            RuleAction::Info => Some(Severity::Info),
        }
    }
}

#[derive(Debug, Clone)]
pub struct RuleEntry {
    pub code: String,
    pub action: RuleAction,
    pub reason: String,
    pub expires: Option<String>,
    pub paths: Vec<String>,
    pub files: Vec<String>,
    /// 1-based line of the `[[skill.rules]]` header, for notices.
    pub line: usize,
    /// Set when the entry changed at least one finding this run.
    pub matched: bool,
    /// Set when a validated dir fell inside the entry's path
    /// scope, so "matched nothing" is meaningful for this run.
    pub in_scope: bool,
}

#[derive(Debug, Clone)]
pub struct TeamConfig {
    pub path: PathBuf,
    pub strict: bool,
    pub rules: Vec<RuleEntry>,
}

/// One config-health notice (expired / expiring / unused entry),
/// rendered consistently in human, JSON, SARIF and GitHub
/// annotation output.
#[derive(Debug, Clone)]
pub struct ConfigNotice {
    pub kind: &'static str, // "expired" | "expiring" | "unused"
    pub code: String,
    pub config_path: String,
    pub message: String,
    pub message_zh: String,
}

/// Bilingual config error; the caller prints one language and
/// exits 2. A broken config never degrades into "no config".
#[derive(Debug)]
pub struct ConfigError {
    pub en: String,
    pub zh: String,
}

fn err(en: String, zh: String) -> ConfigError {
    ConfigError { en, zh }
}

/// Walk up from the skill folder looking for `pipefit.toml`;
/// the nearest one wins. Returns the path as discovered
/// (absolute when the folder canonicalizes).
pub fn discover(dir: &Path) -> Option<PathBuf> {
    let start = std::fs::canonicalize(dir).unwrap_or_else(|_| {
        if dir.is_absolute() {
            dir.to_path_buf()
        } else {
            std::env::current_dir()
                .map(|cwd| cwd.join(dir))
                .unwrap_or_else(|_| dir.to_path_buf())
        }
    });
    let mut cur: Option<&Path> = Some(&start);
    while let Some(d) = cur {
        let candidate = d.join(CONFIG_NAME);
        if candidate.is_file() {
            return Some(candidate);
        }
        cur = d.parent();
    }
    None
}

pub fn load(path: &Path) -> Result<TeamConfig, ConfigError> {
    let text = std::fs::read_to_string(path).map_err(|e| {
        err(
            format!("cannot read team config {}: {}", path.display(), e),
            format!("无法读取团队配置 {}：{}", path.display(), e),
        )
    })?;
    parse(&text, path)
}

/// Today's date (UTC) as `YYYY-MM-DD`, for expiry checks.
/// `PIPEFIT_TODAY=YYYY-MM-DD` pins it (reproducible CI runs and
/// tests); a malformed pin is an error, never silently ignored.
pub fn today() -> Result<String, ConfigError> {
    if let Ok(pinned) = std::env::var("PIPEFIT_TODAY") {
        if valid_date(&pinned) {
            return Ok(pinned);
        }
        return Err(err(
            format!(
                "PIPEFIT_TODAY must be a real YYYY-MM-DD date, got `{}`",
                pinned
            ),
            format!(
                "PIPEFIT_TODAY 必须是真实存在的 YYYY-MM-DD 日期，拿到的是 `{}`",
                pinned
            ),
        ));
    }
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    Ok(civil_from_days(secs.div_euclid(86_400)))
}

/// Strict `YYYY-MM-DD` shape and a date that exists.
pub fn valid_date(value: &str) -> bool {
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
    let num = |range: std::ops::Range<usize>| value[range].parse::<u32>().ok();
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

/// Days since 1970-01-01 for a valid `YYYY-MM-DD` (civil-date
/// algorithm, Howard Hinnant's days_from_civil).
fn days_from_civil(date: &str) -> i64 {
    let year: i64 = date[0..4].parse().unwrap_or(1970);
    let month: i64 = date[5..7].parse().unwrap_or(1);
    let day: i64 = date[8..10].parse().unwrap_or(1);
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Inverse of `days_from_civil`, formatted `YYYY-MM-DD`.
fn civil_from_days(days: i64) -> String {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { y + 1 } else { y };
    format!("{:04}-{:02}-{:02}", year, month, day)
}

fn normalize_path(s: &str) -> String {
    let mut out = s.replace('\\', "/");
    while let Some(rest) = out.strip_prefix("./") {
        out = rest.to_string();
    }
    while out.len() > 1 && out.ends_with('/') {
        out.pop();
    }
    out
}

/// Prefix match on a path boundary: `skills/legacy` covers
/// `skills/legacy` and `skills/legacy/x`, not `skills/legacy2`.
fn path_covers(scope: &str, candidate: &str) -> bool {
    let scope = normalize_path(scope);
    let candidate = normalize_path(candidate);
    if scope.is_empty() || scope == "." {
        return true;
    }
    candidate == scope
        || candidate
            .strip_prefix(&scope)
            .map(|rest| rest.starts_with('/'))
            .unwrap_or(false)
}

impl TeamConfig {
    fn entry_active(entry: &RuleEntry, today: &str) -> bool {
        match &entry.expires {
            Some(expires) => expires.as_str() >= today,
            None => true,
        }
    }

    /// Candidate spellings of the skill dir for `paths` matching:
    /// as given, canonical absolute, and relative to the config
    /// file's folder (so `paths = ["skills/legacy"]` in a repo
    /// root config matches however the dir was spelled).
    fn dir_candidates(&self, dir: &Path) -> Vec<String> {
        let mut out = vec![dir.display().to_string()];
        if let Ok(canon) = std::fs::canonicalize(dir) {
            out.push(canon.display().to_string());
            if let Some(parent) = self.path.parent() {
                if let Ok(parent_canon) = std::fs::canonicalize(parent) {
                    if let Ok(rel) = canon.strip_prefix(&parent_canon) {
                        out.push(rel.display().to_string());
                    }
                }
            }
        }
        out
    }

    fn entry_covers_dir(entry: &RuleEntry, candidates: &[String]) -> bool {
        entry.paths.is_empty()
            || entry
                .paths
                .iter()
                .any(|scope| candidates.iter().any(|c| path_covers(scope, c)))
    }

    /// Apply active entries to one validation, in config order;
    /// the first entry matching a finding decides it.
    pub fn apply(&mut self, dir: &Path, validation: &mut Validation, today: &str) {
        let candidates = self.dir_candidates(dir);
        for entry in &mut self.rules {
            if Self::entry_covers_dir(entry, &candidates) {
                entry.in_scope = true;
            }
        }
        for finding in &mut validation.findings {
            for entry in &mut self.rules {
                if entry.code != finding.code
                    || !Self::entry_active(entry, today)
                    || !Self::entry_covers_dir(entry, &candidates)
                    || !(entry.files.is_empty()
                        || entry
                            .files
                            .iter()
                            .any(|scope| path_covers(scope, &finding.file)))
                {
                    continue;
                }
                entry.matched = true;
                match entry.action.severity() {
                    None => {
                        finding.config = Some(ConfigMark {
                            suppressed: true,
                            original_severity: None,
                            reason: entry.reason.clone(),
                            expires: entry.expires.clone(),
                        });
                    }
                    Some(severity) => {
                        let original = if severity == finding.severity {
                            None
                        } else {
                            Some(finding.severity.clone())
                        };
                        finding.severity = severity;
                        finding.config = Some(ConfigMark {
                            suppressed: false,
                            original_severity: original,
                            reason: entry.reason.clone(),
                            expires: entry.expires.clone(),
                        });
                    }
                }
                break;
            }
        }
    }

    /// Config-health notices after a run: expired entries (they
    /// no longer apply), entries expiring soon, and active
    /// in-scope entries that matched nothing (stale config).
    pub fn notices(&self, today: &str) -> Vec<ConfigNotice> {
        let mut out = Vec::new();
        let config_path = self.path.display().to_string();
        for entry in &self.rules {
            if let Some(expires) = &entry.expires {
                if expires.as_str() < today {
                    out.push(ConfigNotice {
                        kind: "expired",
                        code: entry.code.clone(),
                        config_path: config_path.clone(),
                        message: format!(
                            "team config entry for {} expired on {} ({} line {}); it no longer applies — renew it with a fresh reason or remove it",
                            entry.code, expires, config_path, entry.line
                        ),
                        message_zh: format!(
                            "团队配置中 {} 的条目已于 {} 过期（{} 第 {} 行），不再生效——请带着新理由续期或删掉它",
                            entry.code, expires, config_path, entry.line
                        ),
                    });
                    continue;
                }
                let days_left = days_from_civil(expires) - days_from_civil(today);
                if days_left <= EXPIRING_SOON_DAYS {
                    out.push(ConfigNotice {
                        kind: "expiring",
                        code: entry.code.clone(),
                        config_path: config_path.clone(),
                        message: format!(
                            "team config entry for {} expires on {} ({} day(s) left, {} line {}); after that the finding resurfaces",
                            entry.code, expires, days_left, config_path, entry.line
                        ),
                        message_zh: format!(
                            "团队配置中 {} 的条目将于 {} 过期（还剩 {} 天，{} 第 {} 行），过期后该诊断会重新出现",
                            entry.code, expires, days_left, config_path, entry.line
                        ),
                    });
                }
            }
            if Self::entry_active(entry, today) && entry.in_scope && !entry.matched {
                out.push(ConfigNotice {
                    kind: "unused",
                    code: entry.code.clone(),
                    config_path: config_path.clone(),
                    message: format!(
                        "team config entry for {} matched no finding in this run ({} line {}); remove it if the issue is fixed",
                        entry.code, config_path, entry.line
                    ),
                    message_zh: format!(
                        "团队配置中 {} 的条目本次没有匹配到任何诊断（{} 第 {} 行）；问题已修好就删掉它",
                        entry.code, config_path, entry.line
                    ),
                });
            }
        }
        out
    }
}

// ---------- TOML subset parser ----------

#[derive(Debug, Clone, PartialEq)]
enum Value {
    Str(String),
    Bool(bool),
    StrArray(Vec<String>),
}

impl Value {
    fn kind(&self) -> &'static str {
        match self {
            Value::Str(_) => "string",
            Value::Bool(_) => "boolean",
            Value::StrArray(_) => "array of strings",
        }
    }
    fn kind_zh(&self) -> &'static str {
        match self {
            Value::Str(_) => "字符串",
            Value::Bool(_) => "布尔值",
            Value::StrArray(_) => "字符串数组",
        }
    }
}

fn line_err(path: &Path, line: usize, en: String, zh: String) -> ConfigError {
    err(
        format!("team config {} line {}: {}", path.display(), line, en),
        format!("团队配置 {} 第 {} 行：{}", path.display(), line, zh),
    )
}

/// Strip a `#` comment that sits outside any string.
fn strip_comment(line: &str) -> &str {
    let bytes = line.as_bytes();
    let mut in_basic = false;
    let mut in_literal = false;
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' if in_basic => i += 1,
            b'"' if !in_literal => in_basic = !in_basic,
            b'\'' if !in_basic => in_literal = !in_literal,
            b'#' if !in_basic && !in_literal => return &line[..i],
            _ => {}
        }
        i += 1;
    }
    line
}

/// Net `[` minus `]` outside strings, for multi-line arrays.
/// Table headers are handled before this is consulted.
fn bracket_delta(s: &str) -> i32 {
    let bytes = s.as_bytes();
    let mut in_basic = false;
    let mut in_literal = false;
    let mut delta = 0i32;
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' if in_basic => i += 1,
            b'"' if !in_literal => in_basic = !in_basic,
            b'\'' if !in_basic => in_literal = !in_literal,
            b'[' if !in_basic && !in_literal => delta += 1,
            b']' if !in_basic && !in_literal => delta -= 1,
            _ => {}
        }
        i += 1;
    }
    delta
}

fn parse_basic_string(s: &str, path: &Path, line: usize) -> Result<(String, usize), ConfigError> {
    // s starts with `"`; returns the value and bytes consumed.
    let mut out = String::new();
    let mut chars = s.char_indices();
    chars.next(); // opening quote
    while let Some((i, c)) = chars.next() {
        match c {
            '"' => return Ok((out, i + 1)),
            '\\' => {
                let Some((_, esc)) = chars.next() else {
                    break;
                };
                match esc {
                    '"' => out.push('"'),
                    '\\' => out.push('\\'),
                    'n' => out.push('\n'),
                    't' => out.push('\t'),
                    'r' => out.push('\r'),
                    'u' => {
                        let hex: String = chars.by_ref().take(4).map(|(_, c)| c).collect();
                        let code = u32::from_str_radix(&hex, 16).ok();
                        match code.and_then(char::from_u32) {
                            Some(c) if hex.len() == 4 => out.push(c),
                            _ => {
                                return Err(line_err(
                                    path,
                                    line,
                                    format!("invalid \\u escape `{}`", hex),
                                    format!("无效的 \\u 转义 `{}`", hex),
                                ))
                            }
                        }
                    }
                    other => {
                        return Err(line_err(
                            path,
                            line,
                            format!("unsupported escape `\\{}` in string", other),
                            format!("字符串中不支持的转义 `\\{}`", other),
                        ))
                    }
                }
            }
            _ => out.push(c),
        }
    }
    Err(line_err(
        path,
        line,
        "unterminated string".to_string(),
        "字符串没有闭合".to_string(),
    ))
}

fn parse_value(s: &str, path: &Path, line: usize) -> Result<Value, ConfigError> {
    let s = s.trim();
    if let Some(rest) = s.strip_prefix('"') {
        let (value, consumed) = parse_basic_string(s, path, line)?;
        let _ = rest;
        if !s[consumed..].trim().is_empty() {
            return Err(line_err(
                path,
                line,
                format!(
                    "trailing characters after string: `{}`",
                    s[consumed..].trim()
                ),
                format!("字符串后有多余字符：`{}`", s[consumed..].trim()),
            ));
        }
        return Ok(Value::Str(value));
    }
    if let Some(rest) = s.strip_prefix('\'') {
        return match rest.find('\'') {
            Some(end) if rest[end + 1..].trim().is_empty() => {
                Ok(Value::Str(rest[..end].to_string()))
            }
            _ => Err(line_err(
                path,
                line,
                "unterminated literal string".to_string(),
                "字面字符串没有闭合".to_string(),
            )),
        };
    }
    if s == "true" || s == "false" {
        return Ok(Value::Bool(s == "true"));
    }
    if let Some(inner) = s.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
        let mut items = Vec::new();
        let mut rest = inner.trim();
        while !rest.is_empty() {
            if rest.starts_with('"') {
                let (value, consumed) = parse_basic_string(rest, path, line)?;
                items.push(value);
                rest = rest[consumed..].trim();
            } else if let Some(lit) = rest.strip_prefix('\'') {
                match lit.find('\'') {
                    Some(end) => {
                        items.push(lit[..end].to_string());
                        rest = lit[end + 1..].trim();
                    }
                    None => {
                        return Err(line_err(
                            path,
                            line,
                            "unterminated literal string in array".to_string(),
                            "数组中字面字符串没有闭合".to_string(),
                        ))
                    }
                }
            } else {
                return Err(line_err(
                    path,
                    line,
                    "arrays may only contain strings".to_string(),
                    "数组里只能放字符串".to_string(),
                ));
            }
            if let Some(after_comma) = rest.strip_prefix(',') {
                rest = after_comma.trim();
            } else if !rest.is_empty() {
                return Err(line_err(
                    path,
                    line,
                    "expected `,` between array items".to_string(),
                    "数组元素之间应有 `,`".to_string(),
                ));
            }
        }
        return Ok(Value::StrArray(items));
    }
    Err(line_err(
        path,
        line,
        format!(
            "unsupported value `{}` (strings, booleans and string arrays only)",
            s
        ),
        format!("不支持的值 `{}`（只支持字符串、布尔值与字符串数组）", s),
    ))
}

#[derive(PartialEq)]
enum Section {
    Top,
    Skill,
    Rule(usize), // index into raw rules
}

#[derive(Default)]
struct RawRule {
    line: usize,
    code: Option<String>,
    action: Option<String>,
    reason: Option<String>,
    expires: Option<String>,
    paths: Option<Vec<String>>,
    files: Option<Vec<String>>,
    seen_keys: Vec<String>,
}

pub fn parse(text: &str, path: &Path) -> Result<TeamConfig, ConfigError> {
    // Windows editors often save a UTF-8 BOM; it is not content
    // (same rule as every other user file pipefit reads).
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut strict = false;
    let mut strict_seen = false;
    let mut raw_rules: Vec<RawRule> = Vec::new();
    let mut section = Section::Top;

    // Join physical lines into logical ones so arrays may span
    // lines; each logical line keeps its first line number.
    let physical: Vec<&str> = text.lines().collect();
    let mut logical: Vec<(usize, String)> = Vec::new();
    let mut i = 0;
    while i < physical.len() {
        let start = i + 1;
        let mut buf = strip_comment(physical[i]).trim().to_string();
        i += 1;
        // A `key = [` opener with unclosed brackets continues.
        while buf.contains('=') && bracket_delta(&buf) > 0 && i < physical.len() {
            buf.push(' ');
            buf.push_str(strip_comment(physical[i]).trim());
            i += 1;
        }
        if buf.contains('=') && bracket_delta(&buf) > 0 {
            return Err(line_err(
                path,
                start,
                "unterminated array".to_string(),
                "数组没有闭合".to_string(),
            ));
        }
        if !buf.is_empty() {
            logical.push((start, buf));
        }
    }

    for (line, text_line) in &logical {
        let line = *line;
        let t = text_line.trim();
        if let Some(inner) = t.strip_prefix("[[").and_then(|r| r.strip_suffix("]]")) {
            if inner.trim() == "skill.rules" {
                raw_rules.push(RawRule {
                    line,
                    ..RawRule::default()
                });
                section = Section::Rule(raw_rules.len() - 1);
            } else {
                return Err(line_err(
                    path,
                    line,
                    format!(
                        "unknown table `[[{}]]` (only [[skill.rules]] exists)",
                        inner.trim()
                    ),
                    format!("未知表 `[[{}]]`（只有 [[skill.rules]]）", inner.trim()),
                ));
            }
            continue;
        }
        if let Some(inner) = t.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
            if inner.trim() == "skill" {
                section = Section::Skill;
            } else {
                return Err(line_err(
                    path,
                    line,
                    format!("unknown table `[{}]` (only [skill] exists)", inner.trim()),
                    format!("未知表 `[{}]`（只有 [skill]）", inner.trim()),
                ));
            }
            continue;
        }
        let Some((key, value_text)) = t.split_once('=') else {
            return Err(line_err(
                path,
                line,
                format!("expected `key = value`, got `{}`", t),
                format!("应为 `键 = 值`，拿到的是 `{}`", t),
            ));
        };
        let key = key.trim();
        if key.is_empty()
            || !key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            return Err(line_err(
                path,
                line,
                format!("invalid key `{}`", key),
                format!("无效的键 `{}`", key),
            ));
        }
        let value = parse_value(value_text, path, line)?;
        match &section {
            Section::Top => {
                return Err(line_err(
                    path,
                    line,
                    format!(
                        "key `{}` sits outside any table; put gate settings under [skill] and rule entries under [[skill.rules]]",
                        key
                    ),
                    format!(
                        "键 `{}` 不在任何表内；门禁设置放 [skill]，规则条目放 [[skill.rules]]",
                        key
                    ),
                ));
            }
            Section::Skill => {
                if key != "strict" {
                    return Err(line_err(
                        path,
                        line,
                        format!("unknown [skill] key `{}` (only `strict` exists)", key),
                        format!("[skill] 未知键 `{}`（只有 `strict`）", key),
                    ));
                }
                if strict_seen {
                    return Err(line_err(
                        path,
                        line,
                        "duplicate `strict` key".to_string(),
                        "`strict` 键重复".to_string(),
                    ));
                }
                strict_seen = true;
                match value {
                    Value::Bool(b) => strict = b,
                    other => {
                        return Err(line_err(
                            path,
                            line,
                            format!("`strict` must be a boolean, got {}", other.kind()),
                            format!("`strict` 必须是布尔值，拿到的是{}", other.kind_zh()),
                        ))
                    }
                }
            }
            Section::Rule(idx) => {
                let raw = &mut raw_rules[*idx];
                if raw.seen_keys.iter().any(|k| k == key) {
                    return Err(line_err(
                        path,
                        line,
                        format!("duplicate key `{}` in one [[skill.rules]] entry", key),
                        format!("同一 [[skill.rules]] 条目里键 `{}` 重复", key),
                    ));
                }
                raw.seen_keys.push(key.to_string());
                let want_str = |value: Value| -> Result<String, ConfigError> {
                    match value {
                        Value::Str(s) => Ok(s),
                        other => Err(line_err(
                            path,
                            line,
                            format!("`{}` must be a string, got {}", key, other.kind()),
                            format!("`{}` 必须是字符串，拿到的是{}", key, other.kind_zh()),
                        )),
                    }
                };
                let want_array = |value: Value| -> Result<Vec<String>, ConfigError> {
                    match value {
                        Value::StrArray(items) => Ok(items),
                        other => Err(line_err(
                            path,
                            line,
                            format!(
                                "`{}` must be an array of strings, got {}",
                                key,
                                other.kind()
                            ),
                            format!("`{}` 必须是字符串数组，拿到的是{}", key, other.kind_zh()),
                        )),
                    }
                };
                match key {
                    "code" => raw.code = Some(want_str(value)?),
                    "action" => raw.action = Some(want_str(value)?),
                    "reason" => raw.reason = Some(want_str(value)?),
                    "expires" => raw.expires = Some(want_str(value)?),
                    "paths" => raw.paths = Some(want_array(value)?),
                    "files" => raw.files = Some(want_array(value)?),
                    _ => {
                        return Err(line_err(
                            path,
                            line,
                            format!(
                                "unknown [[skill.rules]] key `{}` (code, action, reason, expires, paths, files)",
                                key
                            ),
                            format!(
                                "[[skill.rules]] 未知键 `{}`（可用：code、action、reason、expires、paths、files）",
                                key
                            ),
                        ))
                    }
                }
            }
        }
    }

    let mut rules: Vec<RuleEntry> = Vec::new();
    for raw in raw_rules {
        let missing = |field: &str, field_zh: &str| {
            line_err(
                path,
                raw.line,
                format!("[[skill.rules]] entry is missing `{}`", field),
                format!("[[skill.rules]] 条目缺少 `{}`（{}）", field, field_zh),
            )
        };
        let code = raw.code.ok_or_else(|| missing("code", "规则编号"))?;
        if !is_known_code(&code) {
            return Err(line_err(
                path,
                raw.line,
                format!(
                    "unknown rule code `{}` (see docs/skill-lint-rules.md for the registry)",
                    code
                ),
                format!(
                    "未知规则编号 `{}`（注册表见 docs/skill-lint-rules.md）",
                    code
                ),
            ));
        }
        let action_text = raw.action.ok_or_else(|| missing("action", "动作"))?;
        let action = match action_text.as_str() {
            "off" => RuleAction::Off,
            "error" => RuleAction::Error,
            "warning" => RuleAction::Warning,
            "info" => RuleAction::Info,
            other => {
                return Err(line_err(
                    path,
                    raw.line,
                    format!(
                        "action must be off, error, warning or info, got `{}`",
                        other
                    ),
                    format!(
                        "action 只能是 off、error、warning 或 info，拿到的是 `{}`",
                        other
                    ),
                ))
            }
        };
        if is_protected_code(&code) && action != RuleAction::Error {
            return Err(line_err(
                path,
                raw.line,
                format!(
                    "{} cannot be suppressed or downgraded (loading/safety-critical); fix the finding instead",
                    code
                ),
                format!(
                    "{} 不能被抑制或降级（关乎加载与安全）；请直接修掉该诊断",
                    code
                ),
            ));
        }
        let reason = raw.reason.ok_or_else(|| missing("reason", "理由"))?;
        if reason.trim().is_empty() {
            return Err(line_err(
                path,
                raw.line,
                format!(
                    "entry for {} needs a non-empty `reason` — the next reader must see why the team accepted this",
                    code
                ),
                format!(
                    "{} 的条目需要非空 `reason`——让后来的人看懂团队为什么接受它",
                    code
                ),
            ));
        }
        if let Some(expires) = &raw.expires {
            if !valid_date(expires) {
                return Err(line_err(
                    path,
                    raw.line,
                    format!("expires must be a real YYYY-MM-DD date, got `{}`", expires),
                    format!(
                        "expires 必须是真实存在的 YYYY-MM-DD 日期，拿到的是 `{}`",
                        expires
                    ),
                ));
            }
        }
        let paths = raw.paths.unwrap_or_default();
        let files = raw.files.unwrap_or_default();
        for scope in paths.iter().chain(files.iter()) {
            if scope.trim().is_empty() {
                return Err(line_err(
                    path,
                    raw.line,
                    "paths/files entries must not be empty".to_string(),
                    "paths/files 条目不能为空字符串".to_string(),
                ));
            }
        }
        if rules
            .iter()
            .any(|r: &RuleEntry| r.code == code && r.paths == paths && r.files == files)
        {
            return Err(line_err(
                path,
                raw.line,
                format!(
                    "duplicate entry for {} with the same paths/files scope; merge them",
                    code
                ),
                format!("{} 有同 paths/files 范围的重复条目，请合并", code),
            ));
        }
        rules.push(RuleEntry {
            code,
            action,
            reason,
            expires: raw.expires,
            paths,
            files,
            line: raw.line,
            matched: false,
            in_scope: false,
        });
    }

    Ok(TeamConfig {
        path: path.to_path_buf(),
        strict,
        rules,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skill::{Finding, RuleSource, Severity};

    fn cfg(text: &str) -> Result<TeamConfig, ConfigError> {
        parse(text, Path::new("pipefit.toml"))
    }

    fn finding(code: &'static str, severity: Severity, file: &str) -> Finding {
        Finding {
            severity,
            code,
            file: file.to_string(),
            message: "m".to_string(),
            message_zh: "m".to_string(),
            fix: "f",
            fix_zh: "f",
            docs: "d",
            source: RuleSource {
                kind: "advisory",
                url: None,
                host: None,
                checked: "skill-lint/1",
                affects_loading: false,
            },
            config: None,
        }
    }

    fn validation(findings: Vec<Finding>) -> Validation {
        Validation {
            name: Some("x".to_string()),
            description: None,
            findings,
            files: Vec::new(),
        }
    }

    #[test]
    fn parses_strict_and_rules_with_comments_and_arrays() {
        let c = cfg(
            "# team decisions\n[skill]\nstrict = true # gate\n\n[[skill.rules]]\ncode = \"PF-SKILL-W028\"\naction = \"off\"\nreason = \"legacy # not a comment\"\nexpires = \"2027-01-31\"\npaths = [\n  \"skills/legacy\",\n  'skills/old',\n]\n",
        )
        .unwrap();
        assert!(c.strict);
        assert_eq!(c.rules.len(), 1);
        assert_eq!(c.rules[0].reason, "legacy # not a comment");
        assert_eq!(c.rules[0].paths, vec!["skills/legacy", "skills/old"]);
        assert_eq!(c.rules[0].line, 5);
    }

    #[test]
    fn utf8_bom_is_not_content() {
        // Windows Notepad/PowerShell save pipefit.toml with a BOM;
        // it must parse exactly like the same file without one.
        let c = cfg("\u{feff}[skill]\nstrict = true\n").unwrap();
        assert!(c.strict);
        let c = cfg("\u{feff}[[skill.rules]]\ncode = \"PF-SKILL-W028\"\naction = \"off\"\nreason = \"legacy\"\n")
            .unwrap();
        assert_eq!(c.rules.len(), 1);
    }

    #[test]
    fn rejects_unknown_code_key_and_missing_reason() {
        let bad_code =
            cfg("[[skill.rules]]\ncode = \"PF-SKILL-W999\"\naction = \"off\"\nreason = \"x\"\n");
        assert!(bad_code.unwrap_err().en.contains("unknown rule code"));
        let bad_key = cfg("[skill]\nstrictt = true\n");
        assert!(bad_key.unwrap_err().en.contains("unknown [skill] key"));
        let no_reason = cfg("[[skill.rules]]\ncode = \"PF-SKILL-W028\"\naction = \"off\"\n");
        assert!(no_reason.unwrap_err().en.contains("missing `reason`"));
        let blank_reason =
            cfg("[[skill.rules]]\ncode = \"PF-SKILL-W028\"\naction = \"off\"\nreason = \"  \"\n");
        assert!(blank_reason.unwrap_err().en.contains("non-empty"));
        let top_key = cfg("strict = true\n");
        assert!(top_key.unwrap_err().en.contains("outside any table"));
    }

    #[test]
    fn protected_codes_cannot_be_suppressed_or_downgraded() {
        for code in ["PF-SKILL-E043", "PF-SKILL-E011", "PF-SKILL-E002"] {
            let text = format!(
                "[[skill.rules]]\ncode = \"{}\"\naction = \"off\"\nreason = \"x\"\n",
                code
            );
            assert!(
                cfg(&text).unwrap_err().en.contains("cannot be suppressed"),
                "{code}"
            );
        }
        // Restating error is harmless and allowed.
        assert!(cfg(
            "[[skill.rules]]\ncode = \"PF-SKILL-E043\"\naction = \"error\"\nreason = \"keep loud\"\n"
        )
        .is_ok());
    }

    #[test]
    fn duplicate_scope_and_bad_dates_are_errors() {
        let dup = "[[skill.rules]]\ncode = \"PF-SKILL-W028\"\naction = \"off\"\nreason = \"a\"\n[[skill.rules]]\ncode = \"PF-SKILL-W028\"\naction = \"warning\"\nreason = \"b\"\n";
        assert!(cfg(dup).unwrap_err().en.contains("duplicate entry"));
        let bad_date = "[[skill.rules]]\ncode = \"PF-SKILL-W028\"\naction = \"off\"\nreason = \"a\"\nexpires = \"2027-02-30\"\n";
        assert!(cfg(bad_date).unwrap_err().en.contains("real YYYY-MM-DD"));
    }

    #[test]
    fn apply_suppresses_overrides_and_scopes() {
        let mut c = cfg(
            "[[skill.rules]]\ncode = \"PF-SKILL-W028\"\naction = \"off\"\nreason = \"legacy\"\npaths = [\"skills/legacy\"]\n[[skill.rules]]\ncode = \"PF-SKILL-W033\"\naction = \"error\"\nreason = \"orphans bite us\"\nfiles = [\"references/\"]\n",
        )
        .unwrap();
        let mut v = validation(vec![
            finding("PF-SKILL-W028", Severity::Warning, "SKILL.md"),
            finding("PF-SKILL-W033", Severity::Warning, "references/old.md"),
            finding("PF-SKILL-W033", Severity::Warning, "assets/old.md"),
        ]);
        c.apply(Path::new("skills/legacy"), &mut v, "2026-12-29");
        assert_eq!(v.suppressed(), 1);
        assert_eq!(v.warnings(), 1); // assets orphan stays a warning
        assert_eq!(v.errors(), 1); // references orphan upgraded
        let mark = v.findings[1].config.as_ref().unwrap();
        assert_eq!(mark.original_severity, Some(Severity::Warning));
        assert!(c.rules.iter().all(|r| r.matched));

        // Out-of-scope dir: the W028 entry does not apply.
        let mut v2 = validation(vec![finding(
            "PF-SKILL-W028",
            Severity::Warning,
            "SKILL.md",
        )]);
        c.apply(Path::new("skills/fresh"), &mut v2, "2026-12-29");
        assert_eq!(v2.suppressed(), 0);
        assert_eq!(v2.warnings(), 1);
    }

    #[test]
    fn expired_entries_lapse_and_notice() {
        let mut c = cfg(
            "[[skill.rules]]\ncode = \"PF-SKILL-W028\"\naction = \"off\"\nreason = \"legacy\"\nexpires = \"2026-12-01\"\n[[skill.rules]]\ncode = \"PF-SKILL-W027\"\naction = \"off\"\nreason = \"soon\"\nexpires = \"2027-01-15\"\n[[skill.rules]]\ncode = \"PF-SKILL-W025\"\naction = \"off\"\nreason = \"stale\"\n",
        )
        .unwrap();
        let mut v = validation(vec![finding(
            "PF-SKILL-W028",
            Severity::Warning,
            "SKILL.md",
        )]);
        c.apply(Path::new("skills/x"), &mut v, "2026-12-29");
        assert_eq!(v.suppressed(), 0, "expired suppression must lapse");
        assert_eq!(v.warnings(), 1);
        let notices = c.notices("2026-12-29");
        let kinds: Vec<&str> = notices.iter().map(|n| n.kind).collect();
        assert_eq!(kinds, vec!["expired", "expiring", "unused", "unused"]);
        // On the expiry date itself the entry still applies.
        let mut v2 = validation(vec![finding(
            "PF-SKILL-W028",
            Severity::Warning,
            "SKILL.md",
        )]);
        c.apply(Path::new("skills/x"), &mut v2, "2026-12-01");
        assert_eq!(v2.suppressed(), 1);
    }

    #[test]
    fn date_math_round_trips() {
        for date in ["1970-01-01", "2024-02-29", "2026-12-29", "2100-03-01"] {
            assert_eq!(civil_from_days(days_from_civil(date)), date);
        }
        assert_eq!(
            days_from_civil("2027-01-15") - days_from_civil("2026-12-29"),
            17
        );
        assert!(valid_date("2024-02-29"));
        assert!(!valid_date("2026-02-29"));
    }
}
