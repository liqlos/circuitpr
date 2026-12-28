"""Randomize code and captions at the same source site for independent reading."""

import json
import random
from pathlib import Path
import sys

STUDY = Path(__file__).resolve().parent


def prepare(dest):
    faults = json.loads((STUDY / "faults.json").read_text())
    seed = random.Random(20261228)
    labels = [True, True, False, False, False]
    seed.shuffle(labels)
    keys = {}
    for j in range(2):
        packets = []
        for (case, row), role in zip(faults.items(), labels):
            model = json.loads((STUDY / "models" / case / "model.json").read_text())
            event, wrong = row["caption"]
            correct = model["actions"][event]
            payload = (dest / case / "packet.txt").read_text().split("Statement entry probes")[0]
            site = next(
                e
                for e in json.loads((STUDY / "models" / case / "events.json").read_text())
                if e["id"] == int(event)
            )
            label = wrong if role ^ bool(j) else correct
            packets.append(
                dict(code=payload, site=site["line"], statement=site["text"], claim=label)
            )
        seed.shuffle(packets)
        (dest / f"audit{j}.json").write_text(json.dumps(packets, indent=2))
        keys[j] = [p["claim"] for p in packets]
    # A fresh reader never sees the opposite caption for a case.
    assert not set(keys[0]).intersection(keys[1])


if __name__ == "__main__":
    prepare(Path(sys.argv[1]))
