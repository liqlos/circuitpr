"""Compare final formal human review revisions with observed PR heads."""
import argparse
import collections
import datetime as dt
import functools
import json
from pathlib import Path
import subprocess

from sample import output_directory, ACTOR, OUT, actor, instant

CALL_LIMIT = 1100


class GitHub:
    def __init__(self):
        self.calls = 0

    def api(self, args, payload=None):
        if self.calls >= CALL_LIMIT:
            raise RuntimeError("API budget exhausted")
        self.calls += 1
        try:
            p = subprocess.run(["gh", "api", *args], input=payload, text=True, capture_output=True, timeout=90)
        except subprocess.TimeoutExpired as exc:
            raise RuntimeError("GitHub request timed out") from exc
        if p.returncode:
            raise RuntimeError("GitHub request unavailable")
        try:
            d = json.loads(p.stdout)
        except json.JSONDecodeError as exc:
            raise RuntimeError("invalid GitHub response") from exc
        if isinstance(d, dict) and d.get("errors"):
            raise RuntimeError("GitHub GraphQL request failed")
        return d

    def graph(self, q):
        return self.api(["graphql", "--input", "-"], json.dumps({"query": q}))["data"]

    @functools.lru_cache(maxsize=256)
    def comparison(self, repo, before, after):
        fields = '{status,merge_base:.merge_base_commit.sha,ahead_by,behind_by,files:[(.files // [])[]|{path:.filename,previous:.previous_filename,status,additions,deletions,patch_present:(.patch!=null)}]}'
        return self.api([f"repos/{repo}/compare/{before}...{after}?per_page=1", "--jq", fields])

    @functools.lru_cache(maxsize=8)
    def tree(self, repo, commit):
        meta = self.api([f"repos/{repo}/git/commits/{commit}", "--jq", "{tree:.tree.sha}"])["tree"]
        tree = self.api([f"repos/{repo}/git/trees/{meta}?recursive=1", "--jq",
                         '{truncated, entries:[.tree[]|select(.type!="tree")|[.path,.sha,.mode,.type]]}'])
        if tree["truncated"]:
            raise RuntimeError("Git tree truncated")
        return {path: (sha, mode, kind) for path, sha, mode, kind in tree["entries"]}

    @functools.lru_cache(maxsize=256)
    def official_files(self, repo, number, expected):
        if expected > 300:
            raise RuntimeError("PR file list exceeds measurement limit")
        paths = set()
        for page in range(1, max(1, (expected + 99) // 100) + 1):
            rows = self.api([f"repos/{repo}/pulls/{number}/files?per_page=100&page={page}",
                             "--jq", '[.[]|.filename]'])
            paths.update(rows)
        if len(paths) != expected:
            raise RuntimeError("PR file list count mismatch")
        return paths


def inputs():
    sample = {(r["repo"], r["number"]): r for line in (OUT / "sample-prs.jsonl").read_text().splitlines()
              if (r := json.loads(line))}
    selected = [json.loads(line) for line in (OUT / "rereview-prs.jsonl").read_text().splitlines()]
    keys = [(r["repo"], r["number"]) for r in selected]
    if len(keys) != len(set(keys)) or any(k not in sample for k in keys):
        raise RuntimeError("invalid fixed sample intersection")
    return [sample[k] for k in keys]


def metadata(api, repo, numbers):
    owner, name = repo.split("/")
    fields = []
    for n in numbers:
        fields.append(f"""p{n}:pullRequest(number:{n}) {{
          createdAt mergedAt headRefOid changedFiles author {{ {ACTOR} }}
          commits(last:1) {{ totalCount nodes {{ commit {{ oid }} }} }}
          reviews(first:100) {{ pageInfo {{ hasNextPage endCursor }}
            nodes {{ submittedAt state url commit {{ oid }} author {{ {ACTOR} }} }} }}
        }}""")
    q = f"query {{ repository(owner:{json.dumps(owner)},name:{json.dumps(name)}) {{ {' '.join(fields)} }} }}"
    result = api.graph(q)["repository"]
    return {n: result[f"p{n}"] for n in numbers}


def remaining_reviews(api, repo, n, first):
    reviews = list(first["nodes"])
    page = first["pageInfo"]
    owner, name = repo.split("/")
    for _ in range(9):
        if not page["hasNextPage"]:
            return reviews, True
        cursor = json.dumps(page["endCursor"])
        q = f"""query {{ repository(owner:{json.dumps(owner)},name:{json.dumps(name)}) {{
          pullRequest(number:{n}) {{ reviews(first:100,after:{cursor}) {{
            pageInfo {{ hasNextPage endCursor }}
            nodes {{ submittedAt state url commit {{ oid }} author {{ {ACTOR} }} }}
          }} }}
        }} }}"""
        more = api.graph(q)["repository"]["pullRequest"]["reviews"]
        reviews.extend(more["nodes"])
        page = more["pageInfo"]
    return reviews, not page["hasNextPage"]


def event(review):
    return {"submitted_at": review["submittedAt"], "state": review["state"], "url": review["url"],
            "commit": (review["commit"] or {}).get("oid")}


def last_events(meta, reviews, complete):
    author_kind, author = actor(meta["author"])
    if not author or not complete:
        return None, None, "unknown_author_or_incomplete_pages"
    merged = instant(meta["mergedAt"])
    human = []
    unknown = False
    boundary = False
    for r in reviews:
        when = instant(r["submittedAt"])
        if not when or r["state"] == "PENDING" or when > merged:
            continue
        kind, login = actor(r["author"])
        if kind == "unknown":
            unknown = True
        if kind != "human" or (r["author"] or {}).get("__typename") != "User" or login == author:
            continue
        if when == merged:
            boundary = True
            continue
        human.append(r)
    if unknown or boundary:
        return None, None, "unknown_reviewer_or_merge_boundary"
    human.sort(key=lambda r: (r["submittedAt"], r["url"]))

    def latest(items):
        if not items:
            return None, None
        same_time = [r for r in items if r["submittedAt"] == items[-1]["submittedAt"]]
        if len({(r["commit"] or {}).get("oid") for r in same_time}) > 1:
            return None, "ambiguous_last_timestamp"
        return event(items[-1]), None

    last, e1 = latest(human)
    approved, e2 = latest([r for r in human if r["state"] == "APPROVED"])
    return last, approved, e1 or e2


def tree_difference(api, repo, review, head, comp):
    if comp["status"] == "ahead" and comp["merge_base"] == review and len(comp["files"]) < 300:
        paths = set()
        for f in comp["files"]:
            paths.add(f["path"])
            if f["status"] == "renamed" and f["previous"]:
                paths.add(f["previous"])
        return paths, "compare_direct_descendant"
    before, after = api.tree(repo, review), api.tree(repo, head)
    return {p for p in before.keys() | after.keys() if before.get(p) != after.get(p)}, "direct_tree_metadata"


def rust_patches(comp, official):
    files = [f for f in comp["files"] if f["path"].endswith(".rs") and f["path"] in official
             and f["additions"] + f["deletions"] > 0]
    return {"rust_text_patch_in_official_overlap": sum(f["patch_present"] for f in files),
            "rust_patch_unknown_in_official_overlap": sum(not f["patch_present"] for f in files)}


def compare_event(api, repo, number, ev, head, file_count):
    if ev is None:
        return {"status": "no_review"}
    review = ev["commit"]
    if not review or not head:
        return {"status": "missing_sha"}
    if review == head:
        return {"status": "same_sha", "changed_paths": 0, "rust_paths": 0}
    url = f"https://github.com/{repo}/compare/{review}...{head}"
    out = {"status": "different_sha", "compare_url": url}
    try:
        comp = api.comparison(repo, review, head)
        out.update(relation=comp["status"], merge_base=comp["merge_base"],
                   ahead_by=comp["ahead_by"], behind_by=comp["behind_by"],
                   compare_listed_files=len(comp["files"]), compare_possibly_truncated=len(comp["files"]) >= 300)
        paths, method = tree_difference(api, repo, review, head, comp)
        out.update(tree_method=method, changed_paths=len(paths), rust_paths=sum(p.endswith(".rs") for p in paths))
        try:
            official = api.official_files(repo, number, file_count)
            shared = paths & official
            out.update(official_overlap=len(shared), outside_official=len(paths - official),
                       rust_in_official_overlap=sum(p.endswith(".rs") for p in shared))
            if method == "compare_direct_descendant":
                out.update(rust_patches(comp, official))
        except RuntimeError as exc:
            out["overlap_unavailable"] = str(exc)
    except RuntimeError as exc:
        out["tree_unavailable"] = str(exc)
    return out


def measure(api, row, meta):
    result = {"repo": row["repo"], "number": row["number"], "year": row["year"], "url": row["url"]}
    if not meta:
        result["eligibility"] = "pr_unavailable"
        return result
    result.update(created_at=meta["createdAt"], merged_at=meta["mergedAt"], head=meta["headRefOid"],
                  last_pr_commit=((meta["commits"]["nodes"] or [{}])[-1].get("commit") or {}).get("oid"),
                  changed_files=meta["changedFiles"])
    if not meta["mergedAt"]:
        result["eligibility"] = "not_merged"
        return result
    if not dt.timedelta(0) <= instant(meta["mergedAt"]) - instant(meta["createdAt"]) <= dt.timedelta(days=30):
        result["eligibility"] = "merged_outside_30d"
        return result
    result["eligibility"] = "merged_within_30d"
    result["head_matches_last_pr_commit"] = bool(result["head"] and result["head"] == result["last_pr_commit"])
    try:
        reviews, complete = remaining_reviews(api, row["repo"], row["number"], meta["reviews"])
        last, approved, issue = last_events(meta, reviews, complete)
    except RuntimeError as exc:
        result["review_unavailable"] = str(exc)
        return result
    result["review_pages_complete"] = complete
    if issue:
        result["review_unavailable"] = issue
        return result
    result["last_human"] = last
    result["last_approved"] = approved
    for label, ev in (("human_comparison", last), ("approved_comparison", approved)):
        result[label] = compare_event(api, row["repo"], row["number"], ev, meta["headRefOid"], meta["changedFiles"])
    return result


def summary(rows):
    out = {}
    for year in (2024, 2025, 2026):
        group = [r for r in rows if r["year"] == year]
        eligible = [r for r in group if r["eligibility"] == "merged_within_30d"]
        y = {"sample": len(group), "eligibility": dict(collections.Counter(r["eligibility"] for r in group)),
             "review_unavailable": sum("review_unavailable" in r for r in eligible),
             "head_matches_last_pr_commit": dict(collections.Counter(str(r["head_matches_last_pr_commit"]) for r in eligible))}
        for key in ("human_comparison", "approved_comparison"):
            counts = collections.Counter(r.get(key, {}).get("status", "unavailable") for r in eligible)
            mismatches = [r[key] for r in eligible if r.get(key, {}).get("status") == "different_sha"]
            y[key] = {"status": dict(counts),
                      "relations": dict(collections.Counter(r.get("relation", "unavailable") for r in mismatches)),
                      "tree_complete": sum("changed_paths" in r for r in mismatches),
                      "rust_paths": sum(bool(r.get("rust_paths")) for r in mismatches),
                      "rust_in_official_overlap": sum(bool(r.get("rust_in_official_overlap")) for r in mismatches),
                      "ahead_with_rust_text_patch": sum(bool(r.get("rust_text_patch_in_official_overlap")) for r in mismatches),
                      "rust_patch_unknown": sum(bool(r.get("rust_patch_unknown_in_official_overlap")) for r in mismatches),
                      "overlap_unavailable": sum("overlap_unavailable" in r for r in mismatches)}
        out[str(year)] = y
    return out


def safe_metadata(api, repo, numbers):
    try:
        return metadata(api, repo, numbers)
    except RuntimeError:
        if len(numbers) == 1:
            return {}
        middle = len(numbers) // 2
        return {**safe_metadata(api, repo, numbers[:middle]),
                **safe_metadata(api, repo, numbers[middle:])}


def main():
    global OUT
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--input-dir", type=Path, default=OUT, help="Directory containing the sample inputs")
    args = output_directory(parser)
    OUT = args.input_dir
    api = GitHub()
    rows = inputs()
    groups = collections.defaultdict(list)
    for r in rows:
        groups[r["repo"]].append(r)
    results = []
    for repo, group in groups.items():
        for i in range(0, len(group), 8):
            batch = group[i:i+8]
            metas = safe_metadata(api, repo, [r["number"] for r in batch])
            for row in batch:
                results.append(measure(api, row, metas.get(row["number"])))
        print(f"{repo}: {len(group)} PR, {api.calls} API calls", flush=True)
    report = {"captured_at": dt.datetime.now(dt.timezone.utc).isoformat(), "api_calls": api.calls,
              "summary": summary(results), "pairs": results}
    (args.out_dir / "last-review.json").write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n")


if __name__ == "__main__":
    main()
