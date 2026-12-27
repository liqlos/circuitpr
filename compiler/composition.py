"""Relational obligations over direct calls in one build. Hashes are candidate filters."""

from collections import defaultdict
import json


def definitions(folder):
    index = defaultdict(list)
    for path in folder.glob("*.jsonl"):
        with path.open() as rows:
            for row in map(json.loads, rows):
                if "external" in row:
                    continue
                index[row["def"]].append(row)
    return {key: values[0] for key, values in index.items() if len(values) == 1}


def obligations(left, right, old, new):
    pending = [(left, right)]
    visited = set()
    frontier = set()
    while pending:
        a, b = pending.pop()
        key = a["def"], b["def"]
        if key in visited:
            continue
        visited.add(key)
        if (
            a["body"] != b["body"]
            or a["inputs"] != b["inputs"]
            or a["result"] != b["result"]
        ):
            frontier.add(("changed", a["path"]))
            continue
        if a["drop"] or b["drop"]:
            frontier.add(("drop", a["path"]))
        if "Future" in a["result"] or "async" in a["result"]:
            frontier.add(("future", a["path"]))
        if a["calls"] != b["calls"]:
            frontier.add(("dispatch", a["path"]))
            continue
        for call in a["calls"]:
            name = call.get("path", a["path"])
            target = call.get("id")
            if not call.get("instance") or name != call["instance"]:
                frontier.add(("dispatch", name))
            elif target not in old or target not in new:
                frontier.add(("external", name))
            else:
                pending.append((old[target], new[target]))
    return {"definitions": len(visited), "open": sorted(frontier)}


def immutable(value):
    if isinstance(value, list):
        return tuple(map(immutable, value))
    return value


class Context:
    """Partial function graphs scoped to the exact bodies in one compilation."""

    def __init__(self, folder):
        self.programs = {}
        self.names = {}
        self.proved = {}
        self.reused = 0
        self.external = set()
        self.active = set()
        for path in folder.glob("*.jsonl"):
            with path.open() as rows:
                for row in map(json.loads, rows):
                    key = row["def"]
                    self.names[key] = row.get("external") or row["path"]
                    program = row.get("program")
                    if key in self.programs and self.programs[key] != program:
                        program = None
                    self.programs[key] = program
                    if "external" in row:
                        self.external.add(key)

    def apply(self, key, args, deadline):
        from scalar import run

        obligation = (key, immutable(args))
        if obligation in self.proved:
            self.reused += 1
            return self.proved[obligation]
        if obligation in self.active:
            raise ValueError("cyclic input obligation")
        program = self.programs.get(key)
        if not program or len(args) != len(program["inputs"]):
            raise ValueError(f"unsupported or absent callee {self.names.get(key, key)}")
        self.active.add(obligation)
        try:
            value = run(dict(program, context=self), args, deadline)
            self.proved[obligation] = value
            return value
        finally:
            self.active.remove(obligation)
