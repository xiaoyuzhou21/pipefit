#!/usr/bin/env python3
"""Collect a stratified sample of public Agent Skills for pipefit benchmarking.

Method (2026-12-28):
- Fixed list of 18 public GitHub repos found via GitHub repo search
  (topic:agent-skills / topic:claude-skills / "claude code skills" /
  "agent skills", star-sorted) plus official catalogs (anthropics, openai,
  vercel-labs). Mega-aggregators that re-host other repos' skills
  (e.g. sickn33/agentic-awesome-skills, ComposioHQ/awesome-claude-skills)
  are excluded to avoid double-counting copied skills.
- Pool: every `*/SKILL.md` in the repo tree at the pinned commit, excluding
  repo-root SKILL.md (the unit would be the whole repo, not a skill package),
  paths under examples/example/bench/tests/test/fixtures/fixture, and skills
  nested inside another skill dir (shallowest kept).
- Per repo: sort pool by path, take up to 16 evenly-spaced candidates
  (stride sampling); final analysis keeps the first 12 per repo whose
  SKILL.md content hash is globally unique.
- Files are fetched as plain blobs via raw.githubusercontent.com at the
  pinned commit SHA and written under /tmp. Nothing downloaded is executed,
  no git checkout is performed (no hooks/filters), symlinks are recorded
  from tree metadata but never created, and files >2 MiB are replaced by
  sparse zero-filled placeholders of the correct size (recorded).
"""
import concurrent.futures, hashlib, json, os, subprocess, sys, urllib.parse, urllib.request

REPOS = [
    "anthropics/skills", "obra/superpowers", "mattpocock/skills",
    "addyosmani/agent-skills", "coreyhaines31/marketingskills",
    "wshobson/agents", "obsidianmd/obsidian-skills",
    "JuliusBrussee/caveman", "DietrichGebert/ponytail",
    "elementalsouls/Claude-BugHunter", "Donchitos/Claude-Code-Game-Studios",
    "zhaoxuya520/reverse-skill", "openai/skills", "vercel-labs/agent-skills",
    "affaan-m/ECC", "Imbad0202/academic-research-skills",
    "muratcankoylan/Agent-Skills-for-Context-Engineering",
    "daymade/claude-code-skills",
]
EXCLUDE_SEGMENTS = {"examples", "example", "bench", "tests", "test", "fixtures", "fixture"}
CANDIDATES_PER_REPO = 16
MAX_FETCH_BYTES = 2 * 1024 * 1024
OUT = "/tmp/pipefit-bench/skills"
MANIFEST = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "data", "sample-manifest.json")

def gh_api(path):
    out = subprocess.run(["gh", "api", path], capture_output=True, text=True, timeout=120)
    if out.returncode != 0:
        raise RuntimeError(f"gh api {path}: {out.stderr.strip()[:200]}")
    return json.loads(out.stdout)

def fetch(url):
    import time
    last = None
    for attempt in range(4):
        try:
            req = urllib.request.Request(url, headers={"User-Agent": "pipefit-benchmark/1.0"})
            with urllib.request.urlopen(req, timeout=60) as r:
                return r.read()
        except Exception as ex:  # e.g. raw CDN 503 under concurrency
            last = ex; time.sleep(2 * (attempt + 1))
    raise last

