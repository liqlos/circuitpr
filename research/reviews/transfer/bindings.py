"""Normal calls in rustc-emitted LLVM. Binding never reads runtime event order."""

from collections import defaultdict
from dataclasses import dataclass
from pathlib import Path
import re

ENTRY = re.compile(r"^; (?:call|invoke) [^\n]*?__circuit_hit_(\d+)$", re.M)
HIT = re.compile(r" = __circuit_hit_(\d+)\(\) -> ")
SYMBOL = r"@([-a-zA-Z0-9$._]+)"
CALL = re.compile(
    r"(?m)^ +[^\n]*?\b(?:call|invoke) [^\n]*?"
    + SYMBOL
    + r"\([^\n]*(?:\n +to label [^\n]+)?!dbg !(\d+)"
)
LOC = re.compile(r"(?m)^!(\d+) = !DILocation\(line: (\d+), column: (\d+)")
FUNC = re.compile(r"(?ms)^define [^\n]+?" + SYMBOL + r"\(.*?^\}")
LOCAL = re.compile(r"\b_\d+\b")


@dataclass
class Module:
    records: dict
    owners: dict
    positions: dict
    edges: dict
    stores: dict


def llvm(path):
    text = Path(path).read_text()
    positions = {m[1]: (int(m[2]), int(m[3])) for m in LOC.finditer(text)}
    records = {m[1]: m[0] for m in FUNC.finditer(text)}
    owners = {}
    for fn, record in records.items():
        if mark := ENTRY.search(record):
            owners[fn] = int(mark[1])
    edges = {}
    stores = {}
    for sym, record in records.items():
        edges[sym] = [
            (m[1], positions.get(m[2]), m[0])
            for m in CALL.finditer(record)
            if m[1] in records
        ]
        stores[sym] = {
            s
            for s in re.findall(
                r"(?:store|ret) ptr " + SYMBOL + r"(?=,|\s*$)", record, re.M
            )
            if s in owners
        }
    return Module(records, owners, positions, edges, stores)


def span(at):
    if m := re.fullmatch(r"(.+?):(\d+):(\d+): (\d+):(\d+)", at):
        return (int(m[2]), int(m[3])), (int(m[4]), int(m[5]))


def site(body, position, llvm_call):
    if not position:
        return
    choices = []
    for p, node in body["blocks"].items():
        term = node["lines"][-1]
        if " -> [return: " not in term or "__circuit_hit_" in term:
            continue
        bounds = span(node["span"])
        if bounds and bounds[0] <= position < bounds[1]:
            choices.append((bounds, p))
    best = [
        p
        for (a, b), p in choices
        if not any((a, b) != (x, y) and a <= x < y <= b for (x, y), _ in choices)
    ]
    if len(best) == 1:
        return best[0]
    # Macro expansion can point debug info at the invocation. At opt-level 0
    # rustc often retains the MIR destination number on indirect result slots.
    slot = re.search(r"\(ptr [^,]*sret\([^)]*\)[^,]* %(_\d+),", llvm_call)
    if slot:
        candidates = [
            p
            for p, b in body["blocks"].items()
            if b["lines"][-1].startswith(slot[1] + " = ")
            and " -> [return: " in b["lines"][-1]
        ]
        if len(candidates) == 1:
            return candidates[0]


def export_graph(mod):
    """Only unmarked compiler instances between two observation boundaries."""
    incoming = defaultdict(set)
    for f, edges in mod.edges.items():
        if f in mod.owners:
            continue
        for child, _, _ in edges:
            incoming[child].add(f)
    active = set(mod.owners)
    todo = list(active)
    while todo:
        for p in incoming[todo.pop()]:
            if p not in active:
                active.add(p)
                todo.append(p)
    return active


def fixed_points(bodies, entries):
    ids = {}
    for idx, b in enumerate(bodies):
        labels = {
            int(m[1])
            for n in b["blocks"].values()
            if (m := HIT.search(n["lines"][-1])) and int(m[1]) in entries
        }
        if len(labels) == 1:
            ids[idx] = next(iter(labels))
    by_id = defaultdict(list)
    for j, e in ids.items():
        by_id[e].append(j)
    return {e: js[0] for e, js in by_id.items() if len(js) == 1}


