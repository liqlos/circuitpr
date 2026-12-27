#!/usr/bin/env python3
"""Explore finite action sequences using native Rust observations."""
import argparse
import collections
import hashlib
import importlib.util
import itertools
import json
import os
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[3]
HERE = Path(__file__).resolve().parent
CACHE = ROOT / ".tools/pr-lab/state"
COMMITS = {
    "before": "cfe06d47bf49ee8af1d84a7294d7c974c18feb86",
    "after": "b599254609911b51b5a187f0600968c229c613bb",
}
HASHES = {
    "before": {
        "resize": "fd45b6d8016db1d560bd4f8e1317a4712ccd67dd5c10bcb1d52cfa3094a388de",
        "buffers": "015500a5190130544d9b0e9044199f5992312935bea83166b9d864924c90f292",
    },
    "after": {
        "resize": "f7088d9cd875f0ae6b4d4c542692a1784fd9ee14eed4e39a94143d4670d8e0af",
        "buffers": "b081d700f1aa21f03c5086ccb5127018653938653e222039f04b278af44a8011",
    },
}
COMMON = {
    "inline": "e4333c07672c1ab3586025f9e0c3deb325b511f44f36446036c8ad73c5937af7",
    "cursor": "d0f568594b4c205b5e7722a298c9fac64cded0be7bcd7bca3e419476182d367c",
    "init": "78e2d9081f7288d20f38b8cdf7c9ac95c3540de8baa3e6038ecbc6afaec40adb",
}


def command(args, **kwargs):
    return subprocess.run(args, check=True, **kwargs)


def check_hash(path, expected):
    actual = hashlib.sha256(path.read_bytes()).hexdigest()
    if actual != expected:
        raise RuntimeError(f"Unexpected source hash for {path}: {actual}")


def check_archive(repo, sha, directory):
    tree = subprocess.check_output(["git", "-C", str(repo), "ls-tree", "-rz", "--full-tree", sha])
    tracked = set()
    for entry in tree.split(b"\0"):
        if not entry:
            continue
        info, name = entry.split(b"\t", 1)
        mode, kind, expected = info.split()
        if kind != b"blob":
            raise RuntimeError(f"Unsupported archive entry {entry!r}")
        relative = Path(os.fsdecode(name))
        tracked.add(relative)
        path = directory / relative
        data = os.fsencode(os.readlink(path)) if mode == b"120000" else path.read_bytes()
        actual = hashlib.sha1(b"blob " + str(len(data)).encode() + b"\0" + data).hexdigest().encode()
        if actual != expected:
            raise RuntimeError(f"Archive differs from pinned Git tree: {path}")
    generated = Path("ratatui-core/examples/circuit_state_probe.rs")
    if generated in tracked:
        raise RuntimeError("The probe would overwrite an upstream file")
    for path in directory.rglob("*"):
        if (path.is_file() or path.is_symlink()) and path.relative_to(directory) not in tracked | {generated}:
            raise RuntimeError(f"Unexpected file in archived source: {path}")


