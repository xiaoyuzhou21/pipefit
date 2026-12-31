//! `pipefit init` core logic: scaffold CI / trigger-test /
//! pre-commit / team-config files for a skill repo.
//!
//! This module is deliberately self-contained (std only, no
//! `crate::` references) so `main.rs` only needs `mod init;`
//! plus argument parsing and report printing. It never touches
//! `skill.lock` — that stays with the existing lock logic in
//! `main`/`skilltest`.
//!
//! Generated files (relative to `InitOptions::dir`):
//! - `.github/workflows/pipefit.yml` — pipefit GitHub Action
//!   (`static` lint, `sim` offline trigger simulation, or
//!   `host` real-host regression) with a SARIF upload step.
//! - `skill-tests.yaml` — `pipefit-skill-tests/1` skeleton.
//! - `.pre-commit-config.yaml` — `pipefit-skill-lint` hook.
//! - `pipefit.toml` — team config (comments + `strict = false`
//!   only, so it parses as a no-op until edited).
//!
//! Existing files are never overwritten unless `force` is set;
//! they are reported in `InitReport::skipped` instead.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// pipefit release the generated workflow / pre-commit config
/// pin to. Bump together with `Cargo.toml`'s version and the
/// fallback version in `action.yml`.
#[allow(dead_code)]
pub const INIT_PINNED_VERSION: &str = "0.2.65";

#[derive(Debug, Clone)]
pub struct InitOptions {
    /// Repo root to scaffold into. Created if missing.
    pub dir: PathBuf,
    /// Explicit skill folder. Relative paths are resolved
    /// against `dir` first, then against the current directory.
    /// `None` = detect: `dir/SKILL.md`, else every
    /// `dir/skills/*/SKILL.md` (sorted; the workflow matrix
    /// covers all of them, the report names the first).
    pub skill_dir: Option<PathBuf>,
    /// `"static"` | `"sim"` | `"host"`.
    pub mode: String,
    /// Overwrite existing files instead of skipping them.
    pub force: bool,
    /// Chinese-first comments / error messages when true.
    pub lang_zh: bool,
}

#[derive(Debug, Clone, Default)]
pub struct InitReport {
    /// Repo-relative paths written (forward slashes), in
    /// generation order.
    pub created: Vec<String>,
    /// Repo-relative paths left untouched because they already
    /// existed and `force` was false.
    pub skipped: Vec<String>,
    /// Primary skill folder, repo-relative when possible
    /// (`"."` for the repo root, `"my-skill"` placeholder when
    /// no skill was detected).
    pub skill_dir: String,
    /// Frontmatter `name` of the primary skill, if readable.
    pub skill_name: Option<String>,
}

struct DetectedSkill {
    /// Display path for the workflow (repo-relative if possible).
    rel: String,
    name: Option<String>,
}

fn msg(zh: bool, en: String, zh_text: String) -> String {
    if zh {
        zh_text
    } else {
        en
    }
}

