"""Replay the old concrete candidate suite under progressively coarser diagrams."""

import argparse
from collections import Counter
from pathlib import Path
import json

from ingest import revisions
from monitor import transition
from projection import check, stream
from study import explore, read, calls


def vocabulary(bodies, who, level):
    blocks = bodies[who]["blocks"]
    targets = {
        q for node in blocks.values() if len(node["edges"]) > 1 for q in node["edges"]
    }
    if level == "effects":
        labels = {}
        for p, node in blocks.items():
            term = node["lines"][-1]
            if " -> " in term and " = " in term:
                labels[who, p] = (
                    term.split(" = ", 1)[1].split("(", 1)[0].split("::<")[0]
                )
        return labels
    if level == "exact":
        return {(who, p): p for p in blocks}
    if level == "targets":
        return {(who, p): p for p in targets}
    return {(who, p): blocks[p]["span"].rsplit(":", 3)[0] for p in targets}


def invocation(index, case):
    route = case["conflict"]["route"]
    site = route.index(case["site"])
    return (
        [(index, p) for p in route[: site + 1]]
        + [(case["callee"], q) for q in case["conflict"]["child_blocks"]]
        + [(index, p) for p in route[site + 1 :]]
    )


def measure(bodies, report, seconds):
    entries = []
    candidates = explore([b for b in bodies if b["changed"]])
    touched = [i for i, b in enumerate(bodies) if b["changed"]]
    for i, proposals in zip(touched, candidates):
        for level in ("exact", "targets", "source", "effects"):
            alphabet = vocabulary(bodies, i, level)
            for route, why, _ in proposals:
                visible = tuple(alphabet[i, p] for p in route if (i, p) in alphabet)
                a = check(bodies, i, alphabet, visible, link=False, seconds=seconds)
                fast = stream(
                    bodies[i],
                    {p: event for (_, p), event in alphabet.items()},
                    visible,
                    seconds=seconds,
                    opaque=True,
                )
                if (
                    "unknown" not in (a.status, fast.status)
                    and not a.widened
                    and not fast.widened
                ):
                    assert fast.status == a.status, (i, route, level)
                plain = check(
                    bodies,
                    i,
                    alphabet,
                    visible,
                    link=False,
                    semantic=False,
                    seconds=seconds,
                )
                first = None
                if plain.route:
                    first = transition(
                        bodies[i], [bb for _, bb in plain.route], True, True
                    )[0]
                original = "switch" if why else "open"
                if level == "exact" and a.status != "unknown":
                    assert (a.status == "excluded") == bool(why)
                if a.route:
                    assert (
                        tuple(alphabet[x] for x in a.route if x in alphabet) == visible
                    )
                    assert (
                        transition(bodies[i], [p for _, p in a.route], True, True)[0]
                        == "open"
                    )
                row = dict(
                    procedure=i,
                    level=level,
                    length=len(visible),
                    original=original,
                    first=first,
                    cached=fast.status,
                    summary_states=fast.states,
                    status=a.status,
                    states=a.states,
                    peak=a.peak,
                    merges=a.dropped,
                    ms=a.milliseconds,
                    loss=a.widened,
                )
                if first == "switch" and a.status == "open":
                    row.update(
                        route=route,
                        visible=visible,
                        first_alignment=plain.route,
                        second_alignment=a.route,
                    )
                entries.append(row)
    rows = explore(bodies)
    for call in calls(bodies, rows, include_routes=True):
        if "matched" not in call:
            continue
        caller, child = call["caller"], call["callee"]
        for level in ("exact", "source", "effects", "resume"):
            alphabet = {}
            for who in [caller, child]:
                alphabet.update(
                    {
                        loc: (who, label)
                        for loc, label in vocabulary(
                            bodies, who, "source" if level == "resume" else level
                        ).items()
                    }
                )
            if level == "resume":
                # Preserve the normal continuation of the selected call only.
                # Other returns, guards and helper internals retain their coarse view.
                anchor = (caller, call["resume"])
                alphabet[anchor] = ("continuation", caller, call["site"])
                level = "resume"
            for role in ("matched", "redirected"):
                visible = [alphabet[site] for site in call[role] if site in alphabet]
                ans = check(bodies, caller, alphabet, visible, seconds=seconds)
                if role == "matched" and ans.status == "excluded":
                    raise AssertionError((caller, child, level))
                entries.append(
                    dict(
                        procedure=caller,
                        level=role + "-" + level,
                        status=ans.status,
                        states=ans.states,
                        ms=ans.milliseconds,
                        loss=ans.widened,
                    )
                )
    for site in report["calls"]:
        if not site["conflict"]:
            continue
        i = site["caller"]
        child = site["callee"]
        word = invocation(i, site)
        for level in ("exact", "targets", "source", "effects", "caller"):
            scope = [i] if level == "caller" else [i, child]
            labels = {}
            for who in scope:
                for b, v in vocabulary(
                    bodies, who, "targets" if level == "caller" else level
                ).items():
                    labels[b] = (who, v)
            visible = [labels[x] for x in word if x in labels]
            a = check(bodies, i, labels, visible, seconds=seconds)
            entries.append(
                dict(
                    procedure=i,
                    level="nested-" + level,
                    status=a.status,
                    states=a.states,
                    peak=a.peak,
                    merges=a.dropped,
                    ms=a.milliseconds,
                    loss=a.widened,
                )
            )
    return entries


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("work", type=Path)
    parser.add_argument("--seconds", type=float)
    opts = parser.parse_args()
    report = json.loads(Path("report.json").read_text())
    rows = {}
    for k in revisions():
        result = rows[k] = measure(read(opts.work, k), report[k], opts.seconds)
        print(
            k,
            Counter(
                (e["level"], e["status"])
                for e in result
                if e["status"] != "open" or e["level"].startswith("nested")
            ),
            max(e["states"] for e in result),
            flush=True,
        )
        (opts.work / "projections.json").write_text(json.dumps(rows))
