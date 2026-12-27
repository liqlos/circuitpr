"""Measure public PR intake and a fixed systematic sample through GitHub GraphQL."""
import argparse
import datetime as dt
import json
import math
from pathlib import Path
import statistics
import subprocess
import time

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "research/workflow"
CACHE = ROOT / ".tools/pr-lab/workflow"
REPOS = ("tokio-rs/tokio", "apache/datafusion", "rust-lang/cargo", "astral-sh/ruff",
         "ratatui/ratatui", "cberner/redb", "embassy-rs/embassy", "apache/arrow-rs")
YEARS = (2024, 2025, 2026)
UTC = dt.timezone.utc


def output_directory(parser):
    parser.add_argument("--out-dir", type=Path, required=True, help="New directory for collected results")
    args = parser.parse_args()
    try:
        args.out_dir.mkdir(parents=True)
    except FileExistsError:
        parser.error(f"Output directory already exists: {args.out_dir}")
    return args


def instant(s):
    return dt.datetime.fromisoformat(s.replace("Z", "+00:00")) if s else None


def actor(a):
    if not a:
        return "unknown", None
    login = a.get("login")
    if a.get("__typename") == "Bot" or (login or "").lower().endswith("[bot]"):
        return "bot", login
    return ("human", login) if login else ("unknown", None)


class API:
    def __init__(self):
        self.calls = self.cost = 0

    def __call__(self, query):
        raw = subprocess.run(["gh", "api", "graphql", "--input", "-"],
                             input=json.dumps({"query": query}), text=True,
                             capture_output=True, check=True)
        data = json.loads(raw.stdout)
        if data.get("errors"):
            raise RuntimeError(json.dumps(data["errors"]))
        rate = data["data"]["rateLimit"]
        self.calls += 1
        self.cost += rate["cost"]
        if self.cost > 1100:
            raise RuntimeError(f"GraphQL cost budget exceeded: {self.cost}")
        return data["data"]


ACTOR = "__typename ... on User { login } ... on Bot { login } ... on Organization { login }"
RATE = "rateLimit { cost remaining }"


def search(api, repo, start, end):
    # Search's hard 1000-item cap requires splitting busy intervals.
    query = f"repo:{repo} is:pr created:{start.isoformat()}..{end.isoformat()} sort:created-asc"
    page = None
    items = []
    total = None
    while True:
        cursor = "" if page is None else f", after:{json.dumps(page)}"
        q = f"""query {{ search(query:{json.dumps(query)}, type:ISSUE, first:100{cursor}) {{
          issueCount pageInfo {{ hasNextPage endCursor }}
          nodes {{ ... on PullRequest {{ number createdAt closedAt mergedAt author {{ {ACTOR} }} }} }}
        }} {RATE} }}"""
        d = api(q)["search"]
        if total is None:
            total = d["issueCount"]
        elif d["issueCount"] != total:
            raise RuntimeError(f"Search count changed: {repo} {start}")
        if total > 1000:
            if start == end:
                raise RuntimeError(f"More than 1000 PR in one day: {repo} {start}")
            mid = start + (end - start) // 2
            a = search(api, repo, start, mid)
            b = search(api, repo, mid + dt.timedelta(days=1), end)
            if len(a) + len(b) != total:
                raise RuntimeError(f"Split count mismatch {repo} {start}: {len(a)}+{len(b)} != {total}")
            return a + b
        items.extend(n for n in d["nodes"] if n)
        if not d["pageInfo"]["hasNextPage"]:
            break
        page = d["pageInfo"]["endCursor"]
    if len(items) != total or len({n["number"] for n in items}) != total:
        raise RuntimeError(f"Search incomplete: {repo} {start} {len(items)}/{total}")
    return items


def details(api, repo, numbers):
    owner, name = repo.split("/")
    found = {}
    for offset in range(0, len(numbers), 10):
        subset = numbers[offset:offset+10]
        fields = []
        for n in subset:
            fields.append(f"""p{n}:pullRequest(number:{n}) {{
              number additions deletions changedFiles
              reviews(first:50) {{ pageInfo {{ hasNextPage }} nodes {{ submittedAt state author {{ {ACTOR} }} }} }}
              commits(last:30) {{ pageInfo {{ hasPreviousPage }} nodes {{ commit {{ committedDate }} }} }}
            }}""")
        q = f"query {{ repository(owner:{json.dumps(owner)},name:{json.dumps(name)}) {{ {' '.join(fields)} }} {RATE} }}"
        d = api(q)["repository"]
        for n in subset:
            found[n] = d[f"p{n}"]
            if not found[n]:
                raise RuntimeError(f"Missing {repo}#{n}")
    return found


