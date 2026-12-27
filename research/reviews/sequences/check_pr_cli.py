#!/usr/bin/env python3
"""Compare the pinned pr transformations and CLIs with GNU pr."""
import argparse
import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess

ROOT = Path(__file__).resolve().parent
SCRATCH = ROOT.parent.parent.parent / ".tools/pr-lab/utils/pr-cli-check"
SHA = "348f7202b90c7a65d52e9f011061460dea794b2e"
CASES = [
    ["-n", "a"], ["-n", "x"], ["-n", "3"], ["-na", "file.txt"],
    ["-na3", "file.txt"], ["-n=3", "file.txt"], ["-n", "file.txt"],
    ["-n", "-t", "file.txt"], ["-n", "a", "file.txt"],
    ["-n", "a3", "file.txt"], ["-n", "--", "a"],
    ["-n=3", "-t", "-n", "file.txt"], ["-h", "-n=3", "-t", "file.txt"],
    ["--", "-n=3"],
]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--gnu-pr", default=shutil.which("gpr"))
    parser.add_argument("--online", action="store_true", help="allow Cargo to download dependencies")
    args = parser.parse_args()
    if not args.gnu_pr:
        parser.error("provide --gnu-pr pointing to GNU pr")
    spec = importlib.util.spec_from_file_location("sequences", ROOT / "run.py")
    sequences = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(sequences)
    SCRATCH.mkdir(parents=True, exist_ok=True)
    upstream = SCRATCH / "uutils-coreutils-348f720"
    if not upstream.exists():
        archive = SCRATCH / "source.tar.gz"
        with archive.open("wb") as output:
            subprocess.run(["gh", "api", f"repos/uutils/coreutils/tarball/{SHA}"],
                           stdout=output, check=True)
        subprocess.run(["tar", "-xzf", str(archive), "-C", str(SCRATCH)], check=True)
    env = dict(os.environ, CARGO_PROFILE_DEV_DEBUG="0", CARGO_TARGET_DIR=str(SCRATCH / "target"))
    flags = ["--locked"] + ([] if args.online else ["--offline"])
    pr_source = upstream / "src/uu/pr/src/pr.rs"
    for version in ("after", "before"):
        pr_source.write_text(sequences.source("uutils-" + version))
        subprocess.run(["cargo", "build", *flags, "-p", "uu_pr", "--bin", "pr"],
                       cwd=upstream, env=env, check=True)
        shutil.copy2(SCRATCH / "target/debug/pr", SCRATCH / ("pr-" + version))
    pr_source.write_text(sequences.source("uutils-after"))

    harness = SCRATCH / "transform"
    src = harness / "src"
    src.mkdir(parents=True, exist_ok=True)
    for name in ("Cargo.toml", "Cargo.lock"):
        shutil.copy2(ROOT / name, harness / name)
    for version in ("before", "after"):
        (src / (version + ".rs")).write_text(sequences.uutils(sequences.source("uutils-" + version)))
    (src / "main.rs").write_text("""
mod before { include!("before.rs"); }
mod after { include!("after.rs"); }
fn main() {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let refs = args.iter().map(String::as_str).collect::<Vec<_>>();
    println!("before={:?} after={:?}", before::transform(&refs), after::transform(&refs));
}
""")
    subprocess.run(["cargo", "build", *flags, "--manifest-path", str(harness / "Cargo.toml")],
                   env=env, check=True)
    fixtures = SCRATCH / "fixtures"
    fixtures.mkdir(exist_ok=True)
    for name in ("a", "x", "3", "a3", "file.txt", "-n=3"):
        (fixtures / name).write_text(f"FILE {name}\nsecond\n")
    transform = SCRATCH / "target/debug/circuit-sequences"
    for case in CASES:
        tokens = ["-t", *case]
        print(json.dumps({"input": tokens, "transform": subprocess.check_output(
            [transform, *tokens], text=True).strip()}, ensure_ascii=False))
        for label, binary in (("gnu", args.gnu_pr), ("before", SCRATCH / "pr-before"),
                              ("after", SCRATCH / "pr-after")):
            result = subprocess.run([binary, *tokens], cwd=fixtures, input="STDIN\n",
                                    text=True, capture_output=True, env=dict(os.environ, LC_ALL="C"))
            print(json.dumps({"cli": label, "exit": result.returncode, "stdout": result.stdout,
                              "stderr": result.stderr}, ensure_ascii=False))


if __name__ == "__main__":
    main()
