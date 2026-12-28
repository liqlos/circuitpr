"""Fold matched runtime subtrees to one call observation per normal child.

The compressed check preserves control and frame order. Check full nested words
with check() when the decision depends on arguments or a returned tag.
"""

from collections import Counter
from projection import stream


def fold(case, entries):
    # Negative tokens in a local frame mark an entire NORMAL child invocation.
    packets = Counter()
    for name, trace in case["traces"].items():
        if name in case["incomplete"]:
            continue
        stack = []
        for event in trace:
            if event in entries:
                stack.append([event])
            elif event < 0:
                body = stack.pop()
                if body[0] != -event:
                    raise ValueError("Mismatched return")
                if any(x < 0 for x in body):
                    packets[tuple(body)] += 1
                if stack:
                    stack[-1].append(event)
            elif stack:
                stack[-1].append(event)
        if stack:
            raise ValueError("Unbalanced test")
    return packets


def frames(case, bodies, index, seconds):
    labels = {}
    owner = {}
    for e, sites in index.items():
        for j, visible in sites:
            labels[j] = {p: s for (_, p), s in visible.items()}
            owner[j] = e
    impl = {}
    for j, events in labels.items():
        impl[j] = dict(events)
        for p, node in bodies[j]["blocks"].items():
            if "callee" in node:
                impl[j][p] = -owner[node["callee"]]
    totals = Counter()
    missing = Counter()
    proofs = []
    for path, freq in fold(case, index).items():
        possible = [j for j, _ in index[path[0]]]
        for j in possible:
            result = stream(bodies[j], impl[j], path, seconds=seconds, opaque=True)
            if result.status == "open":
                kind = "linked"
                break
        else:
            if not possible:
                kind = "unbound"
            elif any(not set(path).difference(impl[j].values()) for j in possible):
                kind = "inspect"
            else:
                kind = "unresolved"
        totals[kind] += freq
        totals["distinct_" + kind] += 1
        if kind != "linked":
            missing[path[0]] += freq
            proofs.append(
                dict(entry=path[0], length=len(path), copies=freq, status=kind)
            )
    return dict(counts=dict(totals), missing=dict(missing), examples=proofs)
