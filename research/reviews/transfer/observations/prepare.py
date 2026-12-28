"""Instrument source functions touched by the pinned PR, using the syn probe."""

import argparse
import collections
import json
from pathlib import Path
import re
import subprocess

HERE = Path(__file__).resolve().parent


def prepare(inputs, output, probe, key):
    original = inputs / key
    bodies = json.loads((inputs / (key + ".json")).read_text())
    selected = collections.defaultdict(set)
    for body in bodies:
        if not body["changed"]:
            continue
        name = body["name"].split("::")[-1]
        if not name.isidentifier():
            continue
        spans = [
            b["span"].split(":")[0]
            for b in body["blocks"].values()
            if b["lines"][-1] == "return;"
        ]
        spans = [
            p for p in spans if p and not p.startswith("/") and (original / p).is_file()
        ]
        if spans:
            selected[collections.Counter(spans).most_common(1)[0][0]].add(name)
    dest = output / key
    dest.mkdir(parents=True, exist_ok=True)
    events = []
    files = []
    for file, names in sorted(selected.items()):
        temporary = dest / "scratch"
        temporary.mkdir(exist_ok=True)
        generated = temporary / "source.rs"
        inventory = temporary / "inventory.json"
        subprocess.run(
            [
                str(probe),
                str(original / file),
                str(generated),
                str(inventory),
                "--arms",
                *sorted(names),
            ],
            check=True,
        )
        local = json.loads(inventory.read_text())
        source = generated.read_text()
        offset = len(events)
        source = re.sub(
            r"__circuit_(hit|exit)_(\d+)",
            lambda m: "__circuit_" + m[1] + "_" + str(offset + int(m[2])),
            source,
        )
        source = re.sub(
            r'("CPR(?:_EXIT)?:\{\}",)(\d+)',
            lambda m: m[1] + str(offset + int(m[2])),
            source,
        )
        path = dest / "files" / file
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(source)
        files.append(file)
        for event in local:
            event.setdefault("kind", "statement")
            event.pop("text", None)
            event.update(id=offset + event["id"], file=file)
            events.append(event)
    (dest / "events.json").write_text(json.dumps(events, indent=2) + "\n")
    (dest / "files.json").write_text(json.dumps(files) + "\n")
    print(key, len(files), len(events), flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("inputs", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("probe", type=Path)
    parser.add_argument("keys", nargs="+")
    args = parser.parse_args()
    for key in args.keys:
        prepare(args.inputs.resolve(), args.output.resolve(), args.probe.resolve(), key)
