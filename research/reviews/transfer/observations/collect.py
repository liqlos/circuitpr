"""Collect repeatable marker streams from named libtest output sections."""

import argparse
import gzip
import json
from pathlib import Path
import re


def read(path, counts=False):
    raw = path.read_text(errors="replace")
    (result,) = re.findall(
        r"(?m)^test result: ok\. (\d+) passed; 0 failed; \d+ ignored;", raw
    )
    listing, output = raw.split("\nsuccesses:\n", 1)
    names = re.findall(r"(?m)^test (.+?)(?: - should panic)? \.\.\. ok$", listing)
    if len(names) != int(result) or len(set(names)) != len(names):
        raise ValueError("Incomplete or duplicate test names")
    tests = {name: "" if counts else [] for name in names}
    groups = re.split(r"(?m)^---- (.+?) stdout ----$", output)
    if re.search(r"CPR(?:_EXIT)?:\d+", groups[0]):
        raise ValueError("Unattributed marker")
    seen = set()
    for name, body in zip(groups[1::2], groups[2::2]):
        if name not in tests or name in seen:
            raise ValueError("Ambiguous test output")
        seen.add(name)
        tests[name] = (
            body
            if counts
            else [
                (-1 if kind else 1) * int(number)
                for kind, number in re.findall(r"CPR(_EXIT)?:(\d+)", body)
            ]
        )
    return tests


def suites(d):
    suites = {"library": ("run.log", "repeat.log")}
    for path in sorted(d.glob("extra-*.log")):
        target = path.stem.removeprefix("extra-")
        suites[target] = (path.name, "repeat-extra-" + target + ".log")
    return suites


def collect(root, keys):
    result = {}
    for key in keys:
        d = root / key
        events = json.loads((d / "events.json").read_text())
        index = {e["id"]: e for e in events}
        stable = {}
        unstable = []
        counts = {}
        for suite, (a, b) in suites(d).items():
            first, second = read(d / a), read(d / b)
            if first.keys() != second.keys():
                raise ValueError("Different test selection")
            counts[suite] = len(first)
            for name, word in first.items():
                full = suite + "::" + name
                if word != second[name]:
                    unstable.append(full)
                elif word:
                    stable[full] = word
        total = sum(counts.values())
        if any(abs(e) not in index for word in stable.values() for e in word):
            raise ValueError("Unknown event")
        incomplete = []
        for name, word in stable.items():
            stack = []
            for token in word:
                event = index[abs(token)]
                if token > 0 and event["kind"] == "entry":
                    stack.append(token)
                elif token < 0:
                    if not stack or stack[-1] != -token:
                        break
                    stack.pop()
            else:
                if not stack:
                    continue
            incomplete.append(name)
        print(key, total, len(stable), len(unstable), len(incomplete))
        result[key] = dict(
            tests=total,
            suites=counts,
            unstable=unstable,
            incomplete=incomplete,
            events=events,
            traces=stable,
        )
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("root", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("keys", nargs="+")
    args = parser.parse_args()
    payload = json.dumps(collect(args.root, args.keys), separators=(",", ":")).encode()
    args.output.write_bytes(gzip.compress(payload, mtime=0))
