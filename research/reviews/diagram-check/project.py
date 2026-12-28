"""Measure how changed-line focus and collapsing phases affect detectability."""

import argparse
from collections import Counter
import gzip
import json
from pathlib import Path
import re
import subprocess

from check import Diagram
from pack import forms

ROOT = Path(__file__).resolve().parent


def make_masks(snapshots):
    masks = {}
    for key, item in json.loads((ROOT / "cases.json").read_text()).items():
        git = snapshots / key / "git"
        diff = subprocess.check_output(
            ["git", "-C", git, "diff", "-U0", item["base"], item["head"], "--", item["file"]],
            text=True,
        )
        changed = set()
        for line, count in re.findall(r"(?m)^@@ -[0-9,]+ \+(\d+)(?:,(\d+))? @@", diff):
            changed.update(range(int(line), int(line) + int(count or 1)))
        masks[key] = sorted(changed)
    (ROOT / "lines.json").write_text(json.dumps(masks, indent=2) + "\n")


def project(model, visible):
    # Hide probes by making them silent on both the model and implementation side.
    machine = Diagram(model)
    dropped = machine.alphabet - visible
    for edges in machine.edges.values():
        for event in dropped.intersection(edges):
            edges[None].update(edges.pop(event))
    machine.alphabet -= dropped
    return machine


def score(corpus):
    faults = json.loads((ROOT / "faults.json").read_text())
    edits = json.loads((ROOT / "lines.json").read_text())
    for key, data in corpus.items():
        events = json.loads((ROOT / "models" / key / "events.json").read_text())
        original = json.loads((ROOT / "models" / key / "model.json").read_text())
        # Same filtering policy in every project. This proxy can include pure calls.
        small = {
            e["id"]
            for e in events
            if re.match(r"^(?:return\b|[\w.]+\s*(?:[+\-]?=|\())", e["text"].strip())
        }
        modes = dict(
            full=set(map(int, original["actions"])),
            calls_and_assignments=small,
            patch={e["id"] for e in events if e["line"] in edits[key]},
        )
        result = {}
        for mode, visible in modes.items():
            machines = {k: project(m, visible) for k, m in forms(original, faults[key])}
            baseline = machines.pop("original")
            scores = Counter()
            for path in data["hits"].values():
                observed = [i for i in path if i in baseline.alphabet]
                if not observed or baseline.mismatch(observed):
                    continue
                scores["checked"] += 1
                for k, m in machines.items():
                    if m.mismatch(observed):
                        scores[k] += 1
            result[mode] = dict(
                sites=sorted(baseline.alphabet),
                tests=scores["checked"],
                new={k: scores[k] for k in machines},
            )
        yield key, result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--snapshots", type=Path)
    args = parser.parse_args()
    if args.snapshots:
        make_masks(args.snapshots)
    results = dict(score(json.loads(gzip.decompress((ROOT / "paths.json.gz").read_bytes()))))
    for mode in ("full", "calls_and_assignments", "patch"):
        total = 0
        for key, record in results.items():
            row = record[mode]
            print(
                mode,
                key,
                len(row["sites"]),
                row["tests"],
                *[row["new"][k] for k in ("omit", "swap", "condition")],
            )
            total += sum(n > 0 for n in row["new"].values())
        print("Distinguished", total)
    report = ROOT / "projection.json"
    if args.snapshots:
        report.write_text(json.dumps(results, indent=2) + "\n")
    elif json.loads(report.read_text()) != results:
        raise SystemExit("Projection study differs")
