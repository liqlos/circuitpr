"""Serial direct-call trace monitor. Recursion uses fresh frames, not an unroll bound."""

import re
from monitor import transition, operand


def bind(target, call, env):
    # Unknown projections or complex argument lists leave all parameters free.
    args = re.search(r"\(([^()]*)\) -> \[return:", call)
    if not args:
        return {}
    values = {}
    for n, expr in enumerate(args[1].split(", "), 1):
        key = f"_{n}"
        if key in target["scalar_args"] and (value := operand(expr, env)) is not None:
            values[key] = value
    return values


def replay(bodies, root, word, guards=True, vectors=True, values=True, arguments=True):
    # Each event is (body id, basic block). Calls outside the packet are silent.
    stack = []
    inputs = {}
    current = root
    blocks = []
    results = {}
    expected = [0]
    for i, (who, bb) in enumerate(word):
        if who != current or bb not in expected:
            return "resume", i, dict(expected=[current, expected], actual=[who, bb])
        blocks.append(bb)
        node = bodies[who]["blocks"][bb]
        if node["lines"][-1] == "return;":
            status, at, value = transition(
                bodies[who], blocks, guards, vectors, results, inputs
            )
            if status != "open":
                return status, (who, at), value
            if not stack:
                if i + 1 != len(word):
                    return "after return", i, None
                return "open", i, value
            current, blocks, results, inputs, expected = stack.pop()
            if values and value is not None:
                results[len(blocks) - 1] = value
        elif "callee" in node:
            status, at, env = transition(
                bodies[who], blocks, guards, vectors, results, inputs, pause=True
            )
            if status != "open":
                return status, (who, at), env
            stack.append((current, blocks, results, inputs, node["edges"]))
            inputs = (
                bind(bodies[node["callee"]], node["lines"][-1], env)
                if arguments
                else {}
            )
            current = node["callee"]
            blocks = []
            results = {}
            expected = [0]
        else:
            expected = node["edges"]
    return "truncated", len(word), current
