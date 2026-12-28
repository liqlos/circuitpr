"""Membership of one visible branch, including silent Rust blocks and nested calls."""

from collections import defaultdict, deque
from dataclasses import dataclass
from time import perf_counter

from monitor import step, LOCALS
from stack import bind
from vectors import Sizes


def live_places(body):
    """Forget only locals with no read before a direct overwrite on any successor."""
    blocks = body["blocks"]
    used = {}
    killed = {}
    incoming = defaultdict(set)
    for p, node in blocks.items():
        reads = set()
        writes = set()
        for s in node["lines"]:
            key, sep, rhs = s.partition(" = ")
            if sep and LOCALS.fullmatch(key):
                reads.update(set(LOCALS.findall(rhs)) - writes)
                writes.add(key)
            else:
                reads.update(set(LOCALS.findall(s)) - writes)
        if node["lines"][-1] == "return;" and "_0" not in writes:
            reads.add("_0")
        used[p] = reads
        killed[p] = writes
        for q in node["edges"]:
            incoming[q].add(p)
    live = {p: set(u) for p, u in used.items()}
    todo = deque(blocks)
    while todo:
        p = todo.popleft()
        for parent in incoming[p]:
            extra = live[p] - killed[parent] - live[parent]
            if extra:
                live[parent].update(extra)
                todo.append(parent)
    return live


def frozen(d):
    return tuple(sorted(d.items()))


def flatten(proof):
    word = []
    todo = [proof]
    while todo:
        branch = todo.pop()
        if not branch:
            continue
        if len(branch) == 2:
            word.append(branch)
        else:
            before, point, child = branch
            todo.extend((child, point, before))
    return word


@dataclass
class Answer:
    status: str
    states: int
    peak: int
    summaries: int
    dropped: int
    widened: int
    milliseconds: float
    route: list | None = None


def check(
    bodies, root, labels, word, *, link=True, trim=True, seconds=None, semantic=True
):
    """Each label is emitted on block entry. Unlabelled blocks are silent.

    Each invocation request owns a relation of normal exits. New exits wake
    every waiting caller, including recursive ones, at its own continuation.
    An interrupted search never supplies evidence of exclusion.
    """
    start = perf_counter()
    word = tuple(word)
    root_key = (root, 0, ())
    queue = deque()
    states = set()
    returns = defaultdict(dict)
    waiting = defaultdict(list)
    live = {}
    peak = dropped = widened = 0
    previous_counts = {}

    def finish(status, proof=None):
        return Answer(
            status,
            len(states),
            peak,
            len(returns),
            dropped,
            widened,
            round(1000 * (perf_counter() - start), 3),
            flatten(proof) if proof else None,
        )

    def enter(key, p, i, env, counts, proof):
        nonlocal peak, dropped, widened
        who, _, _ = key
        label = labels.get((who, p))
        if label is not None:
            if i == len(word) or word[i] != label:
                return
            i += 1
        if trim:
            if who not in live:
                live[who] = live_places(bodies[who])
            needed = live[who][p]
            env = {x: y for x, y in env.items() if x in needed}
            counts = {x: y for x, y in counts.items() if x in needed}
        # A silent loop can create infinitely many fresh counts at one input
        # position. Widen only the growing component to unknown. No loop cutoff.
        if counts:
            anchor = (key, p, i)
            first = previous_counts.setdefault(anchor, dict(counts))
            for var, value in list(counts.items()):
                if value > first.setdefault(var, value):
                    del counts[var]
                    widened += 1
        state = (key, p, i, frozen(env), frozen(counts))
        if state in states:
            dropped += 1
            return
        states.add(state)
        queue.append((state, proof))
        peak = max(peak, len(queue))

    def request(key):
        if key not in returns:
            returns[key] = {}
            enter(key, 0, key[1], dict(key[2]), {}, None)

    def advance(key, p, q, i, locals_, counts, proof, child=None):
        who = key[0]
        body = bodies[who]
        env = dict(locals_)
        sizes = Sizes(body["decl"])
        sizes.count = dict(counts)
        if semantic and step(body, p, q, env, sizes, True, True, child) is not None:
            return
        enter(key, q, i, env, sizes.count, proof)

    request(root_key)
    while queue:
        if seconds is not None and perf_counter() - start >= seconds:
            return finish("unknown")
        (key, p, i, locals_, counts), prefix = queue.popleft()
        who = key[0]
        body = bodies[who]
        node = body["blocks"][p]
        point = (who, p)
        proof = (prefix, point, None)
        if node["lines"][-1] == "return;":
            env = dict(locals_)
            sizes = Sizes(body["decl"])
            sizes.count = dict(counts)
            if semantic and step(body, p, None, env, sizes, True, True) is not None:
                continue
            if key == root_key and i == len(word):
                return finish("open", proof)
            outcome = (i, env.get("_0"))
            if outcome in returns[key]:
                continue
            returns[key][outcome] = proof
            for caller, site, q, prior, vec, before in waiting[key]:
                advance(
                    caller,
                    site,
                    q,
                    i,
                    prior,
                    vec,
                    (before, (caller[0], site), proof),
                    outcome[1],
                )
        elif link and "callee" in node:
            if not node["edges"]:
                continue
            target = node["callee"]
            actual = {}
            if semantic:
                info = step(
                    body,
                    p,
                    None,
                    dict(locals_),
                    Sizes(body["decl"]),
                    True,
                    True,
                    pause=True,
                )
                if not info or info[0] != "open":
                    return finish("unknown")
                actual = bind(bodies[target], node["lines"][-1], info[2])
            child = (target, i, frozen(actual))
            request(child)
            (q,) = node["edges"]
            waiting[child].append((key, p, q, locals_, counts, prefix))
            for (pos, value), sub in returns[child].items():
                advance(key, p, q, pos, locals_, counts, (prefix, point, sub), value)
        else:
            for q in node["edges"]:
                advance(key, p, q, i, locals_, counts, proof)
    return finish("excluded")


