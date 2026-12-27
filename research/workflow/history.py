"""Describe pinned PR, first human review, and unmerged target histories."""
import argparse
import collections
import datetime as dt
import json
from pathlib import Path
import math
import subprocess
from urllib.parse import quote

from sample import output_directory, OUT, ACTOR, actor


def api(args, payload=None):
    result = subprocess.run(["gh", "api", *args], input=payload, text=True, capture_output=True)
    if result.returncode:
        raise RuntimeError("GitHub request unavailable")
    try:
        value = json.loads(result.stdout)
    except json.JSONDecodeError as exc:
        raise RuntimeError("invalid GitHub response") from exc
    if isinstance(value, dict) and value.get("errors"):
        raise RuntimeError("GitHub GraphQL request failed")
    return value


def pr_history(repo, number):
    owner, name = repo.split("/")
    cursor = None
    reviews = []
    complete = False
    meta = None
    for _ in range(10):
        after = "" if cursor is None else ", after:" + json.dumps(cursor)
        query = f"""query {{
          repository(owner:{json.dumps(owner)}, name:{json.dumps(name)}) {{
            pullRequest(number:{number}) {{
              createdAt closedAt mergedAt merged baseRefName baseRefOid headRefOid
              baseRef {{ target {{ oid ... on Commit {{ committedDate }} }} }}
              author {{ {ACTOR} }}
              reviews(first:100{after}) {{
                pageInfo {{ hasNextPage endCursor }}
                nodes {{ submittedAt state url commit {{ oid }} author {{ {ACTOR} }} }}
              }}
            }}
          }}
        }}"""
        response = api(["graphql", "--input", "-"], json.dumps({"query": query}))
        data = response["data"]["repository"]["pullRequest"]
        if not data:
            raise RuntimeError("PR unavailable")
        if meta is None:
            meta = {k: data[k] for k in ("createdAt", "closedAt", "mergedAt", "merged",
                                         "baseRefName", "baseRefOid", "headRefOid", "baseRef")}
            _, author = actor(data["author"])
        for review in data["reviews"]["nodes"]:
            when = review["submittedAt"]
            kind, login = actor(review["author"])
            if (when and review["state"] != "PENDING" and author and kind == "human"
                    and (review["author"] or {}).get("__typename") == "User" and login != author):
                reviews.append({"submitted_at": when, "url": review["url"],
                                "commit": (review["commit"] or {}).get("oid"), "state": review["state"]})
        page = data["reviews"]["pageInfo"]
        if not page["hasNextPage"]:
            complete = True
            break
        cursor = page["endCursor"]
    reviews.sort(key=lambda r: (r["submitted_at"], r["url"]))
    return meta, (reviews[0] if reviews else None), complete, bool(author)


def areas(paths):
    return dict(sorted(collections.Counter(p.split("/", 1)[0] if "/" in p else "(root)" for p in paths).items()))


def compare(repo, base, head):
    url = f"https://github.com/{repo}/compare/{base}...{head}"
    select = '{merge_base:.merge_base_commit.sha,status,ahead_by,behind_by,files:[(.files // [])[] | .filename]}'
    try:
        data = api([f"repos/{repo}/compare/{base}...{head}?per_page=1", "--jq", select])
    except RuntimeError as exc:
        return {"url": url, "base": base, "head": head, "unavailable": str(exc)}
    paths = data["files"]
    cap = len(paths) >= 300
    return {"url": url, "base": base, "head": head, "merge_base": data["merge_base"],
            "status": data["status"], "ahead_by": data["ahead_by"], "behind_by": data["behind_by"],
            "file_count": None if cap else len(paths), "listed_files": len(paths),
            "possibly_truncated": cap, "areas": areas(paths), "_paths": paths}


def overlap(comparison, official_paths):
    result = dict(comparison)
    if "_paths" not in result:
        return result
    paths = set(result.pop("_paths"))
    official = set(official_paths)
    result["listed_shared_with_official"] = len(paths & official)
    result["listed_outside_official"] = len(paths - official)
    result["official_not_in_comparison"] = None if result["possibly_truncated"] else len(official - paths)
    return result


def measure(pair):
    repo, number = pair["repo"], pair["number"]
    source = pair["source"]
    official_paths = [f["path"] for f in pair["files"]]
    official = {"base": source["base_ref"], "merge_base": source["merge_base"], "head": source["head"],
                "file_count": len(official_paths), "areas": areas(official_paths),
                "url": f"https://github.com/{repo}/compare/{source['base_ref']}...{source['head']}"}
    result = {"repo": repo, "number": number, "pr_url": pair["url"], "official": official}
    try:
        meta, review, complete, author_known = pr_history(repo, number)
    except RuntimeError as exc:
        result["unavailable"] = str(exc)
        return result
    result["pr"] = {"created_at": meta["createdAt"], "closed_at": meta["closedAt"], "merged_at": meta["mergedAt"],
                    "merged": meta["merged"], "base_name": meta["baseRefName"],
                    "observed_base": meta["baseRefOid"], "observed_head": meta["headRefOid"],
                    "review_pages_complete": complete, "author_known": author_known}
    official_compare = compare(repo, source["base_ref"], source["head"])
    result["official_compare"] = overlap(official_compare, official_paths)
    result["first_human_review"] = review
    if review and complete and review["commit"]:
        review_compare = (official_compare if review["commit"] == source["head"]
                          else compare(repo, source["base_ref"], review["commit"]))
        result["review_compare"] = overlap(review_compare, official_paths)
    else:
        result["review_compare"] = {"unavailable": "no complete first human review with commit"}
    if meta["closedAt"] and not meta["merged"]:
        target = (meta["baseRef"] or {}).get("target")
        if target:
            current = compare(repo, target["oid"], source["head"])
            current["target_committed_at"] = target.get("committedDate")
            current["target_commit_url"] = f"https://github.com/{repo}/commit/{target['oid']}"
            current["target_url"] = f"https://github.com/{repo}/tree/{quote(meta['baseRefName'], safe='/')}"
            result["current_target_compare"] = overlap(current, official_paths)
        else:
            result["current_target_compare"] = {"unavailable": "target branch unavailable"}
    return result


def closed_size():
    rows = [json.loads(line) for line in (OUT / "sample-prs.jsonl").read_text().splitlines()]
    rows = [r for r in rows if r["year"] == 2026]
    sizes = sorted(r["additions"] + r["deletions"] for r in rows)
    threshold = sizes[math.ceil(.9 * len(sizes)) - 1]
    groups = {}
    for label, subset in (("at_or_above_p90", [r for r in rows if r["additions"] + r["deletions"] >= threshold]),
                          ("below_p90", [r for r in rows if r["additions"] + r["deletions"] < threshold])):
        closed = [r for r in subset if r["closed_at"] and not r["merged_at"]]
        groups[label] = {"total": len(subset), "closed_unmerged": len(closed),
                         "closed_unmerged_urls": [r["url"] for r in closed]}
    return {"population": "2026 systematic sample, not all PRs", "p90_lines": threshold, "groups": groups}


def main():
    global OUT
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--input-dir", type=Path, default=OUT, help="Directory containing the sample inputs")
    args = output_directory(parser)
    OUT = args.input_dir
    pairs = json.loads((OUT / "pairs.json").read_text())
    report = {"captured_at": dt.datetime.now(dt.timezone.utc).isoformat(),
              "pairs": [measure(pair) for pair in pairs], "size_closed_proxy": closed_size()}
    (args.out_dir / "history.json").write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n")


if __name__ == "__main__":
    main()