def normal_skeleton(record):
    """Keep normal LLVM edges and instruction order. Skip cleanup and dead exits."""
    blocks = {}
    for m in re.finditer(
        r"(?ms)^([-a-zA-Z$._0-9]+):[^\n]*\n(.*?)(?=^[-a-zA-Z$._0-9]+:|^\})", record
    ):
        bb, chunk = m.groups()
        text = chunk.partition(" unwind label ")[0]
        targets = re.findall(r"label %([-\w.$]+)", text)
        blocks[bb] = [
            [(v[1], v[0]) for v in CALL.finditer(chunk)],
            targets,
            bool(re.search(r"(?m)^ +ret ", chunk)),
        ]
    return blocks


def link(path, bodies, entries):
    module = llvm(path)
    lookup = fixed_points(bodies, entries)
    graph = export_graph(module)
    sites = defaultdict(set)
    escapes = defaultdict(set)
    passive = defaultdict(list)
    for fn, root in module.owners.items():
        if root not in lookup:
            continue
        who = lookup[root]
        for target, loc, inst in module.edges[fn]:
            p = site(bodies[who], loc, inst)
            if p is None:
                continue
            if target not in graph and not re.search(
                r"(?m)^ +[^\n]*?\b(?:call|invoke) [^\n]*?(?:%[-\w.]+\(|@(?!llvm\.))",
                module.records[target],
            ):
                passive[who, p].append(target)
            if target in graph:
                sites[who, p].add(target)
            for ref in module.stores[target]:
                if module.owners[ref] in lookup:
                    escapes[who, p].add(lookup[module.owners[ref]])

    compiled = {fn: lookup[v] for fn, v in module.owners.items() if v in lookup}
    hidden = {}
    pending = {t for group in sites.values() for t in group if t not in module.owners}
    while pending:
        fn = pending.pop()
        if fn in hidden:
            continue
        cfg = normal_skeleton(module.records[fn])
        if not cfg:
            continue
        proc = len(bodies)
        hidden[fn] = compiled[fn] = proc
        offsets = {}
        nodes = {}
        text = []
        for label, (steps, links, normal) in cfg.items():
            offsets[label] = len(text)
            for name, call in steps:
                if name in graph:
                    text.append(name)
                    if name not in module.owners and name not in hidden:
                        pending.add(name)
            text.append((links, normal))
        for p, item in enumerate(text):
            if isinstance(item, str):
                nodes[p] = dict(
                    lines=[
                        "_0 = opaque() -> [return: bb"
                        + str(p + 1)
                        + ", unwind continue];"
                    ],
                    edges=[p + 1],
                    symbol=item,
                )
            else:
                links, ret = item
                nodes[p] = dict(
                    lines=["_0 = opaque;", "return;"] if ret else ["hidden branch;"],
                    edges=[offsets[q] for q in links if q in offsets],
                )
        bodies.append(
            dict(
                blocks=nodes,
                name=fn,
                decl={},
                scalar_args={},
                escaped=set(),
                hidden=True,
            )
        )
        for n in nodes.values():
            n["sources"] = {}
    for idx in hidden.values():
        for b in bodies[idx]["blocks"].values():
            bkey = b.pop("symbol", None)
            if bkey in compiled:
                b["callee"] = compiled[bkey]
    evidence = []
    for (who, p), syms in sites.items():
        bound = {compiled[s] for s in syms if s in compiled}
        node = bodies[who]["blocks"][p]
        if len(bound) != 1 or len(bound) != len({compiled.get(s) for s in syms}):
            node.pop("callee", None)
            node["ambiguous"] = True
            continue
        child = next(iter(bound))
        if "callee" in node and node["callee"] != child:
            node.pop("callee")
            node["ambiguous"] = True
            continue
        if "callee" not in node:
            node["callee"] = child
            evidence.append(
                (who, p, child, "wrapper" if child in hidden.values() else "direct")
            )
    # A leaf that only builds a carrier cannot dispatch it. Keep the value
    # flow but do not consume a visible callback at that constructor.
    for j, p in passive:
        bodies[j]["blocks"][p]["silent_leaf"] = True
    return evidence, escapes


