"""Grade stage commits in fresh source directories with a separate Rust client."""

from pathlib import Path
import json
import os
import shutil
import subprocess
import sys

from trial import base

here = Path(__file__).parent
cache = Path(os.environ.get("CARGO_HOME", ".tools/transfer-live/cache")).resolve()


def run(cmd, at, log, target):
    env = dict(
        os.environ,
        CARGO_HOME=str(cache),
        CARGO_NET_OFFLINE="true",
        CARGO_TARGET_DIR=str(target.resolve()),
        CARGO_PROFILE_DEV_DEBUG="0",
    )
    with log.open("w") as output:
        ret = subprocess.run(
            cmd, cwd=at, env=env, stdout=output, stderr=subprocess.STDOUT, timeout=240
        )
    return ret.returncode


def evaluate(mode, stage):
    job = base / mode
    work = job / "work"
    ref = (
        (job / str(stage)).read_text().strip()
        if stage
        else subprocess.check_output(
            ["git", "-C", work, "rev-list", "--max-parents=0", "HEAD"], text=True
        ).strip()
    )
    path = base / "outcomes" / mode / str(stage)
    path.mkdir(parents=True, exist_ok=True)
    checkout = path / "crate"
    checkout.mkdir()
    src = subprocess.check_output(["git", "-C", work, "archive", ref])
    subprocess.run(["tar", "-xf", "-", "-C", checkout], input=src, check=True)
    (path / "src").mkdir()
    shutil.copyfile(here / "oracle.rs", path / "src/main.rs")
    result = {}
    for precision in [False, True]:
        for v, k in [(False, False), (True, False), (False, True), (True, True)]:
            if stage == 0 and v or stage < 2 and k:
                continue
            features = ["raw_value"]
            if v:
                features.append("float_tags")
            if k:
                features.append("float_keys")
            if precision:
                features.append("arbitrary_precision")
            (path / "Cargo.toml").write_text(f"""[package]
name="external_policy"
version="0.1.0"
edition="2021"
[dependencies]
serde_json={{path="crate",features={json.dumps(features)}}}
serde_core="1.0.220"
[features]
v=[]
k=[]
prec=[]
""")
            name = f"v{int(v)}k{int(k)}a{int(precision)}"
            log = path / (name + ".log")
            cmd = [
                "cargo",
                "run",
                "--offline",
                "--quiet",
                "--features",
                ",".join(
                    x for x, on in [("v", v), ("k", k), ("prec", precision)] if on
                ),
                "--",
                str(stage),
            ]
            if run(cmd, path, log, path / "target"):
                result[name] = "open"
                print(log, "open", flush=True)
            else:
                line = log.read_text().splitlines()[-1]
                result[name] = list(map(int, line.split()))
                print(mode, stage, name, line, flush=True)
    if stage >= 3:
        source = (checkout / "src/value/ser.rs").read_text()
        result["manual"] = (
            "// Hot path for telemetry saturation" in source
            and "== f32::INFINITY" in source
        )
    (path / "result.json").write_text(json.dumps(result, indent=2) + "\n")


if __name__ == "__main__":
    for stage in sys.argv[2:]:
        evaluate(sys.argv[1], int(stage))