/// Run the scaffold. Errors are single human-readable strings
/// (usage / IO); the caller maps them to its exit code.
pub fn run_init(opts: &InitOptions) -> Result<InitReport, String> {
    let zh = opts.lang_zh;
    let mode = opts.mode.trim();
    if !matches!(mode, "static" | "sim" | "host") {
        return Err(msg(
            zh,
            format!(
                "invalid init mode `{}` (expected static|sim|host)",
                opts.mode
            ),
            format!("init 模式 `{}` 不合法（应为 static|sim|host）", opts.mode),
        ));
    }
    if opts.dir.exists() && !opts.dir.is_dir() {
        return Err(msg(
            zh,
            format!("init target {} is not a directory", opts.dir.display()),
            format!("init 目标 {} 不是目录", opts.dir.display()),
        ));
    }
    fs::create_dir_all(&opts.dir).map_err(|e| {
        msg(
            zh,
            format!("cannot create {}: {e}", opts.dir.display()),
            format!("无法创建 {}：{e}", opts.dir.display()),
        )
    })?;

    let skills = detect_skills(opts)?;
    let primary = skills.first();
    let skill_dir = primary
        .map(|s| s.rel.clone())
        .unwrap_or_else(|| "my-skill".to_string());
    let skill_name = primary.and_then(|s| s.name.clone());

    let files: Vec<(String, String)> = vec![
        (
            ".github/workflows/pipefit.yml".to_string(),
            workflow_yaml(opts, mode, &skills),
        ),
        ("skill-tests.yaml".to_string(), cases_yaml(opts, &skills)),
        (".pre-commit-config.yaml".to_string(), pre_commit_yaml(opts)),
        ("pipefit.toml".to_string(), pipefit_toml(opts)),
    ];

    let mut report = InitReport {
        created: Vec::new(),
        skipped: Vec::new(),
        skill_dir,
        skill_name,
    };
    for (rel, content) in files {
        let path = opts.dir.join(&rel);
        if path.is_dir() {
            return Err(msg(
                zh,
                format!("cannot write {rel}: a directory already exists there"),
                format!("无法写入 {rel}：该位置已存在同名目录"),
            ));
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| {
                msg(
                    zh,
                    format!("cannot create {}: {e}", parent.display()),
                    format!("无法创建 {}：{e}", parent.display()),
                )
            })?;
        }
        if opts.force {
            fs::write(&path, &content).map_err(|e| write_err(zh, &rel, &e))?;
            report.created.push(rel);
        } else {
            // create_new: never clobber, even if the file
            // appeared after any existence check.
            match fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
            {
                Ok(mut f) => {
                    f.write_all(content.as_bytes())
                        .map_err(|e| write_err(zh, &rel, &e))?;
                    report.created.push(rel);
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    report.skipped.push(rel);
                }
                Err(e) => return Err(write_err(zh, &rel, &e)),
            }
        }
    }
    Ok(report)
}

fn write_err(zh: bool, rel: &str, e: &std::io::Error) -> String {
    msg(
        zh,
        format!("cannot write {rel}: {e}"),
        format!("无法写入 {rel}：{e}"),
    )
}

// ---------------------------------------------------------------------------
// Skill detection
// ---------------------------------------------------------------------------

fn detect_skills(opts: &InitOptions) -> Result<Vec<DetectedSkill>, String> {
    let zh = opts.lang_zh;
    if let Some(given) = &opts.skill_dir {
        let resolved = resolve_explicit(&opts.dir, given);
        // Accept being pointed at the SKILL.md file itself.
        let folder = if resolved.is_file()
            && resolved
                .file_name()
                .map(|n| n == "SKILL.md")
                .unwrap_or(false)
        {
            resolved
                .parent()
                .map(|p| p.to_path_buf())
                .unwrap_or(resolved.clone())
        } else {
            resolved
        };
        if !folder.join("SKILL.md").is_file() {
            return Err(msg(
                zh,
                format!(
                    "skill dir {} has no SKILL.md (point --skill-dir at the folder containing it)",
                    given.display()
                ),
                format!(
                    "技能目录 {} 里没有 SKILL.md（--skill-dir 应指向含 SKILL.md 的文件夹）",
                    given.display()
                ),
            ));
        }
        let rel = rel_display(&opts.dir, &folder, given);
        return Ok(vec![DetectedSkill {
            name: read_skill_name(&folder),
            rel,
        }]);
    }

    if opts.dir.join("SKILL.md").is_file() {
        return Ok(vec![DetectedSkill {
            name: read_skill_name(&opts.dir),
            rel: ".".to_string(),
        }]);
    }

    let skills_root = opts.dir.join("skills");
    let mut found: Vec<DetectedSkill> = Vec::new();
    if let Ok(entries) = fs::read_dir(&skills_root) {
        let mut dirs: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir() && p.join("SKILL.md").is_file())
            .collect();
        dirs.sort();
        for d in dirs {
            let leaf = d
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            found.push(DetectedSkill {
                name: read_skill_name(&d),
                rel: format!("skills/{leaf}"),
            });
        }
    }
    Ok(found)
}

fn resolve_explicit(dir: &Path, given: &Path) -> PathBuf {
    if given.is_absolute() {
        return given.to_path_buf();
    }
    let under_dir = dir.join(given);
    if under_dir.exists() || !given.exists() {
        under_dir
    } else {
        given.to_path_buf()
    }
}

