#!/usr/bin/env python3
"""Run pipefit skill validate (+ describe simulate) over the collected sample
and aggregate distributions. Read-only: pipefit never executes skill content.
Outputs data/results.json (aggregate + per-skill codes/metrics, no skill text)."""
import collections, json, os, re, shutil, statistics, subprocess, sys

PIPEFIT = os.environ.get("PIPEFIT_BIN", "pipefit")  # pipefit 0.2.22 for the original numbers
BASE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
MANIFEST = os.path.join(BASE, "data/sample-manifest.json")
OUT = os.path.join(BASE, "data/results.json")
CAP_PER_REPO = 12
TRIGGER_RE = re.compile(r"(use (this|when|for|whenever)|when (the user|you|to|a|an|working)|whenever|trigger|何时|当.{0,12}时|触发|适用于|用于)", re.I)

def parse_frontmatter(text):
    """Minimal YAML-subset reader for name/description/when_to_use."""
    if not text.startswith("---"):
        return None
    m = re.match(r"^---\r?\n(.*?)\r?\n---\r?\n?(.*)$", text, re.S)
    if not m:
        return None
    fm, body = m.group(1), m.group(2)
    fields, lines, i = {}, fm.splitlines(), 0
    while i < len(lines):
        line = lines[i]
        km = re.match(r"^([A-Za-z0-9_-]+):\s?(.*)$", line)
        if km and not line.startswith((" ", "\t")):
            key, val = km.group(1), km.group(2).strip()
            if val in (">", ">-", "|", "|-", ">+", "|+"):
                block = []
                i += 1
                while i < len(lines) and (lines[i].startswith((" ", "\t")) or not lines[i].strip()):
                    block.append(lines[i].strip()); i += 1
                fields[key] = (" " if val.startswith(">") else "\n").join(x for x in block if x)
                continue
            if val == "":
                # plain multiline scalar (indented prose) vs nested mapping/list
                j = i + 1
                block = []
                while j < len(lines) and (lines[j].startswith((" ", "\t")) or not lines[j].strip()):
                    block.append(lines[j].strip()); j += 1
                first = next((b for b in block if b), "")
                if first and not re.match(r"^[A-Za-z0-9_-]+:\s", first) and not first.startswith("- "):
                    fields[key] = " ".join(b for b in block if b)
                else:
                    fields[key] = ""  # nested mapping/list: presence only
                i = j
                continue
            if len(val) >= 2 and val[0] == val[-1] and val[0] in "\"'":
                val = val[1:-1]
            fields[key] = val
        i += 1
    return {"fields": fields, "body_lines": len([l for l in body.splitlines() if l.strip()]),
            "fm_lines": len(fm.splitlines())}

def pct(sorted_vals, p):
    if not sorted_vals: return None
    k = (len(sorted_vals) - 1) * p / 100
    lo, hi = int(k), min(int(k) + 1, len(sorted_vals) - 1)
    return round(sorted_vals[lo] + (sorted_vals[hi] - sorted_vals[lo]) * (k - lo), 1)

def dist(vals):
    v = sorted(vals)
    if not v: return {}
    return {"n": len(v), "min": v[0], "p25": pct(v, 25), "median": pct(v, 50),
            "p75": pct(v, 75), "p90": pct(v, 90), "max": v[-1],
            "mean": round(statistics.mean(v), 1)}

