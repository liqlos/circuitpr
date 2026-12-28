"""Collect serial Rust harness output. Keep empty test runs in the denominator."""

import argparse
import json
from pathlib import Path
import re

HERE = Path(__file__).resolve().parent


def read_log(path):
    raw = path.read_text(errors="replace")
    (result,) = re.findall(r"(?m)^test result: ok\. (\d+) passed; 0 failed; 0 ignored;", raw)
    # libtest captures each test's output, then prints named sections. Docker
    # multiplexing of live uncaptured stderr and stdout may reorder their lines.
    listing, output = raw.split("\nsuccesses:\n", 1)
    completed = re.findall(r"(?m)^test (.+?)(?: - should panic)? \.\.\. ok$", listing)
    tests = {name: [] for name in completed}
    groups = re.split(r"(?m)^---- (.+?) stdout ----$", output)
    if "CPR:" in groups[0] or len(completed) != len(tests):
        raise ValueError("Unattributed events or duplicate test")
    seen = set()
    for name, body in zip(groups[1::2], groups[2::2]):
        if name not in tests or name in seen:
            raise ValueError(f"Ambiguous test output: {name}")
        seen.add(name)
        tests[name] = list(map(int, re.findall(r"CPR:(\d+)", body)))
    if int(result) != len(tests):
        raise ValueError(f"Failed to isolate every test in {path}: {result} vs {len(tests)}")
    return tests


def capture(work):
    for case in json.loads((HERE / "cases.json").read_text()):
        d = work / case
        clean = read_log(d / "unedited.log")
        first = read_log(d / "capture.log")
        second = read_log(d / "recheck.log")
        if clean.keys() != first.keys() or first.keys() != second.keys() or any(clean.values()):
            raise ValueError(f"Test selection or instrumentation mismatch in {case}")
        events = {
            item["id"] for item in json.loads((HERE / "models" / case / "events.json").read_text())
        }
        if not {i for path in first.values() for i in path} <= events:
            raise ValueError("Unknown probe identifier")
        unstable = [key for key in first if first[key] != second[key]]
        stable = {key: seq for key, seq in first.items() if seq and key not in unstable}
        print(case, len(clean), len(stable), len(unstable))
        record = dict(tests=len(clean), unstable=unstable, hits=stable)
        (d / "stable.json").write_text(json.dumps(record))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("work", type=Path)
    capture(parser.parse_args().work)
