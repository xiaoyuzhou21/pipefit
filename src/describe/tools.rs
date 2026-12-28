//! MCP stdio server mode (`pipefit mcp`): expose check/simulate/scan
//! as MCP tools so an agent can audit its own listing. Read-only; probe is
//! never exposed here (no executing configured commands via MCP).

use super::json::Value;
use super::{
    assumptions, discover_mcp_servers_with_warnings, discover_skills_with_warnings, simulate,
    Agent, ScanOptions,
};
use std::collections::BTreeMap;
use std::path::PathBuf;

fn obj(pairs: Vec<(&str, Value)>) -> Value {
    Value::Obj(
        pairs
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect::<BTreeMap<_, _>>(),
    )
}
fn s(v: &str) -> Value {
    Value::Str(v.to_string())
}

pub fn tools_list() -> Value {
    let schema = |props: Vec<(&str, &str)>| {
        obj(vec![
            ("type", s("object")),
            (
                "properties",
                obj(props
                    .into_iter()
                    .map(|(k, d)| (k, obj(vec![("type", s("string")), ("description", s(d))])))
                    .collect()),
            ),
        ])
    };
    Value::Arr(vec![
        obj(vec![
            ("name", s("describe_check")),
            (
                "description",
                s("Audit installed skills+MCP: simulate the listing Claude Code/Codex see, report truncated/name-only/omitted skills, lost trigger words, duplicates and the estimated MCP token bill. Read-only, offline."),
            ),
            (
                "inputSchema",
                schema(vec![
                    ("path", "Directory to scan instead of default skill/MCP locations"),
                    ("agent", "claude-code or codex (default claude-code)"),
                    ("context", "Context window, e.g. 200k (default), 1m, unknown"),
                ]),
            ),
        ]),
        obj(vec![
            ("name", s("describe_simulate")),
            (
                "description",
                s("Simulate one agent's skill listing in detail: per-skill visible/truncated/shortened/name-only/omitted status and lost trigger words."),
            ),
            (
                "inputSchema",
                schema(vec![
                    ("path", "Directory to scan instead of defaults"),
                    ("agent", "claude-code or codex"),
                    ("context", "Context window, e.g. 200k, 1m, unknown"),
                ]),
            ),
        ]),
        obj(vec![
            ("name", s("describe_scan")),
            (
                "description",
                s("List discovered skills and configured MCP servers (names, paths, dialects) without simulating."),
            ),
            ("inputSchema", schema(vec![("path", "Directory to scan instead of defaults")])),
        ]),
    ])
}

pub fn run_tool(name: &str, args: &Value) -> Result<String, String> {
    let path = args.get("path").and_then(|v| v.as_str()).map(PathBuf::from);
    let opts = ScanOptions {
        paths: path.into_iter().collect(),
        include_defaults: false,
    };
    let agent = Agent::parse(
        args.get("agent")
            .and_then(|v| v.as_str())
            .unwrap_or("claude-code"),
    )?;
    let context = super::parse_context(
        args.get("context")
            .and_then(|v| v.as_str())
            .unwrap_or("200k"),
    )?;
    let (skills, skill_warnings) = discover_skills_with_warnings(&opts);
    match name {
        "describe_scan" | "descfit_scan" => {
            let (servers, mcp_warnings) = discover_mcp_servers_with_warnings(&opts, &[]);
            let mut out = format!("{} skills, {} MCP servers\n", skills.len(), servers.len());
            for sk in &skills {
                out.push_str(&format!(
                    "skill {} ({} chars) {}\n",
                    sk.name,
                    sk.listing_text().chars().count(),
                    sk.path.display()
                ));
            }
            for sv in &servers {
                out.push_str(&format!(
                    "mcp {} [{}] {}\n",
                    sv.name,
                    sv.dialect,
                    sv.config_path.display()
                ));
            }
            for w in skill_warnings.iter().chain(mcp_warnings.iter()) {
                out.push_str(&format!("warning: {w}\n"));
            }
            out.push_str("config secrets are redacted: only names/counts are reported\n");
            Ok(out)
        }
        "describe_simulate" | "describe_check" | "descfit_simulate" | "descfit_check" => {
            let sim = simulate(&skills, agent, context);
            let mut out = format!(
                "{} listing: {}/{} est. tokens of budget, {} visible, {} truncated, {} shortened, {} name-only, {} omitted (rules {})\n",
                agent.label(),
                sim.used_tokens,
                sim.budget_tokens,
                sim.count(super::Status::Visible),
                sim.count(super::Status::Truncated),
                sim.count(super::Status::Shortened),
                sim.count(super::Status::NameOnly),
                sim.count(super::Status::Omitted),
                super::RULES_VERSION
            );
            for e in &sim.entries {
                if e.status != super::Status::Visible {
                    out.push_str(&format!(
                        "{}: {} ({}/{} chars visible) lost triggers: {}\n",
                        e.name,
                        e.status.label(),
                        e.visible_chars,
                        e.full_chars,
                        e.lost_triggers.join(", ")
                    ));
                }
            }
            if name == "describe_check" || name == "descfit_check" {
                let (servers, mcp_warnings) = discover_mcp_servers_with_warnings(&opts, &[]);
                let est = super::estimate_mcp_bill(&servers, 10, 400);
                out.push_str(&format!(
                    "MCP: {} servers ({} enabled), estimated ~{} tools, ~{} est. tokens/turn (estimate only; run pipefit describe check --probe locally for real numbers)\n",
                    est.servers, est.enabled, est.est_tools, est.est_tokens_per_turn
                ));
                for (n, c) in super::duplicate_names(skills.iter().map(|x| x.name.as_str())) {
                    out.push_str(&format!("duplicate skill name: {n} x{c}\n"));
                }
                for (n, c) in super::duplicate_names(servers.iter().map(|x| x.name.as_str())) {
                    out.push_str(&format!("duplicate MCP server name: {n} x{c}\n"));
                }
                for w in &mcp_warnings {
                    out.push_str(&format!("warning: {w}\n"));
                }
            }
            for w in &skill_warnings {
                out.push_str(&format!("warning: {w}\n"));
            }
            out.push_str("assumptions:\n");
            for a in assumptions() {
                out.push_str(&format!("- {a}\n"));
            }
            Ok(out)
        }
        other => Err(format!("unknown tool {other}")),
    }
}