def quantile(xs, p):
    if not xs:
        return None
    xs = sorted(xs)
    return xs[max(0, math.ceil(p * len(xs)) - 1)]


def measure(api, repo, year):
    start, end = dt.date(year,10,1), dt.date(year,10,14)
    cutoff = dt.datetime.combine(end + dt.timedelta(days=1), dt.time(), UTC)
    prs = sorted(search(api, repo, start, end), key=lambda r: (r["createdAt"],r["number"]))
    authors = {kind: set() for kind in ("human","bot","unknown")}
    for r in prs:
        kind, login = actor(r["author"])
        authors[kind].add(login or f"unknown:{r['number']}")
    count = min(30,len(prs))
    indices = [round(i*(len(prs)-1)/(count-1)) for i in range(count)] if count > 1 else list(range(count))
    chosen = [prs[i] for i in indices]
    data = details(api, repo, [r["number"] for r in chosen])
    rows = []
    for r in chosen:
        d = data[r["number"]]
        ak, author = actor(r["author"])
        reviews, bots, unknown, own = [], 0, 0, 0
        for review in d["reviews"]["nodes"]:
            kind, login = actor(review["author"])
            when = instant(review["submittedAt"])
            if not when or review["state"] == "PENDING":
                continue
            if kind == "bot":
                bots += 1
            elif kind == "unknown" or not author:
                unknown += 1
            elif login == author:
                own += 1
            elif kind == "human":
                reviews.append(when)
        reviews.sort()
        created = instant(r["createdAt"])
        commits = sorted(instant(c["commit"]["committedDate"]) for c in d["commits"]["nodes"])
        # A later formal human review following a commit dated after a previous review.
        # At most one count per review, and only when such a commit is visible.
        rounds = sum(any(prev < c <= nxt for c in commits) for prev,nxt in zip(reviews,reviews[1:]))
        rows.append({
            "repo":repo,"year":year,"number":r["number"],"url":f"https://github.com/{repo}/pull/{r['number']}",
            "created_at":r["createdAt"],"closed_at":r["closedAt"],"merged_at":r["mergedAt"],
            "author_type":ak,"additions":d["additions"],"deletions":d["deletions"],
            "files":d["changedFiles"],"first_human_review_at":reviews[0].isoformat() if reviews else None,
            "first_human_review_hours":round((reviews[0]-created).total_seconds()/3600,3) if reviews else None,
            "human_reviews":len(reviews),"bot_reviews":bots,"unknown_reviews":unknown,"own_reviews":own,
            "review_within_24h":bool(reviews and reviews[0] <= created + dt.timedelta(hours=24)),
            "review_within_7d":bool(reviews and reviews[0] <= created + dt.timedelta(days=7)),
            "review_truncated":d["reviews"]["pageInfo"]["hasNextPage"],
            "commits_truncated":d["commits"]["pageInfo"]["hasPreviousPage"],
            "review_commit_review_proxy":rounds,
            "review_by_window_end":bool(reviews and reviews[0] < cutoff),
            "open_at_window_end_proxy":not r["closedAt"] or instant(r["closedAt"]) >= cutoff,
        })
    size = [r["additions"]+r["deletions"] for r in rows]
    files = [r["files"] for r in rows]
    waits = [r["first_human_review_hours"] for r in rows if r["first_human_review_hours"] is not None]
    summary = {
        "repo":repo,"year":year,"intake":len(prs),
        "unique_human_authors":len(authors["human"]),"unique_bot_authors":len(authors["bot"]),
        "human_authored_prs":sum(actor(r["author"])[0]=="human" for r in prs),
        "bot_authored_prs":sum(actor(r["author"])[0]=="bot" for r in prs),
        "unknown_author_prs":sum(actor(r["author"])[0]=="unknown" for r in prs),
        "sample":len(rows),"lines_median":statistics.median(size) if size else None,
        "lines_p90":quantile(size,.9),"files_median":statistics.median(files) if files else None,
        "files_p90":quantile(files,.9),"human_reviewed":len(waits),
        "human_review_by_window_end":sum(r["review_by_window_end"] for r in rows),
        "no_human_review":len(rows)-len(waits),
        "human_review_within_24h":sum(r["review_within_24h"] for r in rows),
        "human_review_within_7d":sum(r["review_within_7d"] for r in rows),
        "review_hours_median_among_reviewed":statistics.median(waits) if waits else None,
        "review_hours_p90_among_reviewed":quantile(waits,.9),
        "with_bot_review":sum(r["bot_reviews"]>0 for r in rows),
        "review_commit_review_proxy":sum(r["review_commit_review_proxy"] for r in rows),
        "truncated_review_prs":sum(r["review_truncated"] for r in rows),
        "truncated_commit_prs":sum(r["commits_truncated"] for r in rows),
        "open_at_window_end_proxy":sum(r["open_at_window_end_proxy"] for r in rows),
    }
    return summary,rows



