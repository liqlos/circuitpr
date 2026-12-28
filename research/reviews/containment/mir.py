"""Read the normal edges of marked rustc MIR. Unknown terminators invalidate the import."""

from collections import Counter
import hashlib
import json
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parent
PILOT = ROOT.parent / "diagram-check"
CASES = json.loads((PILOT / "cases.json").read_text())
MARK = re.compile(r"= __circuit_hit_(\d+)\(\) ->")
BLOCK = re.compile(r"(?m)^    bb(\d+)( \(cleanup\))?: \{\n(.*?)^    \}$", re.S | re.M)


def normal(t):
    if t in ("return;", "unreachable;"):
        return []
    if re.fullmatch(r"goto -> bb\d+;", t):
        return [int(t[10:-1])]
    if t.startswith("switchInt(") and " -> [" in t and t.endswith("];"):
        dest = t.rsplit(" -> [", 1)[1][:-2].split(", ")
        if not all(re.fullmatch(r"(?:\d+|otherwise): bb\d+", v) for v in dest):
            raise ValueError(t)
        return sorted({int(v.split("bb")[-1]) for v in dest})
    if t.startswith("falseEdge -> [real: bb"):
        return [int(t.split("bb")[1].split(",")[0])]
    matched = re.fullmatch(
        r".+ -> \[(?:return|success|target): bb(\d+)(?:, unwind(?:: bb\d+| continue| unreachable| terminate\(\w+\)))?\];",
        t,
    )
    if matched:
        return [int(matched[1])]
    if re.fullmatch(
        r".+ -> (?:unwind (?:continue|unreachable|terminate\(\w+\))|\[unwind: bb\d+\]);",
        t,
    ):
        return []
    raise ValueError("Unknown MIR exit: " + t[:170])


def extract(text, inventory, source):
    seen = Counter()
    result = []
    for fn in re.finditer(r"(?ms)^fn ([^\n]+?)\n(.*?)^\}$", text):
        if not MARK.search(fn[2]):
            continue
        nodes = {}
        sites = []
        if len(BLOCK.findall(fn[2])) != len(
            re.findall("(?m)^    bb[0-9]+(?: \\(cleanup\\))?:", fn[2])
        ):
            raise ValueError("Unparsed MIR block")
        for bb, cleanup, body in BLOCK.findall(fn[2]):
            if cleanup:
                continue
            rows = [
                row.partition(" //")[0].strip()
                for row in body.splitlines()
                if row.strip() and not row.lstrip().startswith("//")
            ]
            term = rows[-1]
            if not term.endswith(";"):
                raise ValueError(term[:115])
            next_blocks = normal(term)
            action = None
            if hit := MARK.search(term):
                action = int(hit[1])
                seen[action] += 1
                record = inventory[action]
                name = fn[1].partition("(")[0].split("::")[-1]
                if name != record["function"] or not any(
                    re.search(re.escape(source) + ":" + str(record["line"]) + ":", line)
                    and MARK.search(line)
                    for line in body.splitlines()
                ):
                    raise ValueError(f"Unexpected binding {name} site {action}")
                sites.append(action)
            if int(bb) in nodes:
                raise ValueError("Duplicate block")
            nodes[int(bb)] = [action, next_blocks, term == "return;"]
        if 0 not in nodes or any(
            i not in nodes for _, targets, _ in nodes.values() for i in targets
        ):
            raise ValueError("Missing body or edge to unsupported target")
        if not sites:
            raise ValueError("Marker belongs only to a cleanup block")
        item = inventory[min(sites)]
        result.append(dict(name=item["function"], line=item["start"], nodes=nodes))
    if seen != Counter(inventory.keys()):
        raise ValueError(f"Incomplete coverage of static markers: {seen}")
    return sorted(result, key=lambda row: row["line"])


def archive(work, dest):
    dest.mkdir(exist_ok=True, parents=True)
    for key, case in CASES.items():
        case_dir = work / key
        inv = json.loads((PILOT / "models" / key / "events.json").read_text())
        index = {e["id"]: e for e in inv}
        dumps = [
            p for p in case_dir.glob("*.mir") if b"__circuit_hit_" in p.read_bytes()
        ]
        if not dumps:
            raise ValueError(f"Missing marked crate for {key}: {dumps}")
        raw = dumps[0].read_bytes()
        bodies = extract(raw.decode(), index, case["file"])
        if any(
            extract(p.read_text(), index, case["file"]) != bodies for p in dumps[1:]
        ):
            raise ValueError("Conflicting marked crate builds")
        packet = dict(sha=case["head"], file=case["file"], bodies=bodies)
        (dest / (key + ".json")).write_text(
            json.dumps(packet, sort_keys=True, separators=(",", ":")) + "\n"
        )
        print(
            key,
            len(bodies),
            sum(len(b["nodes"]) for b in bodies),
            len(index),
            hashlib.sha256(raw).hexdigest()[:10],
        )


if __name__ == "__main__":
    import sys

    archive(Path(sys.argv[1]), Path(sys.argv[2]))
