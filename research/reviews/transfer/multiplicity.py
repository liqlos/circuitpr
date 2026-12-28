"""Direct child counts on normal paths of the linked compiler graph."""

from collections import defaultdict
from math import inf


def grammar(bodies, marked, parent):
    """Each alternative concatenates a silent call and its normal continuation."""
    rules = defaultdict(list)
    pending = [(parent, 0)]
    seen = set()
    while pending:
        key = pending.pop()
        if key in seen:
            continue
        seen.add(key)
        j, p = key
        block = bodies[j]["blocks"][p]
        if block["lines"][-1] == "return;":
            rules[key].append((None, ()))
            continue
        target = block.get("callee")
        step = marked.get(target)
        helpers = ((target, 0),) if target is not None and step is None else ()
        for q in block["edges"]:
            deps = helpers + ((j, q),)
            rules[key].append((step, deps))
            pending.extend(deps)
    return rules


def bounds(rules, root, child):
    """Extrema over finite derivations. Missing normal returns contribute no path."""
    users = defaultdict(set)
    for key, alternatives in rules.items():
        for _, deps in alternatives:
            for dep in deps:
                users[dep].add(key)
    bit = {v: 1 << i for i, v in enumerate(rules)}
    values = {}
    witnesses = {}
    todo = set(rules)
    while todo:
        key = todo.pop()
        lo, hi = values.get(key, (inf, -1))
        for event, deps in rules[key]:
            if any(d not in values for d in deps):
                continue
            hit = int(event == child)
            lo = min(lo, hit + sum(values[d][0] for d in deps))
            candidate = hit + sum(values[d][1] for d in deps)
            if candidate > hi:
                # A larger normal derivation containing its own previous
                # witness can repeat that positive cycle arbitrarily often.
                path = 0
                for d in deps:
                    path |= witnesses[d]
                hi = inf if path & bit[key] else candidate
                witnesses[key] = path | bit[key]
        if hi >= 0 and (lo, hi) != values.get(key):
            values[key] = lo, hi
            todo.update(users[key])
    return values.get(root)


def infer(bodies, owners):
    marked = {rows[0][0]: e for e, rows in owners.items() if len(rows) == 1}
    result = {}
    for j, parent in marked.items():
        rules = grammar(bodies, marked, j)
        for child in {
            e for choices in rules.values() for e, _ in choices if e is not None
        }:
            interval = bounds(rules, (j, 0), child)
            if interval is not None:
                result[parent, child] = interval
    return result