def build(repo):
    CACHE.mkdir(parents=True, exist_ok=True)
    spec = importlib.util.spec_from_file_location("sequences", ROOT / "research/reviews/sequences/run.py")
    sequences = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(sequences)
    generated = CACHE / "windows"
    generated.mkdir(exist_ok=True)
    (generated / "before.rs").write_text(sequences.source("itertools-before"))
    (generated / "after.rs").write_text(sequences.itertools_fixed(sequences.source("itertools-after")))
    windows = CACHE / "windows-probe"
    command(["rustc", "--edition=2024", str(HERE / "windows.rs"), "-o", str(windows)],
            env=dict(os.environ, CIRCUIT_STATE_GENERATED=str(generated)))

    if not repo.exists():
        command(["gh", "repo", "clone", "ratatui/ratatui", str(repo), "--",
                 "--filter=blob:none", "--no-checkout", "--depth=1"])
    probes = {}
    for version, sha in COMMITS.items():
        found = subprocess.run(["git", "-C", str(repo), "cat-file", "-e", sha + "^{commit}"],
                               stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        if found.returncode:
            command(["git", "-C", str(repo), "fetch", "--depth=1", "origin", sha])
        directory = CACHE / ("ratatui-" + sha)
        if not directory.exists():
            directory.mkdir()
            archive = subprocess.Popen(["git", "-C", str(repo), "archive", sha], stdout=subprocess.PIPE)
            try:
                command(["tar", "-xf", "-", "-C", str(directory)], stdin=archive.stdout)
            finally:
                archive.stdout.close()
            if archive.wait():
                raise RuntimeError("git archive failed")
        check_archive(repo, sha, directory)
        for name, expected in (HASHES[version] | COMMON).items():
            check_hash(directory / "ratatui-core/src/terminal" / (name + ".rs"), expected)
        example = directory / "ratatui-core/examples/circuit_state_probe.rs"
        example.parent.mkdir(exist_ok=True)
        example.write_text((HERE / "viewport.rs").read_text())
        target = CACHE / ("target-" + version)
        env = dict(os.environ, CARGO_TARGET_DIR=str(target), CARGO_NET_OFFLINE="true")
        command(["cargo", "build", "--locked", "--offline", "--manifest-path", str(directory / "Cargo.toml"),
                 "-p", "ratatui-core", "--example", "circuit_state_probe"], env=env,
                stdout=subprocess.DEVNULL)
        probes[version] = target / "debug/examples/circuit_state_probe"
    return windows, probes


class Probe:
    def __init__(self, binary, prefix=()):
        self.process = subprocess.Popen([str(binary)], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                        text=True, bufsize=1)
        self.prefix = prefix
        self.cache = {}
        self.calls = 0

    def __call__(self, actions):
        actions = tuple(actions)
        if actions not in self.cache:
            line = " ".join(map(str, self.prefix)) + " " if self.prefix else ""
            self.process.stdin.write(line + ",".join(actions) + "\n")
            self.process.stdin.flush()
            response = self.process.stdout.readline()
            if not response:
                raise RuntimeError(f"Native probe stopped ({self.process.poll()})")
            self.cache[actions] = json.loads(response)
            self.calls += 1
        return self.cache[actions]

    def close(self):
        self.process.stdin.close()
        if self.process.wait():
            raise RuntimeError("Native probe failed")


def frozen(value):
    if isinstance(value, list):
        return tuple(map(frozen, value))
    if isinstance(value, dict):
        return tuple((k, frozen(v)) for k, v in sorted(value.items()))
    return value


def normalized(action, observation, kind):
    if kind == "windows" and action == "length":
        return observation["valid"]
    return observation


def machine(probe, actions, kind, limit=10000):
    """Discover reachable states by replaying representatives in the real program."""
    start = probe(())
    keys = {frozen(start["key"]): 0}
    prefixes = [()]
    states = []
    for prefix in prefixes:
        current = probe(prefix)
        edges = {}
        for action in actions:
            path = prefix + (action,)
            result = probe(path)
            key = frozen(result["key"])
            if key not in keys:
                if len(keys) >= limit:
                    raise RuntimeError("State limit reached; no completeness claim")
                keys[key] = len(keys)
                prefixes.append(path)
            edges[action] = {"to": keys[key], "observed": normalized(action, result["observation"], kind),
                             "detail": result["observation"]}
        states.append({"key": current["key"], "edges": edges})
    return {"initial": 0, "states": states}, prefixes


def witness(left, right, actions):
    """Breadth-first search of the product. Each action has unit cost."""
    queue = collections.deque([(left["initial"], right["initial"], ())])
    seen = set()
    probes = 0
    while queue:
        a, b, path = queue.popleft()
        if (a, b) in seen:
            continue
        seen.add((a, b))
        for action in actions:
            x = left["states"][a]["edges"][action]
            y = right["states"][b]["edges"][action]
            probes += 1
            step = {"action": action, "before": x["detail"], "after": y["detail"],
                    "state_before": left["states"][x["to"]]["key"],
                    "state_after": right["states"][y["to"]]["key"]}
            if x["observed"] != y["observed"]:
                return {"steps": [*path, step], "pairs": len(seen), "edges": probes}
            queue.append((x["to"], y["to"], path + (step,)))
    return {"steps": [], "pairs": len(seen), "edges": probes}


def native_witness(left, right, actions, kind, limit=10000):
    """Search on demand, retaining a concrete replayable prefix for each state pair."""
    start = (frozen(left(())["key"]), frozen(right(())["key"]))
    queue = collections.deque([(start, ())])
    seen = {start}
    edges = 0
    while queue:
        _, prefix = queue.popleft()
        for action in actions:
            path = prefix + (action,)
            a, b = left(path), right(path)
            edges += 1
            if normalized(action, a["observation"], kind) != normalized(action, b["observation"], kind):
                return {"actions": list(path), "pairs": len(seen), "edges": edges}
            key = (frozen(a["key"]), frozen(b["key"]))
            if key not in seen:
                if len(seen) >= limit:
                    return {"actions": None, "pairs": len(seen), "edges": edges}
                seen.add(key)
                queue.append((key, path))
    return {"actions": [], "pairs": len(seen), "edges": edges}


def congruence(graph, actions, project):
    """A partition is safe for this finite machine iff successors and outputs agree."""
    representatives = {}
    for i, state in enumerate(graph["states"]):
        key = frozen(project(state["key"]))
        signature = tuple((frozen(state["edges"][a]["observed"]),
                           frozen(project(graph["states"][state["edges"][a]["to"]]["key"])))
                          for a in actions)
        if key in representatives and representatives[key][1] != signature:
            return {"valid": False, "states": [representatives[key][0], i]}
        representatives[key] = (i, signature)
    return {"valid": True, "classes": len(representatives)}


def minimize(graph, actions):
    """Refine the finite graph by observations and successor classes."""
    classes = [0] * len(graph["states"])
    while True:
        signatures = {}
        next_classes = []
        for state in graph["states"]:
            signature = tuple((frozen(state["edges"][a]["observed"]), classes[state["edges"][a]["to"]])
                              for a in actions)
            if signature not in signatures:
                signatures[signature] = len(signatures)
            next_classes.append(signatures[signature])
        if next_classes == classes:
            break
        classes = next_classes
    representatives = {}
    for i, c in enumerate(classes):
        representatives.setdefault(c, i)
    states = []
    for c in range(len(representatives)):
        state = graph["states"][representatives[c]]
        states.append({"key": c, "edges": {
            a: {**state["edges"][a], "to": classes[state["edges"][a]["to"]]} for a in actions}})
    return {"initial": classes[graph["initial"]], "states": states}


def audit_projection(probe, actions, depth, project):
    """Independently enumerate short prefixes to expose an incomplete state key."""
    representatives = {}
    checked = 0
    for size in range(depth + 1):
        for prefix in itertools.product(actions, repeat=size):
            key = frozen(project(probe(prefix)["key"]))
            following = [probe(prefix + (a,)) for a in actions]
            signature = tuple((frozen(x["observation"]), frozen(project(x["key"]))) for x in following)
            checked += 1
            if key in representatives and representatives[key][1] != signature:
                old_prefix, old_sig = representatives[key]
                i = next(i for i in range(len(actions)) if old_sig[i] != signature[i])
                return {"valid": False, "prefixes": [list(old_prefix), list(prefix)],
                        "next_action": actions[i],
                        "checked": checked}
            representatives[key] = (prefix, signature)
    return {"valid": True, "checked": checked}


def audit_edges(probe, graph, prefixes, actions):
    """Replay every incoming edge and one further action against its representative."""
    checked = 0
    for i, prefix in enumerate(prefixes):
        for action in actions:
            target = graph["states"][i]["edges"][action]["to"]
            for following in actions:
                actual = probe(prefix + (action, following))
                representative = probe(prefixes[target] + (following,))
                if actual != representative:
                    return {"valid": False, "prefix": [*prefix, action, following],
                            "representative": [*prefixes[target], following], "checked": checked}
                checked += 1
    return {"valid": True, "checked": checked}


def enumerate_witness(left, right, actions, depth):
    for size in range(1, depth + 1):
        for path in itertools.product(actions, repeat=size):
            a, b = left["initial"], right["initial"]
            for action in path:
                x, y = left["states"][a]["edges"][action], right["states"][b]["edges"][action]
                if x["observed"] != y["observed"]:
                    return list(path)
                a, b = x["to"], y["to"]
    return []


def replay(probe, result):
    prefix = []
    for step in result["steps"]:
        prefix.append(step["action"])
        native = probe(prefix)
        assert native["observation"] == step["detail"] and native["key"] == step["state"]


def experiment(windows, viewport):
    result = {"scope": "Finite native action families; output and future state are separate.",
              "cases": [], "metrics": {}, "witnesses": []}
    actions = ("next", "length")
    for length in range(7):
        for width in range(1, 7):
            probes = [Probe(windows, (length, width, version)) for version in ("before", "after")]
            try:
                lazy = native_witness(*probes, actions, "windows")
                graphs = [machine(p, actions, "windows")[0] for p in probes]
                check = [congruence(g, actions, lambda x: x) for g in graphs]
                assert all(c["valid"] for c in check)
                found = witness(*graphs, actions)
                assert lazy["actions"] == [s["action"] for s in found["steps"]]
                expected = enumerate_witness(*graphs, actions, len(found["steps"]) or 2)
                assert expected == [s["action"] for s in found["steps"]]
                result["cases"].append({"case": "itertools", "length": length, "width": width,
                                        "states": [len(g["states"]) for g in graphs],
                                        "congruence": check, "search": found, "lazy": lazy})
                if found["steps"] and len(result["witnesses"]) == 0:
                    result["witnesses"].append({"case": "itertools", "length": length, "width": width,
                                                "steps": found["steps"]})
            finally:
                for p in probes:
                    p.close()
    actions = ("r12", "r14", "r10", "r8", "e4", "e6", "t4", "t6")
    probes = [Probe(viewport[v]) for v in ("before", "after")]
    try:
        lazy = native_witness(*probes, actions, "viewport")
        lazy_calls = [p.calls for p in probes]
        discoveries = [machine(p, actions, "viewport") for p in probes]
        graphs = [g for g, _ in discoveries]
        complete = [congruence(g, actions, lambda x: x) for g in graphs]
        assert all(c["valid"] for c in complete)
        projected = [congruence(g, actions, lambda x: x[:6]) for g in graphs]
        audit = [audit_projection(p, actions, 2, lambda x: x[:6]) for p in probes]
        full_audit = [audit_projection(p, actions, 2, lambda x: x) for p in probes]
        assert all(a["valid"] for a in full_audit)
        edges_audit = [audit_edges(p, g, prefixes, actions)
                       for p, (g, prefixes) in zip(probes, discoveries)]
        assert all(a["valid"] for a in edges_audit)
        minimized = [minimize(g, actions) for g in graphs]
        assert all(congruence(g, actions, lambda x: x)["valid"] for g in minimized)
        found = witness(*graphs, actions)
        assert lazy["actions"] == [s["action"] for s in found["steps"]]
        assert enumerate_witness(*graphs, actions, len(found["steps"])) == [s["action"] for s in found["steps"]]
        reduced = witness(*minimized, actions)
        assert [s["action"] for s in reduced["steps"]] == [s["action"] for s in found["steps"]]
        assert found["steps"] and len(found["steps"]) == 2
        for i, probe in enumerate(probes):
            replay(probe, {"steps": [{"action": s["action"], "detail": s["before" if i == 0 else "after"],
                                      "state": s["state_before" if i == 0 else "state_after"]}
                                     for s in found["steps"]]})
        result["cases"].append({"case": "ratatui", "states": [len(g["states"]) for g in graphs],
                                "congruence": complete, "without_tracked_cursor": projected,
                                "native_projection_audit": audit, "native_full_key_audit": full_audit,
                                "native_edge_audit": edges_audit,
                                "minimized_states": [len(g["states"]) for g in minimized],
                                "minimized_search": {"pairs": reduced["pairs"], "edges": reduced["edges"]},
                                "search": found, "lazy": lazy})
        result["witnesses"].append({"case": "ratatui", "steps": found["steps"]})
        result["metrics"] = {
            "windows_cases": 42,
            "windows_with_invalid_report": sum(bool(c["search"]["steps"]) for c in result["cases"]
                                                if c["case"] == "itertools"),
            "viewport_native_calls": [p.calls for p in probes],
            "viewport_naive_prefixes_through_depth_4": sum(len(actions) ** n for n in range(5)),
            "viewport_reachable_states": [len(g["states"]) for g in graphs],
            "viewport_minimized_states": [len(g["states"]) for g in minimized],
            "viewport_product_edges_to_witness": found["edges"],
            "viewport_minimized_edges_to_witness": reduced["edges"],
            "viewport_lazy_native_calls": lazy_calls,
            "viewport_naive_prefixes_through_witness": sum(len(actions) ** n for n in range(len(found["steps"]) + 1)),
        }
    finally:
        for p in probes:
            p.close()
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", type=Path,
                        help="existing Ratatui Git clone, used read-only")
    parser.add_argument("--write", action="store_true", help="replace the recorded results")
    args = parser.parse_args()
    if args.repo and not args.repo.is_dir():
        parser.error("--repo must point to an existing Git clone")
    repo = args.repo or CACHE / "repo"
    existing = ROOT / ".tools/pr-lab/graphics/ratatui"
    if not args.repo and not repo.exists() and existing.exists():
        repo = existing
    windows, viewport = build(repo.resolve())
    data = experiment(windows, viewport)
    text = json.dumps(data, ensure_ascii=False, indent=2) + "\n"
    destination = HERE / "results.json"
    if args.write:
        destination.write_text(text)
    elif destination.read_text() != text:
        raise SystemExit("Results differ. Inspect before using --write.")
    print(json.dumps(data["metrics"], ensure_ascii=False))


if __name__ == "__main__":
    main()
