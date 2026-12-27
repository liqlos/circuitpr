#!/usr/bin/env python3
"""Run the exact Iced redraw branches with a minimal observable shell."""
import argparse
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import textwrap

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
CACHE = ROOT / ".tools/pr-lab/browser"
REVISIONS = {
    "review": ("7979125ed793918dd4a0e5a1ddec8d17bffbd5bf",
               "15dfced8538fca5d8ed39ecb5bb4d4c7f17ecb6f1b0a71badf92b061701b5596"),
    "fixed": ("f62529747570144eb3e4822dde514d46a65b86ee",
              "f26303badc03635338e5b0db23303ca92f2dae0567621332456e350a6e7f57b9"),
}


def verify_source(label, fetch):
    revision, digest = REVISIONS[label]
    source = CACHE / (revision + ".rs")
    if fetch or not source.exists():
        CACHE.mkdir(parents=True, exist_ok=True)
        data = subprocess.check_output([
            "gh", "api",
            f"repos/iced-rs/iced/contents/widget/src/text_input.rs?ref={revision}",
            "-H", "Accept: application/vnd.github.raw+json",
        ])
        if hashlib.sha256(data).hexdigest() != digest:
            raise ValueError("Unexpected upstream source digest")
        source.write_bytes(data)
    data = source.read_bytes()
    if hashlib.sha256(data).hexdigest() != digest:
        raise ValueError("Unexpected cached source digest")
    src = data.decode()
    event = src.index("Event::Window(window::Event::RedrawRequested(now))")
    start = src.index("                if let Some(focus) = &mut state.is_focused {", event)
    end = src.index("\n            }\n            _ => {}", start)
    branch = textwrap.indent(textwrap.dedent(src[start:end]), "        ")
    snapshot = (
        "impl TextInput {\n"
        "    pub fn redraw(&self, state: &mut State, layout: (), shell: &mut Shell, now: &Instant) {\n"
        + branch + "\n    }\n}\n"
    )
    if snapshot != (HERE / (label + ".rs")).read_text():
        raise ValueError(f"{label} snapshot differs from the pinned upstream branch")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--verify-source", action="store_true",
                        help="verify snapshots against cached or downloaded upstream sources")
    parser.add_argument("--fetch", action="store_true", help="refresh and verify upstream sources with gh")
    args = parser.parse_args()
    if args.verify_source or args.fetch:
        for label in REVISIONS:
            verify_source(label, args.fetch)
    rustup = shutil.which("rustup")
    rustc = subprocess.check_output([rustup, "which", "rustc"], text=True).strip() if rustup else shutil.which("rustc")
    if not rustc:
        raise RuntimeError("rustc is required")
    CACHE.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=CACHE) as tmp:
        env = {"PATH": "/usr/bin:/bin:/opt/homebrew/bin", "HOME": tmp, "LC_ALL": "C"}
        binary = str(Path(tmp) / "probe")
        subprocess.run([rustc, "--edition=2024", str(HERE / "main.rs"), "-o", binary],
                       check=True, env=env, cwd=tmp)
        result = subprocess.check_output([binary], env=env, cwd=tmp, text=True)
    expected = (HERE / "results.tsv").read_text()
    if result != expected:
        raise ValueError("Observed output differs from results.tsv:\n" + result)
    print(result, end="")


if __name__ == "__main__":
    main()
