"""Serial direct-call trace monitor. Recursion uses fresh frames, not an unroll bound."""

from monitor import transition


def replay(bodies, root, word, guards=True, vectors=True, values=True):
    # Each event is (body id, basic block). Calls outside the packet are silent.
    stack = []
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
                bodies[who], blocks, guards, vectors, results
            )
            if status != "open":
                return status, (who, at), value
            if not stack:
                if i + 1 != len(word):
                    return "after return", i, None
                return "open", i, value
            current, blocks, results, expected = stack.pop()
            if values and value is not None:
                results[len(blocks) - 1] = value
        elif "callee" in node:
            stack.append((current, blocks, results, node["edges"]))
            current = node["callee"]
            blocks = []
            results = {}
            expected = [0]
        else:
            expected = node["edges"]
    return "truncated", len(word), current
