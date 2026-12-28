"""Explain observed counterexamples with upstream source and a runnable test filter."""

import argparse
import gzip
import json
from pathlib import Path
import shlex

from check import Diagram
from pack import forms

ROOT = Path(__file__).resolve().parent


def explain(case, info, selection, traces, revision):
    folder = ROOT / "models" / case
    diagram = json.loads((folder / "model.json").read_text())
    anchored = {e["id"]: e for e in json.loads((folder / "events.json").read_text())}
    if revision:
        candidate = json.loads(revision.read_text())
    else:
        faults = json.loads((ROOT / "faults.json").read_text())[case]
        candidate = dict(forms(diagram, faults))[selection]
    reference = Diagram(diagram)
    alternative = Diagram(candidate)
    if not reference.alphabet.issubset(anchored):
        raise ValueError("The reference has missing source anchors")
    if alternative.alphabet != reference.alphabet:
        raise ValueError(
            "Observation boundary changed. Reconcile the two vocabularies before comparison."
        )
    root = info["url"].split("/pull/")[0] + "/blob/" + info["head"] + "/" + info["file"]
    accepted = 0
    problems = []
    for name, raw in traces["hits"].items():
        visible = [t for t in raw if t in reference.alphabet]
        if not visible or reference.mismatch(visible):
            continue
        accepted += 1
        error = alternative.mismatch(visible)
        if error:
            problems.append((len(visible), name, visible, error))
    print(f"{info['url']} at {info['head'][:12]}")
    print(f"{len(problems)} new mismatches on {accepted} observed tests accepted by the reference")
    if not problems:
        print("OPEN. No distinguishing execution in this suite.")
        return
    _, test, trace, error = min(problems)
    print("REJECTED on", test)
    print(
        "Run in the instrumented checkout:",
        shlex.join(
            [
                "cargo",
                "test",
                *(info["suite"][:-1] if "--lib" in info["suite"] else info["suite"]),
                test,
                "--",
                "--exact",
                "--show-output",
                "--test-threads=1",
            ]
        ),
    )

    def describe(step):
        if step == "end":
            return "end of observation"
        site = anchored[step]
        return f"{step} · {diagram['actions'][str(step)]} · {root}#L{site['line']}"

    index = error["index"]
    print("Prefix:", *trace[:index][-6:])
    print("Observed:", describe(error["observed"]))
    print("Allowed next:")
    for event in error["expected"]:
        print(" ", describe(event))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    meta = json.loads((ROOT / "cases.json").read_text())
    parser.add_argument("case", choices=sorted(meta))
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument(
        "--variant", choices=["original", "omit", "swap", "condition", "caption", "rename"]
    )
    group.add_argument("--model", type=Path)
    args = parser.parse_args()
    data = json.loads(gzip.decompress((ROOT / "paths.json.gz").read_bytes()))
    explain(args.case, meta[args.case], args.variant, data[args.case], args.model)
