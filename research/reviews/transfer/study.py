"""Automatic challenge generation from changed lines and their surrounding library."""

import json
import sys
from pathlib import Path
from collections import defaultdict
from monitor import routes, prepare, transition
from stack import replay

ROOT = Path(__file__).resolve().parent


def read(work, k):
    return [prepare(b) for b in json.loads((work / (k + ".json")).read_text())]


def explore(bodies):
    rows = []
    for j, b in enumerate(bodies):
        paths = list(dict.fromkeys(map(tuple, routes(b["blocks"]))))
        candidates = []
        for word in paths:
            if transition(b, word, False)[0] != "open":
                continue
            g = transition(b, word, True)
            v = transition(b, word, False, True)
            joint = transition(b, word, True, True)
            why = []
            if g[0] == "switch":
                why.append("guard")
            if v[0] == "switch":
                why.append("vector")
            if not why and joint[0] == "switch":
                why.append("joint")
            candidates.append((word, why, joint))
        rows.append(candidates)
    return rows


def calls(bodies, rows):
    sites = defaultdict(list)
    for j, b in enumerate(bodies):
        for bb, node in b["blocks"].items():
            if "callee" in node:
                sites[node["callee"]].append((j, bb, node["edges"][0]))
    for child, places in sites.items():
        choices = {}
        for sub, fail, out in rows[child]:
            if not fail and not any(
                "callee" in bodies[child]["blocks"][p] for p in sub
            ):
                choices.setdefault(out[2], sub)
        for j, site, dest in places:
            if child == j or not (bodies[j]["changed"] or bodies[child]["changed"]):
                continue
            positive = None
            conflict = None
            other = next(((h, q) for h, _, q in places if (h, q) != (j, dest)), None)
            control = None
            for route, fail, _ in rows[j]:
                if fail or site not in route:
                    continue
                i = route.index(site)
                for value, sub in choices.items():
                    token = (
                        [(j, p) for p in route[: i + 1]]
                        + [(child, p) for p in sub]
                        + [(j, p) for p in route[i + 1 :]]
                    )
                    if any(
                        "callee" in bodies[j]["blocks"][p]
                        for p in route[:i] + route[i + 1 :]
                    ):
                        continue
                    status, at, detail = replay(bodies, j, token)
                    if status == "open":
                        if positive is None:
                            positive = token
                    elif (
                        status == "switch"
                        and replay(bodies, j, token, values=False)[0] == "open"
                    ):
                        conflict = dict(
                            child_blocks=sub,
                            route=route,
                            returned=value,
                            at=at,
                            detail=detail,
                        )
            if positive:
                if other:
                    cut = next(
                        i
                        for i, (fn, p) in enumerate(positive)
                        if fn == child
                        and bodies[fn]["blocks"][p]["lines"][-1] == "return;"
                    )
                    altered = positive[: cut + 1] + [other] + positive[cut + 2 :]
                    assert replay(bodies, j, altered)[0] == "resume"
                    control = other
                yield dict(
                    caller=j,
                    site=site,
                    callee=child,
                    resume=dest,
                    other=control,
                    conflict=conflict,
                )


def study(bs):
    paths = explore(bs)
    result = {}
    for scope, focus in [("changed", True), ("context", False)]:
        pool = [i for i, b in enumerate(bs) if bool(b["changed"]) == focus]
        stats = {
            "bodies": len(pool),
            "old_vec": sum(bool(bs[i]["frozen"]) for i in pool),
        }
        for key in ["guard", "vector", "joint"]:
            found = []
            for i in pool:
                for word, reasons, t in paths[i]:
                    if key in reasons:
                        found.append(
                            dict(
                                body=bs[i]["name"],
                                word=word,
                                at=t[1],
                                why=t[2],
                                span=bs[i]["blocks"][t[1]]["span"],
                            )
                        )
                        break
            stats[key] = found
        stats["routes"] = sum(len(paths[i]) for i in pool)
        result[scope] = stats
    result["calls"] = list(calls(bs, paths))
    return result


if __name__ == "__main__":
    work = Path(sys.argv[1])
    data = {}
    for k in json.loads((ROOT / "heads.json").read_text()):
        bs = read(work, k)
        res = data[k] = study(bs)
        print(
            k,
            [
                (
                    r["bodies"],
                    r["routes"],
                    len(r["guard"]),
                    len(r["vector"]),
                    len(r["joint"]),
                )
                for r in [res["changed"], res["context"]]
            ],
            len(res["calls"]),
            sum(bool(c["other"]) for c in res["calls"]),
            sum(bool(c["conflict"]) for c in res["calls"]),
            flush=True,
        )
    (work / "measure.json").write_text(json.dumps(data, indent=2))