def main():
    man = json.load(open(MANIFEST))
    version = subprocess.run([PIPEFIT, "--version"], capture_output=True, text=True).stdout.strip()
    # final selection: first CAP_PER_REPO per repo with globally unique SKILL.md hash
    seen, per_repo, selected, dup_dropped = set(), collections.Counter(), [], 0
    for s in man["skills"]:
        if s.get("download_failed") or "skill_md_sha256" not in s:
            continue
        if s["skill_md_sha256"] in seen:
            dup_dropped += 1; continue
        if per_repo[s["repo"]] >= CAP_PER_REPO:
            continue
        seen.add(s["skill_md_sha256"]); per_repo[s["repo"]] += 1; selected.append(s)
    print(f"selected {len(selected)} skills from {len(per_repo)} repos; duplicates dropped {dup_dropped}")
    results = []
    for s in selected:
        p = subprocess.run([PIPEFIT, "skill", "validate", s["local_dir"], "--json", "--lang", "en"],
                           capture_output=True, text=True, timeout=60)
        try:
            rep = json.loads(p.stdout)
        except Exception:
            rep = {"ok": False, "errors": -1, "warnings": -1, "findings": [], "parse_error": p.stdout[:200] + p.stderr[:200]}
        text = open(os.path.join(s["local_dir"], "SKILL.md"), encoding="utf-8", errors="replace").read()
        fm = parse_frontmatter(text)
        desc = (fm or {}).get("fields", {}).get("description", "") if fm else ""
        when = (fm or {}).get("fields", {}).get("when_to_use", "") if fm else ""
        name = (fm or {}).get("fields", {}).get("name", "") if fm else ""
        results.append({
            "repo": s["repo"], "path": s["path"], "commit": s["commit"],
            "url": f"https://github.com/{s['repo']}/tree/{s['commit']}/{s['path']}",
            "ok": rep.get("ok"), "errors": rep.get("errors"), "warnings": rep.get("warnings"),
            "files": rep.get("files"), "exit_code": p.returncode,
            "codes": [f["code"] for f in rep.get("findings", [])],
            "pattern_labels": [f["message"].split("—")[-1].strip() for f in rep.get("findings", [])
                               if f["code"] in ("PF-SKILL-E040", "PF-SKILL-W041") and "—" in f["message"]],
            "e030_license_field": sum(1 for f in rep.get("findings", [])
                               if f["code"] == "PF-SKILL-E030" and f["message"].startswith("license references")),
            "finding_files": [f.get("file", "") for f in rep.get("findings", [])],
            "name": name, "name_matches_folder": name == os.path.basename(s["path"]),
            "desc_chars": len(desc), "desc_words": len(desc.split()),
            "when_chars": len(when), "has_when_to_use": bool(when),
            "desc_has_trigger_phrase": bool(TRIGGER_RE.search(desc)),
            "fm_parsed": fm is not None, "fm_keys": sorted((fm or {}).get("fields", {}).keys()),
            "body_lines": (fm or {}).get("body_lines"), "skill_md_lines": len(text.splitlines()),
            "skill_md_bytes": s["skill_md_bytes"], "bytes_in_tree": s["bytes_in_tree"],
            "symlinks_not_created": s["symlinks_not_created"],
            "large_file_placeholders": s["large_file_placeholders"],
        })
    # describe simulate: synthetic co-install of all selected skills (SKILL.md only, unique folders)
    sim_root = "/tmp/pipefit-bench/describe-sim"
    shutil.rmtree(sim_root, ignore_errors=True)
    for i, (s, r) in enumerate(zip(selected, results)):
        d = os.path.join(sim_root, f"{i:03d}-{s['repo'].split('/')[0]}-{os.path.basename(s['path'])}")
        os.makedirs(d, exist_ok=True)
        shutil.copyfile(os.path.join(s["local_dir"], "SKILL.md"), os.path.join(d, "SKILL.md"))
    describe = {}
    for agent in ("claude-code", "codex"):
        p = subprocess.run([PIPEFIT, "describe", "simulate", "--path", sim_root, "--json",
                            "--lang", "en", "--agent", agent, "--no-fail"],
                           capture_output=True, text=True, timeout=120)
        try:
            dj = json.loads(p.stdout)
            sim = dj["simulations"][0]
            describe[agent] = {"counts": sim["counts"], "budget_est_tokens": sim["budget_est_tokens"],
                               "used_est_tokens": sim["used_est_tokens"],
                               "lost_trigger_entries": sum(1 for e in sim["entries"] if e.get("lost_triggers")),
                               "warnings": dj.get("warnings", [])}
        except Exception as e:
            describe[agent] = {"error": str(e), "stdout": p.stdout[:300], "stderr": p.stderr[:300]}
    n = len(results)
    code_skills, code_findings = collections.Counter(), collections.Counter()
    for r in results:
        code_findings.update(r["codes"]); code_skills.update(set(r["codes"]))
    agg = {
        "pipefit_version": version, "n_skills": n, "n_repos": len(per_repo),
        "per_repo_selected": dict(per_repo), "duplicates_dropped": dup_dropped,
        "pass_errors0": sum(1 for r in results if r["errors"] == 0),
        "strict_pass_warn0": sum(1 for r in results if r["errors"] == 0 and r["warnings"] == 0),
        "with_warnings_only": sum(1 for r in results if r["errors"] == 0 and (r["warnings"] or 0) > 0),
        "errors_dist": dist([r["errors"] for r in results if r["errors"] is not None and r["errors"] >= 0]),
        "warnings_dist": dist([r["warnings"] for r in results if r["warnings"] is not None and r["warnings"] >= 0]),
        "errors_histogram": dict(sorted(collections.Counter(r["errors"] for r in results).items())),
        "warnings_histogram": dict(sorted(collections.Counter(r["warnings"] for r in results).items())),
        "code_by_skills_affected": code_skills.most_common(),
        "code_by_findings": code_findings.most_common(),
        "desc_chars_dist": dist([r["desc_chars"] for r in results if r["desc_chars"] > 0]),
        "desc_missing_or_empty": sum(1 for r in results if r["desc_chars"] == 0),
        "desc_over_1024": sum(1 for r in results if r["desc_chars"] > 1024),
        "desc_plus_when_over_1536": sum(1 for r in results if r["desc_chars"] + r["when_chars"] > 1536),
        "desc_has_trigger_phrase": sum(1 for r in results if r["desc_has_trigger_phrase"]),
        "has_when_to_use": sum(1 for r in results if r["has_when_to_use"]),
        "name_matches_folder": sum(1 for r in results if r["name_matches_folder"]),
        "fm_unparsed": sum(1 for r in results if not r["fm_parsed"]),
        "skill_md_lines_dist": dist([r["skill_md_lines"] for r in results]),
        "body_lines_dist": dist([r["body_lines"] for r in results if r["body_lines"] is not None]),
        "files_dist": dist([r["files"] for r in results if r["files"] is not None]),
        "fm_key_frequency": collections.Counter(k for r in results for k in r["fm_keys"]).most_common(),
        "describe_simulate_synthetic_coinstall": describe,
        "pattern_labels": collections.Counter(
            lab for r in results for lab in r["pattern_labels"]).most_common(),
        "e030_license_field_findings": sum(r["e030_license_field"] for r in results),
        "per_repo": {},
    }
    for repo in per_repo:
        rs = [r for r in results if r["repo"] == repo]
        agg["per_repo"][repo] = {"n": len(rs),
            "pass": sum(1 for r in rs if r["errors"] == 0),
            "strict_pass": sum(1 for r in rs if r["errors"] == 0 and r["warnings"] == 0),
            "median_warnings": pct(sorted(r["warnings"] for r in rs), 50)}
    agg["top_counterexamples"] = [
        {"repo": r["repo"], "path": r["path"], "url": r["url"], "errors": r["errors"],
         "warnings": r["warnings"], "codes": sorted(set(r["codes"]))}
        for r in sorted(results, key=lambda x: (-(x["errors"] or 0), -(x["warnings"] or 0)))[:10]]
    with open(OUT, "w") as f:
        json.dump({"aggregate": agg, "skills": results,
                   "repos": man["repos"], "download_errors": man.get("download_errors", [])},
                  f, indent=1, ensure_ascii=False)
    print(json.dumps({k: agg[k] for k in ("pipefit_version", "n_skills", "pass_errors0",
          "strict_pass_warn0", "with_warnings_only")}, indent=1))
    print("top codes (skills affected):", agg["code_by_skills_affected"][:12])
    print("describe:", json.dumps(describe)[:500])
    print("->", OUT)

if __name__ == "__main__":
    main()
