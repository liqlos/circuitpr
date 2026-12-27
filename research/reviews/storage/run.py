"""Reproduce redb #1449's allocator reload regression with two pinned revisions."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[3]
CACHE = ROOT / ".tools/pr-lab/storage"
SHAS = {
    "review": "ccd3e2e12f9ebc393ef64a2603460cb4dec82243",
    "fixed": "78d26c850d132cffddddb2f4b67ac9c12fc65cd5",
}
FILE = "src/tree_store/page_store/page_manager.rs"
BIN = Path(os.environ.get("CIRCUIT_BIN", ROOT / "target/debug/circuit")).resolve()


def run(args, **kwargs):
    return subprocess.run(args, check=True, text=True, **kwargs)


def prepare(fetch):
    CACHE.mkdir(parents=True, exist_ok=True)
    repo = CACHE / "upstream"
    if not repo.exists():
        if not fetch:
            raise SystemExit("Missing pinned checkout. Run with --fetch first.")
        run(["gh", "repo", "clone", "cberner/redb", str(repo), "--", "--filter=blob:none", "--no-checkout"])
    for name, sha in SHAS.items():
        dest = CACHE / name
        if not dest.exists():
            run(["git", "-C", str(repo), "worktree", "add", "--detach", str(dest), sha])
        actual = run(["git", "-C", str(dest), "rev-parse", "HEAD"], capture_output=True).stdout.strip()
        if actual != sha:
            raise SystemExit(f"Unexpected revision in {dest}")
        dirty = run(["git", "-C", str(dest), "status", "--porcelain", "--untracked-files=no"], capture_output=True).stdout
        if dirty:
            raise SystemExit(f"Modified tracked files in {dest}")
        pinned = subprocess.check_output(["git", "-C", str(repo), "show", f"{sha}:{FILE}"])
        if (dest / FILE).read_bytes() != pinned:
            raise SystemExit(f"Modified upstream file: {dest / FILE}")
        print(f"{name} {sha} source_sha256={hashlib.sha256(pinned).hexdigest()}")


def environment(target="tools"):
    return {
        "HOME": str(Path.home()),
        "PATH": os.environ["PATH"],
        "CARGO_HOME": str(Path.home() / ".cargo"),
        "CARGO_TARGET_DIR": str(CACHE / f"target-{target}"),
        "CARGO_PROFILE_DEV_DEBUG": "0",
        "CARGO_INCREMENTAL": "0",
        "CARGO_BUILD_JOBS": "2",
    }


def build(name):
    package = CACHE / f"build-{name}"
    package.mkdir(exist_ok=True)
    manifest = f"""[package]
name = "storage_probe_{name}"
version = "0.1.0"
edition = "2024"
[workspace]
[dependencies]
redb = {{ path = "../{name}", features = ["experimental-multiprocess"] }}
[[bin]]
name = "probe"
path = "{ROOT / 'research/reviews/storage/probe.rs'}"
"""
    (package / "Cargo.toml").write_text(manifest)
    run(["cargo", "build", "--offline", "--manifest-path", str(package / "Cargo.toml")], env=environment(name))
    return CACHE / f"target-{name}/debug/probe"


def model(name):
    source = (CACHE / name / FILE).read_text()
    start = source.index("fn reload_for_write(")
    section = source[start:]
    prefix = "if header.primary_slot().transaction_id == self.get_last_durable_transaction_id()?"
    start = section.index(prefix)
    end = section.index("{", start)
    condition = section[start + 3:end].strip()
    condition = condition.replace("header.primary_slot().transaction_id", "header_id")
    condition = condition.replace("self.get_last_durable_transaction_id()?", "durable_id")
    condition = condition.replace("self.needs_repair()", "needs_repair")
    if " ".join(condition.split()) not in (
        "header_id == durable_id", "header_id == durable_id && !needs_repair"
    ):
        raise ValueError(f"Unexpected guard: {condition}")
    path = CACHE / f"model-{name}"
    (path / "src").mkdir(parents=True, exist_ok=True)
    (path / "Cargo.toml").write_text("""[package]
