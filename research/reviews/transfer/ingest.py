"""Read normal unoptimized MIR and bind monomorphic call sites to THIR definitions."""

import json
import re
import sys
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "containment"))
from mir import BLOCK, normal  # noqa: E402
from refine import summary  # noqa: E402

SPAN = r"(.+?):(\d+):(\d+): (\d+):(\d+)"
DEF = r"DefId\((\d+:\d+) ~ ([^\n]+?)\)"


def definitions(path):
    owners = defaultdict(set)
    calls = defaultdict(set)
    owner = None
    previous = None
    pending = False
    target = None
    with path.open() as stream:
        for line in stream:
            if line.startswith("DefId("):
                owner, name = re.match(DEF, line).groups()
                previous = None
                pending = False
            elif line.startswith("    stmts:") and previous:
                file, _, _, end, col = previous
                owners[file, end, col, name.split("::")[-1]].add(owner)
            elif line.startswith("            span: "):
                span = re.fullmatch(SPAN + r" \(#0\),", line.strip()[6:])
                previous = span.groups() if span else None
            elif line.startswith("            kind: "):
                pending = line.strip() == "kind: Call {"
                target = None
            elif pending and line.startswith("                ty: FnDef("):
                match = re.match(DEF, next(stream).strip())
                target = match[1] if match else None
            elif pending and line.startswith("                fn_span: "):
                at = line.strip()[9:].partition(" (#")[0]
                calls[owner, at].add(target)
                pending = False
    return {k: next(iter(v)) for k, v in owners.items() if len(v) == 1}, {
        k: next(iter(v)) for k, v in calls.items() if len(v) == 1
    }


def additions(diff):
    changed = set()
    for line in diff.splitlines():
        if line.endswith(".rs") and line[0].isalpha():
            file = line
            n = None
        elif line.startswith("@@ "):
            n = int(line.split("+", 1)[1].split(",")[0].split()[0])
        elif line.startswith("+") and n is not None:
            changed.add((file, n))
            n += 1
        elif line.startswith(" ") and n is not None:
            n += 1
    return changed


def read(work, k, *, marked=False):
    if marked:
        dump = work / k
        owners, calls = definitions(dump / "linked.thir")
        changes = set()
    else:
        dump = work / (k + "-out")
        owners, calls = definitions(dump / "thir")
        changes = additions((work / (k + ".diff")).read_text())
    bodies = []
    for f in re.finditer(
        r"(?ms)^fn ([^\n]+)\n(.*?)^\}$", (dump / "code.mir").read_text()
    ):
        if marked and "__circuit_hit_" not in f[2]:
            continue
        name = f[1].partition("(")[0]
        blocks = {}
        key = None
        touched = set()
        decl = dict(re.findall(r"let (?:mut )?(_\d+): (.*?); +//", f[2]))
        for bb, cleanup, body in BLOCK.findall(f[2]):
            if cleanup:
                continue
            rows = []
            for line in body.splitlines():
                code, _, note = line.partition(" //")
                if not code.strip():
                    continue
                rows.append(code.strip())
                at = note.strip().partition(" at ")[2]
                if s := re.fullmatch(SPAN, at):
                    file, start, col, end, endcol = s.groups()
                    if (file, int(start)) in changes:
                        touched.add(int(bb))
                    if code.strip() == "return;":
                        key = owners.get((file, end, endcol, name.split("::")[-1]))
            t = rows[-1]
            blocks[int(bb)] = dict(
                lines=rows,
                edges=[]
                if re.search(r" -> bb[0-9]+;", t) and not t.startswith("goto ")
                else normal(t),
                span=at,
            )
        if not blocks:
            continue
        bodies.append(
            dict(
                name=name,
                id=key,
                changed=sorted(touched),
                blocks=blocks,
                decl=decl,
                scalar_args=dict(
                    re.findall(
                        r"(_\d+): (bool|[iu](?:8|16|32|64|128|size))(?=, |$)",
                        f[1].partition("(")[2].partition(") -> ")[0],
                    )
                ),
                frozen=summary(f[2]),
            )
        )
    counts = defaultdict(list)
    for i, b in enumerate(bodies):
        counts[b["id"]].append(i)
    for i, b in enumerate(bodies):
        if b["id"] is None or counts[b["id"]] != [i]:
            continue
        for block in b["blocks"].values():
            target = calls.get((b["id"], block["span"]))
            if (
                target
                and len(counts[target]) == 1
                and " -> [return: " in block["lines"][-1]
            ):
                j = counts[target][0]
                if (
                    bodies[j]["name"].split("::")[-1]
                    in block["lines"][-1].split("(")[0]
                ):
                    block["callee"] = j
    print(
        k,
        len(bodies),
        sum(bool(b["changed"]) for b in bodies),
        sum(bool(b["id"]) for b in bodies),
        sum("callee" in v for b in bodies for v in b["blocks"].values()),
        flush=True,
    )
    return bodies


def revisions():
    return json.loads((HERE / "heads.json").read_text()) | json.loads(
        (HERE / "unseen.json").read_text()
    )


if __name__ == "__main__":
    root = Path(sys.argv[1])
    for k in revisions():
        (root / (k + ".json")).write_text(json.dumps(read(root, k)))
