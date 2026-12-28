"""Rerun pinned upstream Rust tests with the archived source inventory."""

import argparse
import json
from pathlib import Path
import subprocess

import collect

ROOT = Path(__file__).resolve().parent


def run(*cmd, **kwargs):
    return subprocess.run(cmd, check=True, **kwargs)


def build(case, info, work, image):
    print(case, flush=True)
    trial = work / case
    trial.mkdir()
    repo = trial / "source"
    run("git", "init", "-q", repo)
    run(
        "git",
        "-C",
        repo,
        "fetch",
        "--no-tags",
        "--depth=1",
        "--no-recurse-submodules",
        info["url"].split("/pull/")[0] + ".git",
        info["head"],
    )
    sha = subprocess.check_output(["git", "-C", repo, "rev-parse", "FETCH_HEAD"], text=True).strip()
    if sha != info["head"]:
        raise ValueError("Revision mismatch")
    run("git", "-C", repo, "checkout", "--quiet", "--detach", sha)
    cargo = trial / "cache"
    cargo.mkdir()
    target = trial / "target"
    target.mkdir()
    src = repo / info["file"]
    probe = ROOT / "probe/target/debug/probe"
    out = trial / "patched.rs"
    inventory = trial / "events.json"
    run(probe, src, out, inventory, "--arms", *info["functions"])
    expected = ROOT / "models" / case / "events.json"
    if json.loads(inventory.read_text()) != json.loads(expected.read_text()):
        raise ValueError(f"Probe inventory changed for {case}")
    toolchain = subprocess.check_output(
        ["docker", "run", "--rm", "--network", "none", image, "rustup", "show", "active-toolchain"],
        text=True,
    ).split()[0]
    common = [
        "docker",
        "run",
        "--rm",
        "--cap-drop=ALL",
        "--security-opt=no-new-privileges",
        "-v",
        f"{repo}:/head:ro",
        "-v",
        f"{cargo}:/cache",
        "-e",
        "CARGO_HOME=/cache",
        "-e",
        f"RUSTUP_TOOLCHAIN={toolchain}",
        "-e",
        "CARGO_PROFILE_TEST_DEBUG=0",
        "-e",
        "CARGO_INCREMENTAL=0",
        "-v",
        f"{target}:/build",
        "-e",
        "CARGO_TARGET_DIR=/build",
        "-w",
        "/trial",
    ]
    run(
        *common,
        image,
        "bash",
        "-ec",
        'cp -r /head/. /tmp/src; cd /tmp/src; cargo fetch --target "$(rustc --print host-tuple)"',
    )
    for key in ("unedited", "capture", "recheck"):
        mount = [] if key == "unedited" else ["-v", f"{out}:/events.rs:ro"]
        with (trial / (key + ".log")).open("wb") as log:
            run(
                *common,
                "--network",
                "none",
                *mount,
                image,
                "bash",
                "-ec",
                'cp -r /head/. /tmp/src; cd /tmp/src; if test -f /events.rs; then cp /events.rs "$1"; fi; '
                'shift; cargo test --offline --quiet "$@" -- --show-output --format pretty --test-threads=1',
                "_",
                info["file"],
                *info["suite"],
                stdout=log,
                stderr=subprocess.STDOUT,
            )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("work", type=Path)
    parser.add_argument("--image", default="circuitpr-replay")
    parser.add_argument(
        "--trust-builds",
        required=True,
        action="store_true",
        help="Authorize compiling and running upstream code and dependencies",
    )
    args = parser.parse_args()
    run("cargo", "build", "--locked", "--manifest-path", ROOT / "probe/Cargo.toml")
    work = args.work.resolve()
    work.mkdir(parents=True, exist_ok=False)
    for case, info in json.loads((ROOT / "cases.json").read_text()).items():
        build(case, info, work, args.image)
    collect.capture(work)
