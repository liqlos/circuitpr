"""Replay archived positive words and one frozen owning-iterator challenge."""

import gzip
import json
from pathlib import Path
import re
import sys
from collections import Counter, deque
from ingest import HERE, read
from monitor import prepare, transition


def shortest_match(body, word, sites):
    todo = deque([(0, 0, [])])
    visited = set()
    while todo:
        i, p, route = todo.popleft()
        if (i, p) in visited:
            continue
        visited.add((i, p))
        trace = route + [p]
        node = body["blocks"][p]
        if p in sites:
            if i >= len(word) or word[i] != sites[p]:
                continue
            i += 1
        if node["lines"][-1] == "return;" and i == len(word):
            return trace
        for q in node["edges"]:
            todo.append((i, q, trace))


def pilot(root, dump):
    out = root / "pilot-out"
    out.mkdir(exist_ok=True)
    (out / "code.mir").write_bytes(dump.read_bytes())
    (out / "thir").touch()
    (root / "pilot.diff").touch()
    (body,) = [prepare(b) for b in read(root, "pilot") if b["frozen"]]
    sites = {
        p: int(m[1])
        for p, b in body["blocks"].items()
        if (m := re.search(r" = __circuit_hit_(\d+)\(\)", b["lines"][-1]))
    }
    data = json.loads(
        gzip.decompress((HERE.parent / "diagram-check/paths.json.gz").read_bytes())
    )
    hits = data["clap-6575"]["hits"]
    words = Counter()
    for seq in hits.values():
        active = None
        for event in seq:
            if event not in sites.values():
                if active:
                    words[tuple(active)] += 1
                active = None
            elif event == min(sites.values()):
                if active:
                    words[tuple(active)] += 1
                active = [event]
            elif active:
                active.append(event)
        if active:
            words[tuple(active)] += 1

    def verdict(seq):
        path = shortest_match(body, seq, sites)
        if not path:
            raise ValueError(("no alignment", seq))
        return transition(body, path, False, True)

    if not words or any(verdict(w)[0] != "open" for w in words):
        sys.exit("Observed marker sequence blocked")
    print(len(words), sum(words.values()), Counter(verdict(seq)[0] for seq in words))
    challenge = verdict([1, 2, 5, 6, 9, 10, 11])
    if challenge[0] != "switch":
        sys.exit("Original impossible iterator step missed")
    print("challenge", challenge)


if __name__ == "__main__":
    pilot(Path(sys.argv[1]), Path(sys.argv[2]))
