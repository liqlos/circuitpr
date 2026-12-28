"""Structural path counts, real workload ablations and controlled silent choices."""

from collections import Counter, defaultdict, deque
from pathlib import Path
from argparse import ArgumentParser
import json
import resource

from ingest import revisions
from monitor import prepare, routes, transition
from projection import check
from projected_study import vocabulary
from study import read


def alternatives(body, labels, word):
    """Count accepting control alignments exactly, or report a productive silent cycle."""
    incoming = defaultdict(list)
    seen = set()
    todo = [(0, 0)]
    ends = set()
    while todo:
        p, i = todo.pop()
        if (p, i) in seen:
            continue
        seen.add((p, i))
        node = body["blocks"][p]
        j = i
        if p in labels:
            if i >= len(word) or word[i] != labels[p]:
                continue
            j += 1
        if node["lines"][-1] == "return;" and j == len(word):
            ends.add((p, i))
        for q in node["edges"]:
            incoming[q, j].append((p, i))
            todo.append((q, j))
    needs = Counter()
    active = set(ends)
    todo = list(ends)
    while todo:
        for v in incoming[todo.pop()]:
            needs[v] += 1
            if v not in active:
                active.add(v)
                todo.append(v)
    counts = Counter(ends)
    pending = deque(ends)
    while pending:
        node = pending.popleft()
        active.remove(node)
        for v in incoming[node]:
            counts[v] += counts[node]
            needs[v] -= 1
            if not needs[v]:
                pending.append(v)
    if active:
        return "cycle"
    return counts[0, 0]


def forks(n, reuse):
    # Independent Boolean guards. Hidden left and right arms meet before the
    # next test. A missing observation at exit forces exhaustion.
    blocks = {}
    decl = {}
    for i in range(n):
        x = f"_{i + 1}"
        decl[x] = "bool"
        p = 3 * i
        blocks[p] = dict(
            lines=[f"switchInt(copy {x}) -> [0: bb{p + 1}, otherwise: bb{p + 2}];"],
            edges=[p + 1, p + 2],
        )
        for arm in [p + 1, p + 2]:
            blocks[arm] = dict(lines=[f"goto -> bb{p + 3};"], edges=[p + 3])
    p = 3 * n
    if reuse:
        # Each guard controls a second fork, so all bits are live at the join.
        for x in decl:
            blocks[p] = dict(
                lines=[f"switchInt(copy {x}) -> [0: bb{p + 1}, otherwise: bb{p + 2}];"],
                edges=[p + 1, p + 2],
            )
            for arm in (p + 1, p + 2):
                blocks[arm] = dict(lines=[f"goto -> bb{p + 3};"], edges=[p + 3])
            p += 3
    blocks[p] = dict(lines=["return;"], edges=[])
    return prepare(dict(blocks=blocks, decl=decl))


def stress(seconds):
    if seconds <= 0:
        raise ValueError("Supply the available wall time for each probe")
    for keep in (False, True):
        n = 1
        while True:
            b = forks(n, keep)
            result = check(
                [b], 0, {(0, max(b["blocks"])): "end"}, [], seconds=seconds, trim=keep
            )
            print(
                n,
                "live" if keep else "untrimmed",
                result.status,
                result.states,
                result.peak,
                result.milliseconds,
                flush=True,
            )
            if not keep:
                lean = check(
                    [b], 0, {(0, max(b["blocks"])): "end"}, [], seconds=seconds
                )
                print(
                    n,
                    "trimmed",
                    lean.status,
                    lean.states,
                    lean.peak,
                    lean.milliseconds,
                    flush=True,
                )
            if result.status == "unknown":
                break
            n += 1
    print("rss", resource.getrusage(resource.RUSAGE_SELF).ru_maxrss)


def matrix(work, seconds):
    counts = {}
    for k in revisions():
        bs = read(work, k)
        rows = []
        for i, body in enumerate(bs):
            if not body["changed"]:
                continue
            labels = vocabulary(bs, i, "effects")
            local = {x[1]: label for x, label in labels.items()}
            for word in dict.fromkeys(
                tuple(local[q] for q in w if q in local)
                for w in routes(body["blocks"])
                if transition(body, w, False)[0] == "open"
            ):
                multiplicity = alternatives(body, local, word)
                raw = check(
                    bs, i, labels, word, link=False, trim=False, seconds=seconds
                )
                reduced = check(bs, i, labels, word, link=False, seconds=seconds)
                if (
                    raw.status != "unknown"
                    and reduced.status != "unknown"
                    and not (raw.widened or reduced.widened)
                ):
                    assert raw.status == reduced.status
                rows.append(
                    dict(
                        id=i,
                        body=body["name"],
                        events=len(word),
                        alignments=multiplicity,
                        raw=raw.states,
                        trimmed=reduced.states,
                        status=reduced.status,
                        raw_status=raw.status,
                    )
                )
        print(
            k,
            len(rows),
            sum(r["alignments"] == "cycle" for r in rows),
            max(
                (r["alignments"] for r in rows if isinstance(r["alignments"], int)),
                default=0,
            ),
            max(r["raw"] for r in rows),
            max(r["trimmed"] for r in rows),
            flush=True,
        )
        counts[k] = rows
    (work / "growth.json").write_text(json.dumps(counts, indent=2))


if __name__ == "__main__":
    p = ArgumentParser(description=__doc__)
    p.add_argument("root", nargs="?", type=Path)
    p.add_argument("--seconds", type=float, required=True)
    opts = p.parse_args()
    if opts.root:
        matrix(opts.root, opts.seconds)
    else:
        stress(opts.seconds)
