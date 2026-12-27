#!/usr/bin/env python3
"""Reproduce the inline resize regression using upstream ratatui source."""
import argparse
import os
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[3]
BASE = "cfe06d47bf49ee8af1d84a7294d7c974c18feb86"
FIX = "b599254609911b51b5a187f0600968c229c613bb"
NAME = "resize_inline_preserves_backend_cursor_across_repeated_resizes"
MARKER = "    // This tests for the case where the new width"
FILE = "ratatui-core/src/terminal/resize.rs"


def run(args, **kwargs):
    return subprocess.run(args, check=True, **kwargs)


def unpack(repo, sha, dest):
    dest.mkdir()
    archive = subprocess.Popen(["git", "-C", str(repo), "archive", sha], stdout=subprocess.PIPE)
    try:
        run(["tar", "-xf", "-", "-C", str(dest)], stdin=archive.stdout)
    finally:
        archive.stdout.close()
    if archive.wait() != 0:
        raise RuntimeError("git archive failed")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", type=Path, help="existing local clone of ratatui")
    parser.add_argument("--offline", action="store_true", help="use cached Cargo dependencies")
    args = parser.parse_args()
    cache = ROOT / ".tools/pr-lab/viewport"
    cache.mkdir(parents=True, exist_ok=True)
    repo = args.repo.resolve() if args.repo else cache / "repo"
    if not repo.exists():
        run(["gh", "repo", "clone", "ratatui/ratatui", str(repo), "--",
             "--filter=blob:none", "--no-checkout", "--depth=1"])
    for sha in (BASE, FIX):
        found = subprocess.run(["git", "-C", str(repo), "cat-file", "-e", sha + "^{commit}"],
                               stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        if found.returncode:
            run(["git", "-C", str(repo), "fetch", "--depth=1", "origin", sha])
    with tempfile.TemporaryDirectory(prefix="run-", dir=cache) as tmp:
        tmp = Path(tmp)
        old, fixed = tmp / "old", tmp / "fixed"
        unpack(repo, BASE, old)
        unpack(repo, FIX, fixed)
        source = (fixed / FILE).read_text()
        start = source.index("    #[test]\n    fn " + NAME + "()")
        end = source.index(MARKER, start)
        upstream_test = source[start:end]
        old_file = old / FILE
        original = old_file.read_text()
        if original.count(MARKER) != 1:
            raise RuntimeError("test insertion point changed")
        old_file.write_text(original.replace(MARKER, upstream_test + MARKER))

        # The upstream test stops at the first mismatch. This probe also
        # observes the second resize without changing the upstream assertion.
        setup = upstream_test[:upstream_test.index("        assert_eq!(")]
        probe = setup.replace(NAME, "probe_inline_viewport").replace("fn probe_inline_viewport() {", "fn probe_inline_viewport() {\n        extern crate std;") + """
        std::println!("first viewport={:?} cursor={:?}", terminal.viewport_area, terminal.backend().cursor_position());
        terminal.resize(Rect::new(0, 0, 10, 14)).unwrap();
        std::println!("second viewport={:?} cursor={:?}", terminal.viewport_area, terminal.backend().cursor_position());
    }

"""
        for label, project in (("old", old), ("fixed", fixed)):
            path = project / FILE
            contents = path.read_text()
            if contents.count(MARKER) != 1:
                raise RuntimeError("probe insertion point changed")
            path.write_text(contents.replace(MARKER, probe + MARKER))
            env = dict(os.environ, CARGO_TARGET_DIR=str(tmp / ("target-" + label)))
            cmd = ["cargo", "test", "--manifest-path", str(project / "Cargo.toml"),
                   "--locked", "-p", "ratatui-core", "--lib"]
            if args.offline:
                cmd.append("--offline")
            result = subprocess.run(cmd + [NAME, "--", "--nocapture"], env=env,
                                    text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
            log = cache / (label + "-test.log")
            log.write_text(result.stdout)
            if label == "old":
                if result.returncode != 101 or "y: 5" not in result.stdout or "y: 6" not in result.stdout:
                    raise RuntimeError(f"unexpected old result, see {log}")
            elif result.returncode or "1 passed" not in result.stdout:
                raise RuntimeError(f"unexpected fixed result, see {log}")
            probe_result = subprocess.run(cmd + ["probe_inline_viewport", "--", "--nocapture"],
                                          env=env, text=True, stdout=subprocess.PIPE,
                                          stderr=subprocess.STDOUT)
            (cache / (label + "-probe.log")).write_text(probe_result.stdout)
            if probe_result.returncode or "second viewport=" not in probe_result.stdout:
                raise RuntimeError(f"probe failed for {label}")
            print(label, "upstream test", "FAILED as expected" if label == "old" else "passed")
            for line in probe_result.stdout.splitlines():
                if "viewport=" in line:
                    print(line)


if __name__ == "__main__":
    main()