def carrier_uses(body, creations):
    """May-flow of passed addresses through MIR copies, borrows and aggregates.

    A merge unions the possible carriers. A fresh assignment kills an older
    association. No dispatch is emitted for a mere store.
    """
    from collections import deque

    todo = deque([0])
    before = {0: {}}
    uses = defaultdict(set)
    while todo:
        p = todo.popleft()
        current = dict(before[p])
        node = body["blocks"][p]
        for s in node["lines"]:
            if dead := re.fullmatch(r"Storage(?:Live|Dead)\((_[0-9]+)\);", s):
                current.pop(dead[1], None)
            if " = " not in s:
                continue
            lhs, rhs = s.split(" = ", 1)
            refs = set()
            for local in LOCAL.findall(rhs):
                refs.update(current.get(local, ()))
            if " -> [return: " in rhs:
                if (
                    refs
                    and not node.get("silent_leaf")
                    and "callee" not in node
                    and not node.get("ambiguous")
                ):
                    uses[p].update(refs)
                refs.update(creations.get(p, ()))
            if LOCAL.fullmatch(lhs):
                current.pop(lhs, None)
                if refs:
                    current[lhs] = frozenset(refs)
        for q in node["edges"]:
            seen = q in before
            dst = before.setdefault(q, {})
            changed = False
            for x, v in current.items():
                merged = dst.get(x, frozenset()) | v
                if merged != dst.get(x):
                    changed = True
                    dst[x] = merged
            if changed or not seen:
                todo.append(q)
    return uses


def callable_packets(bodies, seeds):
    """A silent boundary may deliver zero or several callbacks from its arguments.

    Return from each target to the same packet, then resume only the original
    normal edge. The packet's return value is unknown, never a callback result.
    """
    by_caller = defaultdict(dict)
    for (j, p), possible in seeds.items():
        by_caller[j][p] = possible
    links = []
    for j, init in by_caller.items():
        for p, targets in carrier_uses(bodies[j], init).items():
            packet = len(bodies)
            node = bodies[j]["blocks"][p]
            if not node["edges"]:
                continue
            nodes = {
                0: dict(
                    lines=["dispatch;"],
                    edges=list(range(1, len(targets) + 2)),
                    sources={},
                ),
                1: dict(lines=["return;"], edges=[], sources={}),
            }
            for i, t in enumerate(sorted(targets), 2):
                nodes[i] = dict(
                    lines=["_0 = callback() -> [return: bb0, unwind continue];"],
                    edges=[0],
                    sources={},
                    callee=t,
                )
                links.append((j, p, t, "pointer"))
            bodies.append(
                dict(
                    blocks=nodes,
                    name="indirect call",
                    decl={},
                    scalar_args={},
                    escaped=set(),
                    hidden=True,
                )
            )
            node["callee"] = packet
    return links


def connect(path, bodies, entries, mode="automatic"):
    # Generate a call table before the first execution is replayed.
    if mode == "legacy":
        return []
    if not path.exists():
        raise FileNotFoundError(
            f"Missing compiler output {path}. Run observations/link.sh"
        )
    additions, seeds = link(path, bodies, entries)
    if mode == "automatic":
        additions += callable_packets(bodies, seeds)
    identity = fixed_points(bodies, entries)
    marks = {v: k for k, v in identity.items()}
    records = []
    for j, p, t, kind in additions:
        node = bodies[j]["blocks"][p]
        records.append(
            dict(
                caller=marks.get(j),
                site=p,
                span=node["span"],
                kind=kind,
                entry=marks.get(t),
                resume=node["edges"][0],
            )
        )
    return sorted(records, key=lambda r: (r["caller"], r["site"], r["entry"] or 0))
