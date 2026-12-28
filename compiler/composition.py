"""Relational obligations over direct calls in one build. Hashes are candidate filters."""

from collections import defaultdict
import hashlib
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


def stable_json(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False)


def valid_environment(environment):
    if not isinstance(environment, dict):
        return False
    required = {
        "features",
        "language_features",
        "cfg",
        "target",
        "rustc",
        "driver",
        "options",
    }
    if not required.issubset(environment):
        return False
    for field in (
        "features",
        "language_features",
        "cfg",
        "target",
        "rustc",
        "driver",
        "options",
    ):
        if not isinstance(environment[field], list) or not all(
            isinstance(item, str) for item in environment[field]
        ):
            return False
    for field in ("target", "rustc", "driver", "options"):
        if not environment[field]:
            return False
    return True


def driver_environment(folder, compilations):
    paths = sorted(folder.glob("circuit-environment-*.json"))
    if not paths:
        return None
    envelopes = {}
    for path in paths:
        try:
            envelope = json.loads(path.read_text())
        except (OSError, ValueError, TypeError):
            return None
        if not isinstance(envelope, dict) or envelope.get("schema") != 1:
            return None
        required = {
            "crate",
            "features",
            "language_features",
            "cfg",
            "target",
            "rustc",
            "driver",
            "options",
        }
        if not required.issubset(envelope):
            return None
        if not isinstance(envelope["crate"], str) or not envelope["crate"]:
            return None
        for field in ("features", "language_features", "cfg"):
            if not isinstance(envelope[field], list) or not all(
                isinstance(item, str) for item in envelope[field]
            ):
                return None
        for field in ("target", "rustc", "driver", "options"):
            if not isinstance(envelope[field], str) or not envelope[field]:
                return None
        stem = path.name.removeprefix("circuit-environment-").removesuffix(".json")
        if stem in envelopes:
            return None
        envelopes[stem] = envelope
    for stem, crate_names in compilations.items():
        if len(crate_names) != 1:
            return None
        envelope = envelopes.get(stem)
        if envelope is None or envelope["crate"] not in crate_names:
            return None
    ordered = sorted(envelopes.values(), key=stable_json)
    environment = {"envelopes": ordered}
    for field in ("features", "language_features", "cfg"):
        environment[field] = sorted(
            {item for envelope in ordered for item in envelope[field]}
        )
    for field in ("target", "rustc", "driver", "options"):
        environment[field] = sorted({envelope[field] for envelope in ordered})
    return environment if valid_environment(environment) else None


class Context:
    """Partial function graphs scoped to the exact bodies in one compilation."""

    def __init__(self, folder, cache=None, environment=None):
        self.programs = {}
        self.names = {}
        self.proved = {}
        self.reused = 0
        self.external = set()
        self.active = set()
        self.cache = cache
        self.environment = environment
        self.environment_fingerprint = None
        self.cache_hits = 0
        self.atomic_loads = 0
        self.rows = {}
        self.effect_info = {}
        self.fingerprints = {}
        self.compilations = {}
        for path in folder.glob("*.jsonl"):
            with path.open() as rows:
                for row in map(json.loads, rows):
                    key = row["def"]
                    self.names[key] = row.get("external") or row["path"]
                    program = row.get("program")
                    if key in self.programs and self.programs[key] != program:
                        program = None
                    self.programs[key] = program
                    inputs = (program or {}).get("inputs", [])
                    atomic_load = (
                        (row.get("external") or "").endswith("::load")
                        and bool(inputs)
                        and isinstance(inputs[0], dict)
                        and isinstance(inputs[0].get("reference"), dict)
                        and "atomic" in inputs[0]["reference"]
                    )
                    info = (tuple(row.get("effects") or []), bool(row.get("calls")), atomic_load)
                    if key in self.effect_info and self.effect_info[key] != info:
                        self.effect_info[key] = None
                    else:
                        self.effect_info[key] = info
                    if self.cache is not None:
                        if key in self.rows and self.rows[key] != row:
                            self.rows[key] = None
                        else:
                            self.rows[key] = row
                    if "external" not in row:
                        self.compilations.setdefault(path.stem, set()).add(row["crate"])
                    if "external" in row:
                        self.external.add(key)
        if self.cache is not None:
            if self.environment is not None:
                if not valid_environment(self.environment):
                    self.environment = None
            else:
                self.environment = driver_environment(folder, self.compilations)

    def dependency_fingerprint(self, key, active=None):
        if key in self.fingerprints:
            return self.fingerprints[key]
        if active is None:
            active = set()
        if key in active:
            return None
        row = self.rows.get(key)
        if row is None or row.get("program") is None:
            return None
        required = {"body", "inputs", "result", "program", "calls", "drop"}
        if not required.issubset(row):
            return None
        if "external" in row and (
            row.get("effects") != []
            or not {"body", "inputs", "result", "calls", "drop", "effects"}.issubset(row)
        ):
            return None
        if row.get("drop"):
            return None
        result = row.get("result") or ""
        if "Future" in result or "async" in result:
            return None
        active = active | {key}
        dependencies = []
        for call in row.get("calls", []):
            target = call.get("id")
            if not target:
                return None
            dependency = self.dependency_fingerprint(target, active)
            if dependency is None:
                return None
            dependencies.append([call.get("path"), dependency])
        value = stable_json(
            {
                "body": row.get("body"),
                "inputs": row.get("inputs"),
                "result": row.get("result"),
                "program": row["program"],
                "calls": row.get("calls", []),
                "effects": row.get("effects"),
                "external": row.get("external"),
                "dependencies": dependencies,
            }
        )
        self.fingerprints[key] = value
        return value

    def cache_key(self, key, args):
        if self.cache is None or not isinstance(self.environment, dict):
            return None
        if not valid_environment(self.environment):
            return None
        dependency = self.dependency_fingerprint(key)
        if dependency is None:
            return None
        if self.environment_fingerprint is None:
            try:
                encoded = stable_json(self.environment).encode()
            except (TypeError, ValueError):
                return None
            self.environment_fingerprint = hashlib.sha256(encoded).hexdigest()
        return self.environment_fingerprint, dependency, key, immutable(args)

    def apply(self, key, args, deadline):
        from scalar import run

        info = self.effect_info.get(key)
        if info is None:
            raise ValueError(f"unsupported or absent callee {self.names.get(key, key)}")
        effects, calls, atomic_load = info
        effects = set(effects)
        atomic_load = atomic_load and effects <= {"external", "panic"}
        if effects & {"indirect", "drop", "async"} or (
            "external" in effects and not atomic_load and not calls
        ):
            raise ValueError("unsupported callee effects")
        if atomic_load:
            self.atomic_loads += 1
        loads_before = self.atomic_loads
        obligation = (key, immutable(args))
        if obligation in self.proved:
            self.reused += 1
            return self.proved[obligation]
        cache_key = self.cache_key(key, args)
        if cache_key is not None and cache_key in self.cache:
            self.cache_hits += 1
            value = self.cache[cache_key]
            self.proved[obligation] = value
            return value
        if obligation in self.active:
            raise ValueError("cyclic input obligation")
        program = self.programs.get(key)
        if not program or len(args) != len(program["inputs"]):
            raise ValueError(f"unsupported or absent callee {self.names.get(key, key)}")
        self.active.add(obligation)
        try:
            value = run(dict(program, context=self), args, deadline)
            if not atomic_load and self.atomic_loads == loads_before:
                self.proved[obligation] = value
            if cache_key is not None and not atomic_load and self.atomic_loads == loads_before:
                self.cache[cache_key] = value
            return value
        finally:
            self.active.remove(obligation)