def main():
    os.makedirs(OUT, exist_ok=True)
    manifest = {"repos": [], "skills": []}
    jobs = []  # (url, dest, size)
    for repo in REPOS:
        meta = gh_api(f"repos/{repo}")
        branch = meta["default_branch"]
        commit = gh_api(f"repos/{repo}/commits/{branch}")["sha"]
        tree = gh_api(f"repos/{repo}/git/trees/{commit}?recursive=1")
        entries = tree.get("tree", [])
        pool = []
        for e in entries:
            p = e["path"]
            if not p.endswith("/SKILL.md"):
                continue
            d = p[: -len("/SKILL.md")]
            if EXCLUDE_SEGMENTS & set(d.split("/")):
                continue
            pool.append(d)
        pool.sort()
        # drop skills nested inside another skill dir
        shallow = [d for d in pool if not any(d != o and d.startswith(o + "/") for o in pool)]
        nested_dropped = len(pool) - len(shallow)
        pool = shallow
        n = len(pool)
        k = min(CANDIDATES_PER_REPO, n)
        idx = sorted({(i * n) // k for i in range(k)}) if k else []
        chosen = [pool[i] for i in idx]
        manifest["repos"].append({
            "repo": repo, "commit": commit, "branch": branch,
            "stars_at_collect": meta["stargazers_count"],
            "license_spdx": (meta.get("license") or {}).get("spdx_id"),
            "repo_size_kb": meta["size"], "tree_truncated": tree.get("truncated", False),
            "pool_skills": n, "nested_dropped": nested_dropped,
            "candidates": len(chosen),
        })
        print(f"{repo}: pool={n} candidates={len(chosen)} commit={commit[:12]}", flush=True)
        slug = repo.replace("/", "__")
        for ci, d in enumerate(chosen):
            # keep original folder name as basename: W024 checks name vs folder
            dest_root = os.path.join(OUT, slug, f"{ci:02d}", os.path.basename(d))
            files, symlinks, placeholders, total_bytes = [], 0, 0, 0
            for e in entries:
                p = e["path"]
                if p != d and not p.startswith(d + "/"):
                    continue
                rel = p[len(d):].lstrip("/")
                if not rel:
                    continue
                dest = os.path.normpath(os.path.join(dest_root, rel))
                assert dest.startswith(os.path.normpath(dest_root) + os.sep), dest
                if e["type"] == "tree":
                    os.makedirs(dest, exist_ok=True)
                elif e["type"] == "blob":
                    if e.get("mode") == "120000":
                        symlinks += 1
                        continue
                    size = e.get("size", 0)
                    total_bytes += size
                    files.append(rel)
                    os.makedirs(os.path.dirname(dest), exist_ok=True)
                    if size > MAX_FETCH_BYTES:
                        placeholders += 1
                        with open(dest, "wb") as f:
                            f.truncate(size)
                    else:
                        url = f"https://raw.githubusercontent.com/{repo}/{commit}/" + urllib.parse.quote(p)
                        jobs.append((url, dest))
                elif e["type"] == "commit":
                    symlinks += 1  # submodule: recorded, not fetched
            manifest["skills"].append({
                "repo": repo, "commit": commit, "path": d, "local_dir": dest_root,
                "candidate_index": ci, "files_in_tree": len(files),
                "bytes_in_tree": total_bytes, "symlinks_not_created": symlinks,
                "large_file_placeholders": placeholders,
            })
    print(f"downloading {len(jobs)} files...", flush=True)
    errors = []
    def dl(job):
        url, dest = job
        try:
            data = fetch(url)
            with open(dest, "wb") as f:
                f.write(data)
        except Exception as ex:
            errors.append({"url": url, "error": str(ex)[:200]})
    with concurrent.futures.ThreadPoolExecutor(max_workers=6) as ex:
        list(ex.map(dl, jobs))
    # hash SKILL.md for dedupe; drop candidates whose SKILL.md failed to download
    kept = []
    for s in manifest["skills"]:
        sm = os.path.join(s["local_dir"], "SKILL.md")
        if os.path.isfile(sm):
            s["skill_md_sha256"] = hashlib.sha256(open(sm, "rb").read()).hexdigest()
            s["skill_md_bytes"] = os.path.getsize(sm)
            kept.append(s)
        else:
            s["download_failed"] = True
            kept.append(s)
    manifest["download_errors"] = errors
    manifest["skills"] = kept
    with open(MANIFEST, "w") as f:
        json.dump(manifest, f, indent=1, ensure_ascii=False)
    print(f"manifest: {len(kept)} candidates, {len(errors)} download errors -> {MANIFEST}")

if __name__ == "__main__":
    main()
