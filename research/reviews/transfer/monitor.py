"""Check a proposed sequence of normal MIR blocks, with optional nested calls.

An unknown value permits all outcomes. A return is consumed at the innermost
call and transfers its observed tag to the caller's destination.
"""

import re
from collections import deque
from vectors import Sizes

USE = r"(?:copy|move) (_\d+)"
JUMP = re.compile(r"switchInt\((?:copy|move) (_\d+)\) -> \[(.+)\];")
NUM = re.compile(r"const (true|false|\d+_[iu]\w+)")
ASSIGN = re.compile(r"(_\d+) = (.*)")
LOCALS = re.compile(r"\b_\d+\b")


def shortest(adj, start, goals):
    parent = {start: None}
    queue = deque([start])
    while queue:
        p = queue.popleft()
        if p in goals:
            route = []
            while p is not None:
                route.append(p)
                p = parent[p]
            return route[::-1]
        for q in adj.get(p, []):
            if q not in parent:
                parent[q] = p
                queue.append(q)


def routes(blocks):
    adj = {p: b["edges"] for p, b in blocks.items()}
    ends = {p for p, b in blocks.items() if b["lines"][-1] == "return;"}
    for p, b in blocks.items():
        if (
            len(b["edges"]) < 2
            and "callee" not in b
            and "Vec::<" not in b["lines"][-1]
            and not b["lines"][-1].startswith("return;")
        ):
            continue
        prefix = shortest(adj, 0, {p})
        if not prefix:
            continue
        for q in b["edges"]:
            suffix = shortest(adj, q, ends)
            if suffix:
                yield prefix + suffix
        if p in ends:
            yield prefix


def literal(token):
    if m := NUM.fullmatch(token):
        if m[1] in ("true", "false"):
            return int(m[1] == "true")
        return int(m[1].partition("_")[0])


def items(spec):
    return [(x, int(y[2:])) for x, y in (p.split(": ") for p in spec.split(", "))]


def decision(spec, value):
    branches = dict(items(spec))
    return branches.get(str(value), branches["otherwise"])


def operand(expr, env):
    if m := re.fullmatch(USE, expr):
        return env.get(m[1])
    return literal(expr)


def calculate(expr, env, decl):
    if m := re.fullmatch(r"discriminant\((_\d+)\)", expr):
        return env.get(m[1])
    if m := re.fullmatch(r"Not\((.+)\)", expr):
        v = operand(m[1], env)
        if v in (0, 1) and decl.get(m[1].split()[-1]) == "bool":
            return 1 - v
    if m := re.fullmatch(r"(Eq|Ne|Lt|Le|Gt|Ge)\(([^,]+), (.+)\)", expr):
        a, b = operand(m[2], env), operand(m[3], env)
        if a is not None and b is not None:
            return int(
                dict(Eq=a == b, Ne=a != b, Lt=a < b, Le=a <= b, Gt=a > b, Ge=a >= b)[
                    m[1]
                ]
            )
    return operand(expr, env)


def origin(lines):
    # Repeated tests through temporaries can constrain the same unaliased place.
    links = {}
    for s in lines:
        if " = " in s:
            assigned = LOCALS.findall(s.partition(" = ")[0])
        elif s.startswith(("StorageLive(", "StorageDead(")):
            assigned = LOCALS.findall(s)
        else:
            continue
        for v in assigned:
            links = {k: x for k, x in links.items() if v not in (k, x)}
        if m := re.fullmatch(r"(_\d+) = (?:copy (_\d+)|discriminant\((_\d+)\));", s):
            src = m[2] or m[3]
            links[m[1]] = links.get(src, src)
    return links


def transition(
    body, route, guards=True, vectors=False, children=None, inputs=None, pause=False
):
    blocks = body["blocks"]
    env = dict(inputs or {})
    sizes = Sizes(body["decl"])
    for i, p in enumerate(route):
        b = blocks[p]
        dest = route[i + 1] if i + 1 < len(route) else None
        if dest is None and not pause:
            if b["lines"][-1] != "return;":
                return ("unfinished", p, None)
        elif dest is not None and dest not in b["edges"]:
            return ("edge", p, dest)
        if vectors:
            sizes.boundary()
        for s in b["lines"]:
            if m := re.fullmatch(r"Storage(?:Dead|Live)\((_\d+)\);", s):
                env.pop(m[1], None)
                sizes.count.pop(m[1], None)
                continue
            if m := JUMP.fullmatch(s):
                x = m[1]
                if x in env and decision(m[2], env[x]) != dest:
                    return (
                        "switch",
                        p,
                        dict(
                            local=x,
                            value=env[x],
                            expected=decision(m[2], env[x]),
                            observed=dest,
                        ),
                    )
                if guards:
                    chosen = [v for v, t in items(m[2]) if t == dest]
                    if len(chosen) == 1:
                        val = chosen[0]
                        if (
                            val == "otherwise"
                            and body["decl"].get(x) == "bool"
                            and len(items(m[2])) == 2
                            and items(m[2])[0][0] == "0"
                        ):
                            val = "1"
                        if val.isdigit():
                            env[x] = int(val)
                            if x in b["sources"]:
                                env[b["sources"][x]] = int(val)
                continue
            if pause and dest is None and s == b["lines"][-1]:
                return "open", p, env
            if " -> " in s:
                for a in body["escaped"]:
                    env.pop(a, None)
            if not (m := ASSIGN.fullmatch(s)):
                if " = " in s:
                    for a in LOCALS.findall(s.split(" = ", 1)[0]):
                        env.pop(a, None)

                continue
            out, expr = m.groups()
            rhs = expr.removesuffix(";")
            value = calculate(rhs, env, body["decl"])
            if constructor := re.match(
                r"(Option|Result)::<.+>::(Some|None|Ok|Err)\b", rhs
            ):
                if (
                    body["decl"]
                    .get(out, "")
                    .startswith(
                        (
                            "std::option::Option<",
                            "core::option::Option<",
                            "core::result::Result<",
                            "std::result::Result<",
                        )
                    )
                ):
                    value = int(constructor[2] in ("Some", "Err"))
            if " -> " in s and children and i in children:
                value = children[i]
            if vectors:
                count = sizes.step(out, expr)
                if count is not None:
                    value = count
            if value is None:
                env.pop(out, None)
            else:
                env[out] = value
        if i in (children or {}) and "callee" not in b:
            return ("unknown call", p, None)
    return ("open", route[-1], env.get("_0"))


def prepare(body):
    blocks = body["blocks"] = {int(k): v for k, v in body["blocks"].items()}
    escaped = set()
    for b in blocks.values():
        for s in b["lines"]:
            if " = &" in s or " = &raw" in s:
                escaped.update(LOCALS.findall(s.split(" = ", 1)[1]))
    for b in blocks.values():
        b["sources"] = {t: v for t, v in origin(b["lines"]).items() if v not in escaped}
    body["escaped"] = escaped
    return body