def upgrade(api, repo, year, summary, rows):
    """Upgrade earlier cached measurements without repeating detail requests."""
    if "human_authored_prs" not in summary:
        prs=search(api,repo,dt.date(year,10,1),dt.date(year,10,14))
        if len(prs)!=summary["intake"]:
            raise RuntimeError(f"Intake changed during collection: {repo} {year}")
        for kind in ("human","bot"):
            summary[f"{kind}_authored_prs"]=sum(actor(r["author"])[0]==kind for r in prs)
    for r in rows:
        created=instant(r["created_at"])
        review=instant(r["first_human_review_at"])
        for suffix,delta in (("24h",dt.timedelta(hours=24)),("7d",dt.timedelta(days=7))):
            r[f"review_within_{suffix}"]=bool(review and review<=created+delta)
    for suffix in ("24h","7d"):
        summary[f"human_review_within_{suffix}"]=sum(r[f"review_within_{suffix}"] for r in rows)
    return summary,rows



def repository_metadata(api):
    fields=[]
    for i,repo in enumerate(REPOS):
        owner,name=repo.split("/")
        fields.append(f"r{i}:repository(owner:{json.dumps(owner)},name:{json.dumps(name)}) {{ nameWithOwner createdAt isArchived isPrivate }}")
    response=api("query { "+" ".join(fields)+" "+RATE+" }")
    result=[]
    for i,repo in enumerate(REPOS):
        item=response[f"r{i}"]
        if not item or item["isPrivate"] or instant(item["createdAt"])>=dt.datetime(2024,10,1,tzinfo=UTC):
            raise RuntimeError(f"Repository not public and continuous across the windows: {repo}")
        result.append({"requested":repo,**item})
    return result


def main():
    p=argparse.ArgumentParser()
    p.add_argument("--repo",choices=REPOS,action="append")
    p.add_argument("--year",type=int,choices=YEARS,action="append")
    p.add_argument("--resume",action="store_true")
    args=output_directory(p)
    CACHE.mkdir(parents=True,exist_ok=True)
    api=API()
    if not args.repo and not args.year:
        meta=repository_metadata(api)
        (args.out_dir/"sample-repos.json").write_text(json.dumps(meta,ensure_ascii=False,indent=2)+"\n")
    summaries,rows=[],[]
    for repo in args.repo or REPOS:
        for year in args.year or YEARS:
            cache=CACHE / f"{repo.replace('/','__')}-{year}.json"
            if args.resume and cache.exists():
                s,r=json.loads(cache.read_text())
                s,r=upgrade(api,repo,year,s,r)
                cache.write_text(json.dumps([s,r],ensure_ascii=False))
            else:
                s,r=measure(api,repo,year)
                cache.write_text(json.dumps([s,r],ensure_ascii=False))
            summaries.append(s)
            rows.extend(r)
            print(f"{repo} {year}: {s['intake']} PR, {s['sample']} sampled; API {api.calls} calls/{api.cost} cost",flush=True)
    if not args.repo and not args.year:
        (args.out_dir/"sample-summary.json").write_text(json.dumps(summaries,ensure_ascii=False,indent=2)+"\n")
        with (args.out_dir/"sample-prs.jsonl").open("w") as f:
            for r in rows:
                f.write(json.dumps(r,ensure_ascii=False)+"\n")
    else:
        print("Partial run, cached only",flush=True)


if __name__=="__main__":
    main()
