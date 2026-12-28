"""Follow-ups. Positive traces cannot rule out a permissive alternative."""

import gzip
import json
from pathlib import Path
import sys

from check import Diagram
from pack import forms

HERE = Path(__file__).resolve().parent


def stress(corpus):
    faults = json.loads((HERE / "faults.json").read_text())
    for name, record in corpus.items():
        model = json.loads((HERE / "models" / name / "model.json").read_text())
        original = Diagram(model)
        omitted = dict(forms(model, faults[name]))["omit"]
        # Preserve the original path and also permit the missing step.
        field = faults[name]["omit"][0]
        omitted["phases"][field] = f"({model['phases'][field]}) | ({omitted['phases'][field]})"
        # Remove every sequencing constraint while preserving the same observed sites.
        any_order = dict(model, phases={}, diagram="(" + " | ".join(model["actions"]) + ")*")
        checks = [Diagram(omitted), Diagram(any_order)]
        accepted = 0
        for raw in record["hits"].values():
            trace = [n for n in raw if n in original.alphabet]
            if trace and original.mismatch(trace) is None:
                accepted += 1
                assert all(candidate.mismatch(trace) is None for candidate in checks)
        print(name, accepted, "positive paths fit both weakened diagrams")


def read_claims(work):
    wrong = {f["caption"][1] for f in json.loads((HERE / "faults.json").read_text()).values()}
    originals = {}
    for case, f in json.loads((HERE / "faults.json").read_text()).items():
        model = json.loads((HERE / "models" / case / "model.json").read_text())
        originals[model["actions"][f["caption"][0]]] = case
        originals[f["caption"][1]] = case
    outcomes = []
    for key, readers in [(0, "LP"), (1, "MQ")]:
        packet = json.loads((work / f"audit{key}.json").read_text())
        for reader in readers:
            marks = json.loads((work / f"judge{reader}.json").read_text())
            assert len(packet) == len(marks) == 5
            for item, mark in zip(packet, marks):
                claim = item["claim"]
                outcomes.append(
                    dict(
                        case=originals[claim],
                        claim=claim,
                        planted=claim in wrong,
                        reader=reader,
                        **mark,
                    )
                )
    for planted in [True, False]:
        picked = [r for r in outcomes if r["planted"] == planted]
        print(
            "altered" if planted else "original",
            len(picked),
            "flags",
            sum(r["verdict"] == "contradicts" for r in picked),
        )
    (HERE / "readers.json").write_text(json.dumps(outcomes, indent=2) + "\n")


if __name__ == "__main__":
    stress(json.loads(gzip.decompress((HERE / "paths.json.gz").read_bytes())))
    if len(sys.argv) > 1:
        read_claims(Path(sys.argv[1]))
