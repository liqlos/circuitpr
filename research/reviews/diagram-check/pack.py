"""Prepare controlled variants without reading any execution traces."""

import copy
import hashlib
import json
from pathlib import Path
import re
import sys

from check import Diagram

ROOT = Path(__file__).parent


def forms(original, faults):
    yield "original", original
    control = copy.deepcopy(original)
    phase = next(iter(control["phases"]))
    new = "phase_" + phase
    assert new not in control["phases"]
    control["phases"][new] = control["phases"].pop(phase)
    for key, value in control["phases"].items():
        control["phases"][key] = re.sub(r"\b" + phase + r"\b", new, value)
    control["diagram"] = re.sub(r"\b" + phase + r"\b", new, control["diagram"])
    yield "rename", control
    for kind, fault in faults.items():
        model = copy.deepcopy(original)
        if kind == "caption":
            event, description = fault
            assert event in model["actions"]
            model["actions"][event] = description
        else:
            field, needle, new, description = fault
            assert model["phases"][field].count(needle) == 1, field
            model["phases"][field] = model["phases"][field].replace(needle, new)
        yield kind, model


def save(destination):
    destination.mkdir(exist_ok=True, parents=True)
    key = {}
    for case, mutations in json.loads((ROOT / "faults.json").read_text()).items():
        path = ROOT / "models" / case
        original = json.loads((path / "model.json").read_text())
        alphabet = {x["id"] for x in json.loads((path / "events.json").read_text())}
        for role, model in forms(original, mutations):
            assert Diagram(model).alphabet <= alphabet
            blob = json.dumps(model, sort_keys=True, ensure_ascii=False)
            ident = hashlib.sha256(blob.encode()).hexdigest()[:16]
            assert ident not in key
            key[ident] = [case, role]
            (destination / (ident + ".json")).write_text(blob)
    (destination.parent / "key.json").write_text(json.dumps(key, indent=2))
    print(len(key), "anonymous diagrams")


if __name__ == "__main__":
    save(Path(sys.argv[1]))