name = "allocator_guard"
version = "0.1.0"
edition = "2024"
[workspace]
""")
    (path / "src/lib.rs").write_text(
        "pub fn should_reload(header_id: u64, durable_id: u64, needs_repair: bool) -> bool {\n"
        f"    !({condition})\n"
        "}\n"
    )
    schema = {
        "format": 6, "entry": "should_reload", "required": ["should_reload"],
        "nodes": [{
            "id": "should_reload", "kind": "pure",
            "inputs": [{"id": "header_id", "type": "u64"}, {"id": "durable_id", "type": "u64"},
                       {"id": "needs_repair", "type": "bool"}],
            "outputs": [{"id": "reload", "type": "bool"}],
            "bindings": [
                {"id": "different", "op": "ne", "args": ["header_id", "durable_id"]},
                {"id": "reload", "op": "or", "args": ["different", "needs_repair"]},
            ],
            "results": [{"ref": "reload"}],
            "implementation": {"mode": "bound", "symbol": "should_reload", "file": "src/lib.rs"},
        }],
    }
    (path / "circuit.json").write_text(json.dumps(schema, indent=2) + "\n")
    run(["cargo", "generate-lockfile", "--offline", "--manifest-path", str(path / "Cargo.toml")], env=environment())
    env = os.environ.copy()
    z3 = ROOT / ".tools/bin/z3"
    if z3.exists():
        env["CIRCUIT_Z3"] = str(z3)
    result = run([str(BIN), "-C", str(path), "verify", "--mir", "--native", "--budget", "10s", "--json"],
                 env=env, capture_output=True)
    report = json.loads(result.stdout)
    check = report["checks"][0]
    (CACHE / f"proof-{name}.json").write_text(result.stdout)
    proof = check["proof"]
    assert proof["safety"]["left"] == proof["safety"]["right"] == "proved"
    if name == "review":
        condition = proof["exact_condition"]
        expected = {
            "op": "and",
            "args": [{"op": "eq", "args": ["header_id", "durable_id"]}, "needs_repair"],
        }
        assert condition["predicate"] == expected, condition["predicate"]
        # The certificate asks for any disagreement between the predicate and the
        # actual difference. An UNSAT result establishes both implications.
        solver = env.get("CIRCUIT_Z3", "z3")
        certificate = run([solver, "-in"], input=condition["smt"], capture_output=True, timeout=15)
        assert certificate.stdout.strip() == "unsat", certificate.stdout
        (CACHE / "predicate-review.json").write_text(result.stdout)
        print("review exact differences: header_id == durable_id && needs_repair (UNSAT certificate)")
    else:
        assert check["status"] == "proved", check["status"]
        assert not proof.get("exact_condition"), proof.get("exact_condition")
    print(f"{name} guard={check['status']}")
    return check["status"]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--fetch", action="store_true", help="Clone pinned upstream sources if absent")
    parser.add_argument("--prove", action="store_true", help="Also check the extracted guard with CircuitPR and Z3")
    args = parser.parse_args()
    prepare(args.fetch)
    results = {}
    for name in SHAS:
        binary = build(name)
        results[name] = {}
        for scenario in ("clean", "abort", "panic", "panic-peer-commit"):
            with tempfile.TemporaryDirectory(dir=CACHE) as tmp:
                response = run([str(binary), str(Path(tmp) / "test.redb"), scenario],
                               env=environment(), capture_output=True, timeout=30)
                results[name][scenario] = json.loads(response.stdout)
    for name, scenarios in results.items():
        for scenario, result in scenarios.items():
            expected = "error" if name == "review" and scenario == "panic" else "ok"
            assert result["peer_begin_write"] == expected, (name, scenario, result)
    if args.prove:
        assert model("review") == "refuted"
        assert model("fixed") == "proved"
    out = {
        "scope": "redb public API, two MultiWriterProcess handles; panic rollback, next commit, peer begin_write",
        "versions": SHAS,
        "columns": ["Scenario", "Reviewed", "Fixed"],
        "rows": [[scenario, results["review"][scenario]["peer_begin_write"],
                  results["fixed"][scenario]["peer_begin_write"]]
                 for scenario in ("clean", "abort", "panic", "panic-peer-commit")],
        "results": results,
    }
    print(json.dumps(out, ensure_ascii=False, indent=2))
    (ROOT / "research/reviews/storage/results.json").write_text(json.dumps(out, ensure_ascii=False, indent=2) + "\n")


if __name__ == "__main__":
    main()