def stream(
    body, labels, word, *, seconds=None, semantic=True, opaque=False, packet=None
):
    """One opaque-call frame. Cache each set of possible stops at the next event.

    No summary can span an unresolved visible callee. Use check for nested words.
    """
    start = perf_counter()
    live = live_places(body)
    blocks = body["blocks"]
    if packet is not None and any("callee" in blocks[p] for p in labels):
        raise ValueError("An observable entry and a call require separate blocks")
    if packet is None and not opaque and any("callee" in n for n in blocks.values()):
        raise ValueError("Linked procedures require matched call summaries")
    table = {}
    peak = states = merges = loss = 0

    def finish(status):
        return Answer(
            status,
            states,
            peak,
            len(table),
            merges,
            loss,
            round((perf_counter() - start) * 1000, 3),
        )

    def closure(frontier):
        nonlocal states, peak, merges, loss
        if frontier in table:
            return table[frontier]
        pending = list(frontier)
        visited = set()
        stopped = defaultdict(set)
        normal = set()
        initial = {}
        while pending:
            if seconds is not None and perf_counter() - start >= seconds:
                return None
            p, values, counts = pending.pop()
            if (p, values, counts) in visited:
                merges += 1
                continue
            visited.add((p, values, counts))
            states += 1
            if p is None:
                normal.add(dict(values).get("_0"))
                continue
            node = blocks[p]
            if packet and "callee" in node:
                stopped[("callee", node["callee"])].add((p, values, counts))
                continue
            if p in labels:
                stopped[labels[p]].add((p, values, counts))
                continue
            if node["lines"][-1] == "return;":
                env = dict(values)
                sizes = Sizes(body["decl"])
                sizes.count = dict(counts)
                if not semantic or step(body, p, None, env, sizes, True, True) is None:
                    normal.add(env.get("_0"))
            for q in node["edges"]:
                env = dict(values)
                sizes = Sizes(body["decl"])
                sizes.count = dict(counts)
                if semantic and step(body, p, q, env, sizes, True, True) is not None:
                    continue
                if sizes.count:
                    low = initial.setdefault(q, dict(sizes.count))
                    for var, n in list(sizes.count.items()):
                        if n > low.setdefault(var, n):
                            sizes.count.pop(var)
                            loss += 1
                pending.append(snapshot(q, env, sizes.count))
        peak = max(peak, len(visited))
        table[frontier] = normal, stopped
        return normal, stopped

    def snapshot(p, env, counts):
        return (
            p,
            frozen({a: n for a, n in env.items() if a in live[p]}),
            frozen({a: n for a, n in counts.items() if a in live[p]}),
        )

    moves = {}
    frontier = frozenset([snapshot(0, packet[0] if packet else {}, {})])
    for label in word:
        if seconds is not None and perf_counter() - start >= seconds:
            return finish("unknown")
        key = (frontier, label)
        if key in moves:
            frontier = moves[key]
            merges += 1
            continue
        before = closure(frontier)
        if before is None:
            return finish("unknown")
        nxt = set()
        nested = packet is not None and not isinstance(label, int)
        stop = ("callee", label.proc) if nested else label
        for p, values, counts in before[1].get(stop, ()):
            if blocks[p]["lines"][-1] == "return;":
                env = dict(values)
                sizes = Sizes(body["decl"])
                sizes.count = dict(counts)
                if not semantic or step(body, p, None, env, sizes, True, True) is None:
                    nxt.add((None, frozen(env), ()))
                continue
            tags = (None,)
            if nested:
                info = step(
                    body,
                    p,
                    None,
                    dict(values),
                    Sizes(body["decl"]),
                    True,
                    True,
                    pause=True,
                )
                if not info or info[0] != "open":
                    return finish("unknown")
                tags = packet[2](label, blocks[p]["lines"][-1], info[2])
            for tag in tags:
                for q in blocks[p]["edges"]:
                    env = dict(values)
                    sizes = Sizes(body["decl"])
                    sizes.count = dict(counts)
                    if (
                        semantic
                        and step(body, p, q, env, sizes, True, True, tag) is not None
                    ):
                        continue
                    nxt.add(snapshot(q, env, sizes.count))
        if not nxt:
            return finish("excluded")
        frontier = moves[key] = frozenset(nxt)
    final = closure(frontier)
    if final is None:
        return finish("unknown")
    if packet is not None:
        packet[1].update(final[0])
    return finish("open" if final[0] else "excluded")