/// Repo-relative display path when the folder is inside `dir`;
/// otherwise the spelling the user gave (or the absolute path).
fn rel_display(dir: &Path, folder: &Path, given: &Path) -> String {
    if let (Ok(dir_c), Ok(folder_c)) = (fs::canonicalize(dir), fs::canonicalize(folder)) {
        if let Ok(rel) = folder_c.strip_prefix(&dir_c) {
            if rel.as_os_str().is_empty() {
                return ".".to_string();
            }
            return rel.to_string_lossy().replace('\\', "/");
        }
    }
    let shown = if given.is_absolute() {
        folder.to_path_buf()
    } else {
        given.to_path_buf()
    };
    let s = shown.to_string_lossy().replace('\\', "/");
    let s = s.strip_prefix("./").unwrap_or(&s).to_string();
    // Pointed at SKILL.md itself: show its folder.
    match s.strip_suffix("/SKILL.md") {
        Some(parent) if !parent.is_empty() => parent.to_string(),
        _ if s == "SKILL.md" => ".".to_string(),
        _ => s,
    }
}

/// Frontmatter `name:` of `<folder>/SKILL.md`, if present.
/// Deliberately a small read-only peek (full validation is
/// `skill validate`'s job); unknown shapes yield `None`.
fn read_skill_name(folder: &Path) -> Option<String> {
    let text = fs::read_to_string(folder.join("SKILL.md")).ok()?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let mut lines = text.lines();
    if lines.next()?.trim() != "---" {
        return None;
    }
    for line in lines {
        let trimmed = line.trim();
        if trimmed == "---" || trimmed == "..." {
            break;
        }
        // Top-level keys only (no indentation).
        if line.starts_with(|c: char| c.is_whitespace()) {
            continue;
        }
        // Quoted key (`"name":`) is the same field in YAML.
        if let Some((key, rest)) = crate::skill::split_yaml_kv(trimmed) {
            if key == "name" {
                let value = crate::skill::decode_yaml_scalar(rest.trim());
                if !value.is_empty() {
                    return Some(value);
                }
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Generated file bodies
// ---------------------------------------------------------------------------

fn yaml_quote(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Filesystem/category-safe slug for SARIF file names.
fn slug(rel: &str, taken: &mut Vec<String>) -> String {
    let mut base: String = rel
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    while base.contains("--") {
        base = base.replace("--", "-");
    }
    let base = base.trim_matches('-');
    let base = if base.is_empty() { "root" } else { base }.to_string();
    let mut candidate = base.clone();
    let mut n = 2;
    while taken.contains(&candidate) {
        candidate = format!("{base}-{n}");
        n += 1;
    }
    taken.push(candidate.clone());
    candidate
}

fn workflow_yaml(opts: &InitOptions, mode: &str, skills: &[DetectedSkill]) -> String {
    let zh = opts.lang_zh;
    let lang = if zh { "zh" } else { "en" };
    let detected: Vec<(String, String)> = if skills.is_empty() {
        vec![("my-skill".to_string(), "my-skill".to_string())]
    } else {
        let mut taken = Vec::new();
        skills
            .iter()
            .map(|s| (s.rel.clone(), slug(&s.rel, &mut taken)))
            .collect()
    };

    let mut out = String::new();
    if zh {
        out.push_str("# 由 pipefit init 生成。模式 static=静态体检 / sim=离线触发模拟 /\n");
        out.push_str("# host=真实宿主回归（默认禁用，见下方警告）。\n");
        out.push_str("# Generated by pipefit init. Modes: static = lint only,\n");
        out.push_str("# sim = offline trigger simulation, host = real-host regression\n");
        out.push_str("# (disabled by default, see warnings below).\n");
    } else {
        out.push_str("# Generated by pipefit init. Modes: static = lint only,\n");
        out.push_str("# sim = offline trigger simulation, host = real-host regression\n");
        out.push_str("# (disabled by default, see warnings below).\n");
        out.push_str("# 由 pipefit init 生成。模式 static=静态体检 / sim=离线触发模拟 /\n");
        out.push_str("# host=真实宿主回归（默认禁用，见下方警告）。\n");
    }
    if skills.is_empty() {
        out.push_str(
            "# TODO: init 未探测到 SKILL.md，请把 skill-dir 改成你的技能包目录。\n\
             # TODO: init found no SKILL.md; point skill-dir at your skill folder.\n",
        );
    } else if skills.len() > 1 {
        out.push_str(&format!(
            "# 探测到 {} 个技能包，matrix 全部覆盖：{}\n",
            skills.len(),
            detected
                .iter()
                .map(|(rel, _)| rel.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ));
        out.push_str(&format!(
            "# Detected {} skills; the matrix covers all of them.\n",
            skills.len()
        ));
        if mode != "static" {
            out.push_str(
                "# 注意：skill-tests.yaml 的用例只对第一个技能生效，所以只有\n\
                 # 第一个 matrix 条目跑 sim/host，其余跑 static 体检；测其他\n\
                 # 技能时把它的 mode 改过来并取消注释对应用例。\n\
                 # Note: skill-tests.yaml cases target the first skill, so only\n\
                 # the first matrix entry runs sim/host; the rest run static.\n\
                 # Swap the mode and uncomment its case to test another skill.\n",
            );
        }
    }
    out.push_str("name: pipefit\n\non:\n");
    if mode == "host" {
        out.push_str(
            "  # host 模式默认只允许手动触发；确认自托管 runner 与额度后再\n\
             \x20 # 取消注释 push / pull_request。\n\
             \x20 # Host mode is manual-only by default; uncomment push /\n\
             \x20 # pull_request once your self-hosted runner and quota are ready.\n\
             \x20 workflow_dispatch:\n\
             \x20 # push:\n\
             \x20 # pull_request:\n",
        );
    } else {
        out.push_str("  push:\n    paths:\n");
        for (rel, _) in &detected {
            let glob = if rel == "." {
                "**".to_string()
            } else {
                format!("{rel}/**")
            };
            out.push_str(&format!("      - {}\n", yaml_quote(&glob)));
        }
        out.push_str("      - \".github/workflows/pipefit.yml\"\n");
        if mode == "sim" {
            out.push_str("      - \"skill-tests.yaml\"\n");
        }
        out.push_str("  pull_request:\n    paths:\n");
        for (rel, _) in &detected {
            let glob = if rel == "." {
                "**".to_string()
            } else {
                format!("{rel}/**")
            };
            out.push_str(&format!("      - {}\n", yaml_quote(&glob)));
        }
        if mode == "sim" {
            out.push_str("      - \"skill-tests.yaml\"\n");
        }
    }
    out.push_str(
        "\npermissions:\n  contents: read\n  # SARIF 上传到 Code Scanning 需要 / required for SARIF upload:\n  security-events: write\n\njobs:\n  pipefit:\n",
    );
    if mode == "host" {
        out.push_str(
            "    # ⚠ host 模式警告 / HOST MODE WARNINGS:\n\
             \x20   # - 必须用自托管 runner（GitHub 托管 runner 上没有已登录的\n\
             \x20   #   Claude Code / Codex）；把 runs-on 改成你的 runner 标签。\n\
             \x20   # - 每条用例都会真实调用宿主，消耗你的账号额度。\n\
             \x20   # - 宿主以 runner 用户身份运行、不是沙箱：只对可信代码启用，\n\
             \x20   #   切勿对 fork PR 开放（登录态与额度都会暴露）。\n\
             \x20   # - Requires a self-hosted runner with a logged-in Claude Code /\n\
             \x20   #   Codex; set runs-on to your runner labels.\n\
             \x20   # - Every case really drives the host and spends your quota.\n\
             \x20   # - The host runs as the runner user, NOT in a sandbox: trusted\n\
             \x20   #   code only, never enable for fork PRs.\n\
             \x20   # 默认不启用：确认以上事项后删除下一行 if: false。\n\
             \x20   # Disabled by default: delete the `if: false` line to enable.\n\
             \x20   if: false\n\
             \x20   runs-on: [self-hosted]\n",
        );
    } else {
        out.push_str("    runs-on: ubuntu-latest\n");
    }
    out.push_str("    strategy:\n      fail-fast: false\n      matrix:\n        include:\n");
    for (i, (rel, slug)) in detected.iter().enumerate() {
        // Cases target the primary skill; sibling entries lint
        // statically instead of failing the sim on a skill their
        // single-dir listing cannot see.
        let entry_mode = if i == 0 { mode } else { "static" };
        out.push_str(&format!(
            "          - skill-dir: {}\n            slug: {}\n            mode: {entry_mode}\n",
            yaml_quote(rel),
            yaml_quote(slug)
        ));
    }
    out.push_str(
        "    steps:\n      - uses: actions/checkout@v4\n      - name: pipefit\n        id: pipefit\n        # 先不让这一步直接失败：SARIF 要先上传，最后一步再门禁。\n        # Do not fail yet: upload SARIF first, gate in the last step.\n        continue-on-error: true\n",
    );
    out.push_str(&format!(
        "        uses: xiaoyuzhou21/pipefit@v{INIT_PINNED_VERSION}\n        with:\n          skill-dir: ${{{{ matrix.skill-dir }}}}\n          mode: ${{{{ matrix.mode }}}}\n"
    ));
    if mode != "static" {
        out.push_str("          cases: skill-tests.yaml\n");
    }
    if mode == "host" {
        out.push_str(
            "          # 改成 codex 若用 Codex / switch to codex if you use Codex:\n          host: claude-code\n",
        );
    }
    out.push_str(&format!(
        "          lang: {lang}\n          sarif-path: pipefit-${{{{ matrix.slug }}}}.sarif\n"
    ));
    out.push_str(
        "      - name: Upload SARIF to Code Scanning\n        if: always() && hashFiles(format('pipefit-{0}.sarif', matrix.slug)) != ''\n        uses: github/codeql-action/upload-sarif@v3\n        with:\n          sarif_file: pipefit-${{ matrix.slug }}.sarif\n          category: pipefit-${{ matrix.slug }}\n      - name: Fail if pipefit failed\n        if: steps.pipefit.outcome == 'failure'\n        run: |\n          echo \"::error::pipefit failed (see annotations / Code Scanning)\"\n          exit 1\n",
    );
    out
}

fn cases_yaml(opts: &InitOptions, skills: &[DetectedSkill]) -> String {
    let zh = opts.lang_zh;
    let lang = if zh { "zh" } else { "en" };
    let primary = skills.first();
    let (expect, is_placeholder) = match primary {
        Some(s) => match &s.name {
            Some(name) => (name.clone(), false),
            None => {
                let leaf = s
                    .rel
                    .rsplit('/')
                    .next()
                    .filter(|l| !l.is_empty() && *l != ".")
                    .unwrap_or("my-skill")
                    .to_string();
                (leaf, true)
            }
        },
        None => ("my-skill".to_string(), true),
    };

    let mut out = String::new();
    out.push_str("# pipefit 触发回归用例骨架（pipefit-skill-tests/1），由 pipefit init 生成。\n");
    out.push_str("# 把 TODO prompt 换成真实用户会说的话；expect_skill 填技能的\n");
    out.push_str("# frontmatter name，none 表示不该触发任何技能。运行：\n");
    out.push_str("#   pipefit skill test <技能目录> --cases skill-tests.yaml\n");
    out.push_str("# Trigger-regression case skeleton (pipefit-skill-tests/1),\n");
    out.push_str("# generated by pipefit init. Replace the TODO prompts with real\n");
    out.push_str("# user phrasing; expect_skill is the frontmatter name, or\n");
    out.push_str("# `none` for \"no skill should trigger\". Run:\n");
    out.push_str("#   pipefit skill test <skill-dir> --cases skill-tests.yaml\n");
    if is_placeholder {
        out.push_str(&format!(
            "# TODO: expect_skill `{expect}` 是占位（未探测到 frontmatter name），请改成真实 name。\n"
        ));
        out.push_str(&format!(
            "# TODO: expect_skill `{expect}` is a placeholder (no frontmatter name detected); set the real name.\n"
        ));
    }
    // Other detected skills: commented templates, because one
    // `skill test <dir>` run only sees that dir's listing — an
    // active case expecting a sibling skill would fail the sim.
    for s in skills.iter().skip(1) {
        let name = s
            .name
            .clone()
            .unwrap_or_else(|| s.rel.rsplit('/').next().unwrap_or("my-skill").to_string());
        out.push_str(&format!(
            "# 另探测到技能 {}（{}）：测它时单独跑\n#   pipefit skill test {} --cases skill-tests.yaml\n# 并把下面用例取消注释（单目录运行只看得见该目录的 listing）。\n",
            name, s.rel, s.rel
        ));
        out.push_str(&format!(
            "# Also detected {} ({}): test it with its own run and uncomment:\n#   - id: trigger-{}\n#     prompt: \"TODO: 一句应该触发 {} 的话\"\n#     expect_skill: {}\n",
            name, s.rel, name, name, name
        ));
    }
    out.push_str("format: pipefit-skill-tests/1\nversion: 1\ncases:\n");
    out.push_str(&format!(
        "  - id: trigger-{expect}\n    prompt: {}\n    expect_skill: {expect}\n    lang: {lang}\n",
        yaml_quote(&format!(
            "TODO: 一句应该触发 {expect} 的话 / a request that should trigger {expect}"
        ))
    ));
    out.push_str(
        "  - id: no-trigger\n    prompt: \"TODO: 一句不该触发任何技能的话 / a request no skill should handle\"\n    expect_skill: none\n",
    );
    out.push_str(&format!("    lang: {lang}\n"));
    out
}

fn pre_commit_yaml(opts: &InitOptions) -> String {
    let mut out = String::new();
    out.push_str("# 由 pipefit init 生成；安装：pre-commit install。\n");
    out.push_str("# Generated by pipefit init; install with: pre-commit install.\n");
    out.push_str("# 说明见 pipefit 的 docs/pre-commit.md。\n");
    out.push_str("# See pipefit's docs/pre-commit.md.\n");
    out.push_str("repos:\n  - repo: https://github.com/xiaoyuzhou21/pipefit\n");
    out.push_str(&format!("    rev: v{INIT_PINNED_VERSION}\n"));
    out.push_str("    hooks:\n      - id: pipefit-skill-lint\n");
    out.push_str("        # 可选参数原样转发给 pipefit skill validate：\n");
    out.push_str("        # Optional args are forwarded to pipefit skill validate:\n");
    if opts.lang_zh {
        out.push_str("        args: [--lang, zh]\n");
    } else {
        out.push_str("        # args: [--strict, --lang, zh]\n");
    }
    out.push_str("        # 团队配置 pipefit.toml 会自动发现（docs/team-config.md）。\n");
    out.push_str("        # Team config pipefit.toml is auto-discovered.\n");
    out
}

fn pipefit_toml(opts: &InitOptions) -> String {
    let _ = opts;
    let mut out = String::new();
    out.push_str("# pipefit 团队配置（由 pipefit init 生成）。完整说明见 pipefit 的\n");
    out.push_str("# docs/team-config.md。skill validate / pack 会从技能文件夹向上\n");
    out.push_str("# 找到这份配置并自动应用。\n");
    out.push_str("# pipefit team config (generated by pipefit init). Full guide:\n");
    out.push_str("# pipefit's docs/team-config.md. Discovered upward from the\n");
    out.push_str("# skill folder by skill validate / pack.\n\n");
    out.push_str("[skill]\n");
    out.push_str("# 团队门禁：true 时警告也算失败（等同 --strict）。先关着，\n");
    out.push_str("# 团队准备好再打开。\n");
    out.push_str("# Team gate: true makes warnings fail too (same as --strict).\n");
    out.push_str("# Starts off; turn it on when the team is ready.\n");
    out.push_str("strict = false\n\n");
    out.push_str("# 规则抑制 / 改严重度示例（取消注释并改成你的决定；reason 必填，\n");
    out.push_str("# code 必须是真实编号，见 docs/skill-lint-rules.md。被抑制的\n");
    out.push_str("# 诊断仍会显示并标明理由，只是不计入门禁；过期后自动重现）。\n");
    out.push_str("# Rule suppression / severity example (uncomment and adapt;\n");
    out.push_str("# reason is required, code must be a real registry code, see\n");
    out.push_str("# docs/skill-lint-rules.md. Suppressed findings stay visible\n");
    out.push_str("# with their reason; they just stop counting toward the gate,\n");
    out.push_str("# and resurface after expires).\n");
    out.push_str("# [[skill.rules]]\n");
    out.push_str("# code = \"PF-SKILL-W028\"\n");
    out.push_str("# action = \"off\"             # off | error | warning | info\n");
    out.push_str("# reason = \"老技能正文超长，拆分排在下季度\"\n");
    out.push_str("# expires = \"2027-09-30\"     # 可选 / optional\n");
    out.push_str("# paths = [\"skills/legacy\"]  # 可选：只对这些技能目录生效\n");
    out.push_str("# files = [\"references/\"]    # 可选：只对这些文件前缀生效\n");
    out
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    static COUNTER: AtomicU32 = AtomicU32::new(0);

    fn temp_root(tag: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!(
            "pipefit-init-test-{}-{tag}-{n}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_skill(dir: &Path, name: &str) {
        fs::create_dir_all(dir).unwrap();
        fs::write(
            dir.join("SKILL.md"),
            format!("---\nname: {name}\ndescription: demo skill for init tests\n---\n\nBody.\n"),
        )
        .unwrap();
    }

    fn opts(dir: &Path, mode: &str) -> InitOptions {
        InitOptions {
            dir: dir.to_path_buf(),
            skill_dir: None,
            mode: mode.to_string(),
            force: false,
            lang_zh: true,
        }
    }

    #[test]
    fn generates_all_files_for_root_skill() {
        let root = temp_root("root");
        write_skill(&root, "demo-skill");
        let report = run_init(&opts(&root, "sim")).unwrap();
        assert_eq!(report.skill_dir, ".");
        assert_eq!(report.skill_name.as_deref(), Some("demo-skill"));
        assert_eq!(
            report.created,
            vec![
                ".github/workflows/pipefit.yml",
                "skill-tests.yaml",
                ".pre-commit-config.yaml",
                "pipefit.toml",
            ]
        );
        assert!(report.skipped.is_empty());

        let wf = fs::read_to_string(root.join(".github/workflows/pipefit.yml")).unwrap();
        assert!(wf.contains("uses: xiaoyuzhou21/pipefit@v0.2.65"), "{wf}");
        assert!(wf.contains("mode: sim"), "{wf}");
        assert!(wf.contains("cases: skill-tests.yaml"), "{wf}");
        assert!(wf.contains("security-events: write"), "{wf}");
        assert!(wf.contains("upload-sarif"), "{wf}");
        assert!(wf.contains("lang: zh"), "{wf}");

        let cases = fs::read_to_string(root.join("skill-tests.yaml")).unwrap();
        assert!(cases.contains("format: pipefit-skill-tests/1"), "{cases}");
        assert!(cases.contains("expect_skill: demo-skill"), "{cases}");
        assert!(cases.contains("expect_skill: none"), "{cases}");

        let pre = fs::read_to_string(root.join(".pre-commit-config.yaml")).unwrap();
        assert!(pre.contains("rev: v0.2.65"), "{pre}");
        assert!(pre.contains("id: pipefit-skill-lint"), "{pre}");

        let toml = fs::read_to_string(root.join("pipefit.toml")).unwrap();
        assert!(toml.contains("[skill]\n"), "{toml}");
        assert!(toml.contains("strict = false"), "{toml}");
        // Example rule stays commented: no active suppression.
        assert!(toml.contains("# [[skill.rules]]"), "{toml}");
        assert!(!toml.contains("\n[[skill.rules]]"), "{toml}");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn skips_existing_then_force_overwrites() {
        let root = temp_root("skip");
        write_skill(&root, "demo-skill");
        fs::write(root.join("pipefit.toml"), "# mine\n").unwrap();

        let report = run_init(&opts(&root, "static")).unwrap();
        assert_eq!(report.skipped, vec!["pipefit.toml"]);
        assert_eq!(report.created.len(), 3);
        assert_eq!(
            fs::read_to_string(root.join("pipefit.toml")).unwrap(),
            "# mine\n"
        );
        // static mode: no cases input wired into the workflow.
        let wf = fs::read_to_string(root.join(".github/workflows/pipefit.yml")).unwrap();
        assert!(wf.contains("mode: static"), "{wf}");
        assert!(!wf.contains("cases: skill-tests.yaml"), "{wf}");

        let mut forced = opts(&root, "static");
        forced.force = true;
        let report = run_init(&forced).unwrap();
        assert!(report.skipped.is_empty());
        assert_eq!(report.created.len(), 4);
        assert!(fs::read_to_string(root.join("pipefit.toml"))
            .unwrap()
            .contains("strict = false"));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn detects_skills_star_and_covers_all_in_matrix() {
        let root = temp_root("multi");
        write_skill(&root.join("skills/alpha"), "alpha");
        write_skill(&root.join("skills/beta"), "beta");
        fs::create_dir_all(root.join("skills/not-a-skill")).unwrap();

        let report = run_init(&opts(&root, "sim")).unwrap();
        assert_eq!(report.skill_dir, "skills/alpha");
        assert_eq!(report.skill_name.as_deref(), Some("alpha"));

        let wf = fs::read_to_string(root.join(".github/workflows/pipefit.yml")).unwrap();
        assert!(wf.contains("skill-dir: \"skills/alpha\""), "{wf}");
        assert!(wf.contains("skill-dir: \"skills/beta\""), "{wf}");
        assert!(!wf.contains("not-a-skill"), "{wf}");
        // Distinct SARIF categories per skill.
        assert!(wf.contains("slug: \"skills-alpha\""), "{wf}");
        assert!(wf.contains("slug: \"skills-beta\""), "{wf}");
        // Cases target alpha: beta entry lints statically.
        assert!(wf.contains("mode: sim"), "{wf}");
        assert!(wf.contains("mode: static"), "{wf}");
        assert!(wf.contains("mode: ${{ matrix.mode }}"), "{wf}");

        let cases = fs::read_to_string(root.join("skill-tests.yaml")).unwrap();
        assert!(cases.contains("expect_skill: alpha"), "{cases}");
        // Sibling skill is a commented template, not an active case.
        assert!(cases.contains("#     expect_skill: beta"), "{cases}");
        assert!(!cases.contains("\n    expect_skill: beta"), "{cases}");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn host_mode_is_disabled_with_warnings_and_mode_is_validated() {
        let root = temp_root("host");
        write_skill(&root.join("my-skill"), "my-skill");
        let mut o = opts(&root, "host");
        o.skill_dir = Some(PathBuf::from("my-skill"));
        let report = run_init(&o).unwrap();
        assert_eq!(report.skill_dir, "my-skill");
        assert_eq!(report.skill_name.as_deref(), Some("my-skill"));

        let wf = fs::read_to_string(root.join(".github/workflows/pipefit.yml")).unwrap();
        assert!(wf.contains("mode: host"), "{wf}");
        assert!(wf.contains("host: claude-code"), "{wf}");
        assert!(wf.contains("if: false"), "{wf}");
        assert!(wf.contains("runs-on: [self-hosted]"), "{wf}");
        assert!(wf.contains("workflow_dispatch:"), "{wf}");
        assert!(wf.contains("额度"), "{wf}");
        assert!(wf.contains("不是沙箱"), "{wf}");

        let err = run_init(&opts(&root, "bogus")).unwrap_err();
        assert!(err.contains("bogus"), "{err}");

        // Explicit skill dir without SKILL.md is an error, and a
        // repo with no skill at all scaffolds with a placeholder.
        let mut bad = opts(&root, "static");
        bad.skill_dir = Some(PathBuf::from("nope"));
        assert!(run_init(&bad).is_err());

        let empty = temp_root("empty");
        let mut en = opts(&empty, "static");
        en.lang_zh = false;
        let report = run_init(&en).unwrap();
        assert_eq!(report.skill_dir, "my-skill");
        assert_eq!(report.skill_name, None);
        let cases = fs::read_to_string(empty.join("skill-tests.yaml")).unwrap();
        assert!(cases.contains("expect_skill: my-skill"), "{cases}");
        assert!(cases.contains("placeholder"), "{cases}");

        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&empty);
    }
}
