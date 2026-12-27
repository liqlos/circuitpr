"""Measure repeated formal reviews at different commits on the preregistered subset."""
import argparse
import collections
import datetime as dt
import json
from pathlib import Path
import statistics

from sample import output_directory, ACTOR, RATE, API, OUT, actor, instant


def select():
    groups = collections.defaultdict(list)
    for line in (OUT / "sample-prs.jsonl").read_text().splitlines():
        row = json.loads(line)
        groups[row["repo"], row["year"]].append(row)
    for (repo, year), rows in groups.items():
        rows.sort(key=lambda r: (r["created_at"], r["number"]))
        n = min(12, len(rows))
        indices = [round(i * (len(rows)-1)/(n-1)) for i in range(n)] if n > 1 else list(range(n))
        yield repo, year, [rows[i] for i in indices]


def fetch(api, repo, rows):
    owner, name = repo.split("/")
    for start in range(0, len(rows), 10):
        batch = rows[start:start+10]
        fields = []
        for r in batch:
            number = r["number"]
            fields.append(f"""p{number}:pullRequest(number:{number}) {{
              author {{ {ACTOR} }} headRefOid
              reviews(first:50) {{ pageInfo {{ hasNextPage }}
                nodes {{ submittedAt state author {{ {ACTOR} }} commit {{ oid }} }}
              }}
            }}""")
        query = f"query {{ repository(owner:{json.dumps(owner)},name:{json.dumps(name)}) {{ {' '.join(fields)} }} {RATE} }}"
        data = api(query)["repository"]
        for r in batch:
            yield r, data[f"p{r['number']}"]


def evaluate(row, data):
    result = {k: row[k] for k in ("repo", "year", "number", "url", "created_at")}
    result.update(status="complete", events=[], distinct_sha=False, same_reviewer_distinct_sha=False)
    if not data:
        result["status"] = "missing_pr"
        return result
    _, author = actor(data["author"])
    if not author:
        result["status"] = "unknown_pr_author"
        return result
    if data["reviews"]["pageInfo"]["hasNextPage"]:
        result["status"] = "truncated_reviews"
        return result
    start = instant(row["created_at"])
    end = start + dt.timedelta(days=7)
    reviews = []
    for rev in data["reviews"]["nodes"]:
        when = instant(rev["submittedAt"])
        if not when or rev["state"] == "PENDING" or not start <= when <= end:
            continue
        kind, login = actor(rev["author"])
        if kind == "bot" or login == author:
            continue
        if kind != "human":
            result["status"] = "unknown_review_author"
            return result
        oid = (rev["commit"] or {}).get("oid")
        if not oid:
            result["status"] = "missing_review_commit"
            return result
        reviews.append((when, login, oid))
    reviews.sort(key=lambda r: r[0])
    people, commits = {}, {}
    previous = {}
    for when, login, oid in reviews:
        person = people.setdefault(login, len(people) + 1)
        commit = commits.setdefault(oid, len(commits) + 1)
        result["events"].append({"submitted_at": when.isoformat(), "reviewer": person,
                                  "commit": commit, "matches_current_head": oid == data["headRefOid"] if data["headRefOid"] else None})
        if person in previous:
            prior_time, prior_oid = previous[person]
            if prior_time < when and prior_oid != oid:
                result["same_reviewer_distinct_sha"] = True
        previous[person] = (when, oid)
    result["distinct_sha"] = any(a[0] < b[0] and a[2] != b[2] for a in reviews for b in reviews)
    return result


def main():
    global OUT
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--input-dir", type=Path, default=OUT, help="Directory containing the sample inputs")
    args = output_directory(parser)
    OUT = args.input_dir
    api = API()
    results = []
    for repo, year, rows in select():
        results.extend(evaluate(row, data) for row, data in fetch(api, repo, rows))
        print(f"{repo} {year}: {len(rows)} PR, {api.calls} calls / cost {api.cost}", flush=True)
    with (args.out_dir / "rereview-prs.jsonl").open("w") as f:
        for r in results:
            f.write(json.dumps(r, ensure_ascii=False) + "\n")
    summary = []
    for repo, year, _ in select():
        rs = [r for r in results if r["repo"] == repo and r["year"] == year]
        valid = [r for r in rs if r["status"] == "complete"]
        summary.append({"repo":repo, "year":year, "sample":len(rs), "complete":len(valid),
                        "excluded":dict(collections.Counter(r["status"] for r in rs if r["status"] != "complete")),
                        "any_distinct_sha":sum(r["distinct_sha"] for r in valid),
                        "same_reviewer_distinct_sha":sum(r["same_reviewer_distinct_sha"] for r in valid)})
    (args.out_dir / "rereview-summary.json").write_text(json.dumps(summary, ensure_ascii=False, indent=2) + "\n")


if __name__ == "__main__":
    main()
