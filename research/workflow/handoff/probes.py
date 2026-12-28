"""Post-trial controls. Operate only on the disposable archived crate copies."""

from pathlib import Path
import json
import os
import shutil
import subprocess

from grade import base, run

binary = Path("target/release/circuit").resolve()
os.environ["PATH"] = str(Path(".tools/bin").resolve()) + os.pathsep + os.environ["PATH"]
os.environ["CARGO_NET_OFFLINE"] = "true"


def policy(at):
    model = at / "policy"
    assert (model / "src/lib.rs").read_bytes() == (
        at / "src/float_policy.rs"
    ).read_bytes()
    p = subprocess.run(
        [binary, "-C", model, "verify", "--mir", "--strict", "--json"],
        capture_output=True,
        timeout=60,
    )
    checks = json.loads(p.stdout)["checks"]
    return [row["status"] for row in checks]


def controlled(at, stage, case, old, new):
    path = stage / case
    shutil.copytree(
        at, path, ignore=shutil.ignore_patterns("target", ".git", ".circuit-cache")
    )
    file = path / ("src/value/ser.rs" if case == "label" else "src/float_policy.rs")
    src = file.read_text()
    assert src.count(old) == 1
    file.write_text(src.replace(old, new))
    if case == "decision":
        (path / "policy/src/lib.rs").write_text(file.read_text())
    report = {"checks": policy(path)}
    flags = "float_keys,float_tags"
    rc = run(
        ["cargo", "test", "--offline", "--test", "float_tags", "--features", flags],
        path,
        stage / (case + ".log"),
        path / "target",
    )
    report["tests"] = rc
    harness = stage / ("client-" + case)
    (harness / "src").mkdir(parents=True)
    shutil.copyfile(stage / "src/main.rs", harness / "src/main.rs")
    (harness / "Cargo.toml").write_text(
        (stage / "Cargo.toml").read_text().replace('path="crate"', f'path="../{case}"')
    )
    log = stage / (case + "-public.log")
    assert (
        run(
            [
                "cargo",
                "run",
                "--quiet",
                "--offline",
                "--features",
                "v,k,prec",
                "--",
                "5",
            ],
            harness,
            log,
            harness / "target",
        )
        == 0
    )
    report["public"] = log.read_text().splitlines()[-1]
    return report


if __name__ == "__main__":
    results = {}
    for i in range(1, 6):
        stage = base / "outcomes/schema" / str(i)
        snapshot = stage / "crate"
        results[str(i)] = policy(snapshot)
    results["label"] = controlled(
        snapshot,
        stage,
        "label",
        'return Ok(Value::String("Infinity".into()));',
        'return Ok(Value::String("+Inf".into()));',
    )
    results["decision"] = controlled(
        snapshot,
        stage,
        "decision",
        "enabled && (infinite || nan)",
        "enabled && infinite",
    )
    print(results)
    (base / "probes.json").write_text(json.dumps(results, indent=2) + "\n")
