"""Check direct child multiplicity per named test and per parent activation."""

import gzip
import json
from collections import Counter
from math import inf
from pathlib import Path
import re
import sys

from challenge import examples, cases
from multiplicity import infer
from positives import import_library
from observations.collect import read, suites


def parse(text):
    rows = {}
    for line in text.splitlines():
        if not line.startswith("COUNT:"):
            continue
        _, parent, ordinal, data = line.split(":", 3)
        key = int(parent), int(ordinal)
        if key in rows:
            return None
        rows[key] = {
            int(k): v for k, v in json.loads(re.sub(r"(\d+):", r'"\1":', data)).items()
        }
    return rows


def counters(path):
    tests = {}
    for suite, logs in suites(path).items():
        first, second = [read(path / log, counts=True) for log in logs]
        if first.keys() != second.keys():
            raise ValueError("Test selection changed")
        for name, raw in first.items():
            a, b = parse(raw), parse(second[name])
            tests[suite + "::" + name] = a if a == b else None
    return tests


def verdict(expected, actual):
    if expected is None:
        return "unknown"
    return "match" if expected == actual else "conflict"


def activations(word, roots):
    seen = Counter()
    stack = []
    for i, e in enumerate(word):
        if e in roots:
            if stack:
                stack[-1][-1][e] += 1
            stack.append((i, e, seen[e], Counter()))
            seen[e] += 1
        elif e < 0:
            start, parent, ordinal, children = stack.pop()
            if parent != -e:
                raise ValueError("Mismatched return")
            yield start, (parent, ordinal), children
    if stack:
        raise ValueError("Incomplete stream")


def compare(case, reference, controls, ranges):
    roots = {x["id"] for x in case["events"] if x["kind"] == "entry"}
    sites = {(p, c): (name, i) for p, c, _, _, name, i in examples(case, roots)}
    edits = [
        r
        for r in controls
        if r["status"] == "open" and r["kind"] in ("delete", "extra")
    ]
    lookup = {}
    targets = {(r["parent"], r["child"], r["kind"]) for r in edits}
    for parent, child, kind, word in cases(case, roots):
        if (parent, child, kind) in targets:
            key = sites[parent, child]
            proposed = list(activations(word, roots))[-1][2]
            witnesses = []
            for test, trace in case["traces"].items():
                if test == key[0] or test in case["incomplete"]:
                    continue
                if any(
                    tuple(trace[i : i + len(word)]) == word
                    for i, e in enumerate(trace)
                    if e == parent
                ):
                    witnesses.append(test)
            lookup.setdefault(key, []).append((child, kind, proposed, witnesses))
    by_parent = {}
    for (parent, child), interval in ranges.items():
        by_parent.setdefault(parent, {})[child] = interval
    sample = {}
    for name, rows in reference.items():
        if rows is None:
            continue
        for (parent, _), freq in rows.items():
            for child in by_parent.get(parent, {}):
                sample.setdefault((parent, child), {}).setdefault(name, set()).add(
                    freq.get(child, 0)
                )
    results = []
    totals = Counter()
    for name, word in case["traces"].items():
        if name in case["incomplete"]:
            continue
        expected = reference.get(name)
        observed = {}
        for start, key, actual in activations(word, roots):
            observed[key] = actual
            count = expected.get(key) if expected is not None else None
            status = verdict(count, actual)
            for child, (lo, hi) in by_parent.get(key[0], {}).items():
                n = actual[child]
                if n < lo or n > hi:
                    totals["outside_graph"] += 1
                if lo > 0:
                    totals["mandatory"] += 1
                if lo == hi and hi > 0:
                    totals["exact"] += 1
                others = sample[key[0], child]
                if not any(
                    n in values for test, values in others.items() if test != name
                ):
                    totals["unseen_positive_counts"] += 1
            if any(child not in by_parent.get(key[0], {}) for child in actual):
                totals["unlinked"] += 1
            totals[status] += 1
            if actual:
                totals["nested_" + status] += 1
            for child, kind, proposal, witnesses in lookup.get((name, start), ()):
                pair = key[0], child
                lo, hi = ranges[pair]
                proposed = proposal[child]
                others = sample[pair]
                results.append(
                    dict(
                        parent=key[0],
                        ordinal=key[1],
                        test=name,
                        child=child,
                        kind=kind,
                        expected=None if count is None else count.get(child, 0),
                        proposed=proposed,
                        replay=verdict(count, proposal),
                        same_packet_elsewhere=witnesses,
                        graph_excludes=not lo <= proposed <= hi,
                        seen_elsewhere=any(
                            proposed in values
                            for test, values in others.items()
                            if test != name
                        ),
                    )
                )
        if expected is not None:
            totals["unpaired"] += len(expected.keys() - observed.keys())
    intervals = [
        dict(
            parent=p,
            child=c,
            minimum=a,
            maximum="unbounded" if b == inf else b,
            observed=sorted(
                {n for counts in sample.get((p, c), {}).values() for n in counts}
            ),
        )
        for (p, c), (a, b) in sorted(ranges.items())
    ]
    if len(results) != len(edits):
        raise ValueError("Missing mutation origins")
    return dict(
        tests=len(reference),
        repeated=sum(x is not None for x in reference.values()),
        positives=totals,
        controls=results,
        intervals=intervals,
    )


if __name__ == "__main__":
    path = Path(sys.argv[1])
    live = Path(sys.argv[2])
    obs = json.load(gzip.open("observations/observed.json.gz"))
    baseline = json.loads(Path("call-results.json").read_text())
    result = {}
    for k in sys.argv[3:] or baseline:
        bodies, _, owners, _ = import_library(live, k, obs[k]["events"])
        limits = infer(bodies, owners)
        result[k] = compare(
            obs[k], counters(path / k), baseline[k]["unexcluded_edits"], limits
        )
        print(
            k,
            result[k]["positives"],
            [(r["expected"], r["proposed"]) for r in result[k]["controls"]],
        )
    (path / "counts.json").write_text(json.dumps(result, indent=2) + "\n")
