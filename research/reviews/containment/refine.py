"""Exploratory refinement for a local std Vec consumed by its owning iterator.

Recognize one conservative MIR idiom. Unsupported uses disable the summary.
Keep it separate from the frozen control-only score.
"""

import json
import re
import sys
import gzip
from pathlib import Path

from experiment import CASES, ROOT, PILOT, run
from mir import BLOCK, MARK


def summary(fn):
    rows = []
    for bb, cleanup, block in BLOCK.findall(fn):
        if cleanup:
            continue
        for line in block.splitlines():
            t = line.partition(" //")[0].strip()
            if t and not t.startswith(("//", "StorageLive", "StorageDead")):
                rows.append((int(bb), t))

    def unique(pattern):
        matches = [
            (i, m) for i, (_, s) in enumerate(rows) if (m := re.fullmatch(pattern, s))
        ]
        if len(matches) != 1:
            raise ValueError
        i, m = matches[0]
        used.add(i)
        return (rows[i][0], *m.groups())

    used = set()
    call = r" -> \[return: bb\d+, .*\];"
    try:
        init, v = unique(r"(_\d+) = Vec::<.+>::new\(\)" + call)
        if not re.search(r"let (?:mut )?" + v + r": std::vec::Vec<", fn):
            return
        _, borrow = unique(r"(_\d+) = &mut " + v + ";")
        (push,) = unique(r"_\d+ = Vec::<.+>::push\(move " + borrow + r", .+\)" + call)
        _, owned = unique(r"(_\d+) = move " + v + ";")
        _, it = unique(
            r"(_\d+) = <Vec<.+> as IntoIterator>::into_iter\(move "
            + owned
            + r"\)"
            + call
        )
        _, local = unique(r"(_\d+) = move " + it + ";")
        _, slot = unique(r"(_\d+) = &mut " + local + ";")
        _, arg = unique(r"(_\d+) = &mut \(\*" + slot + r"\);")
        take, opt, target = unique(
            r"(_\d+) = <std::vec::IntoIter<.+> as Iterator>::next\(move "
            + arg
            + r"\) -> \[return: bb(\d+), .*\];"
        )
        disc, tag = unique(r"(_\d+) = discriminant\(" + opt + r"\);")
        branch, empty, full = unique(
            r"switchInt\(move "
            + tag
            + r"\) -> \[0: bb(\d+), 1: bb(\d+), otherwise: bb\d+\];"
        )
        if disc != branch or disc != int(target) or empty == full:
            return
        if any(i != take and re.search(r"\bbb" + target + r"\b", s) for i, s in rows):
            return
        tracked = {v, borrow, owned, it, local, slot, arg, opt, tag}
        for i, (_, s) in enumerate(rows):
            if i in used or not tracked.intersection(re.findall(r"\b_\d+\b", s)):
                continue
            if (
                s.startswith("drop(" + v + ")")
                or s.startswith("drop(" + local + ")")
                or ("copy ((" + opt + " as Some)" in s)
            ):
                continue
            return
        return dict(
            init=init, push=push, branch=branch, empty=int(empty), full=int(full)
        )
    except ValueError:
        return


def expand(body, rule):
    # None is unknown. Two denotes at least two elements.
    todo = [(0, None)]
    ids = {todo[0]: 0}
    nodes = {}
    while todo:
        bb, next_count = todo.pop()
        n = next_count
        event, targets, ret = body["nodes"][str(bb)]
        if bb == rule["init"]:
            n = 0
        if bb == rule["push"] and n is not None:
            n = min(2, n + 1)
        pairs = [(t, n) for t in targets]
        if bb == rule["branch"] and n is not None:
            if n == 0:
                pairs = [(rule["empty"], 0)]
            else:
                pairs = [(rule["full"], k) for k in ([0] if n == 1 else [1, 2])]
        edges = []
        for pair in pairs:
            if pair not in ids:
                ids[pair] = len(ids)
                todo.append(pair)
            edges.append(ids[pair])
        nodes[ids[bb, next_count]] = [event, edges, ret]
    return dict(body, nodes=nodes)


def infer(work):
    result = {}
    for key in CASES:
        bodies = json.loads((ROOT / "machines" / (key + ".json")).read_text())["bodies"]
        dumps = [
            p for p in (work / key).glob("*.mir") if b"__circuit_hit_" in p.read_bytes()
        ]
        path = dumps[0]
        for fn in re.finditer(r"(?ms)^fn [^\n]+?\n(.*?)^\}$", path.read_text()):
            if (hit := MARK.search(fn[1])) and (rule := summary(fn[1])):
                (body,) = [
                    b
                    for b in bodies
                    if int(hit[1]) in [v[0] for v in b["nodes"].values()]
                ]
                result.setdefault(key, {})[body["name"]] = rule
    return result


if __name__ == "__main__":
    rules = json.loads((ROOT / "vectors.json").read_text())
    if len(sys.argv) > 1 and rules != infer(Path(sys.argv[1])):
        sys.exit("Vector summary changed")
    traces = json.loads(gzip.decompress((PILOT / "paths.json.gz").read_bytes()))
    for key in CASES:
        row = run(key, traces[key], rules.get(key, {}))
        found = row["checks"]["original"]["witnesses"]
        if key in rules and not found:
            sys.exit("Expected a new data counterexample")
        print(key, rules.get(key, {}), found[:1])
