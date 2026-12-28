"""Reproduce the matrix, including redundant edits, original errors and open comparisons."""

import gzip
import json
import sys

from mir import CASES, ROOT, PILOT
from product import Observer, procedure, product

sys.path.insert(0, str(PILOT))
from check import Diagram
from pack import forms


def load_models(key):
    model = json.loads((PILOT / "models" / key / "model.json").read_text())
    faults = json.loads((PILOT / "faults.json").read_text())[key]
    variants = dict(forms(model, faults))
    # The two frozen broadening recipes from diagram-check/stress.py.
    from copy import deepcopy

    loose = deepcopy(variants["omit"])
    field = faults["omit"][0]
    loose["phases"][field] = f"({model['phases'][field]}) | ({loose['phases'][field]})"
    any_order = dict(
        model, phases={}, diagram="(" + " | ".join(model["actions"]) + ")*"
    )
    return dict(variants, loose=loose, any_order=any_order)


def graph(data):
    machine = Diagram(data)
    return Observer(machine.edges, machine.alphabet)


def check(model, bodies, ref=None):
    candidate = graph(model)
    extra = [] if ref is None else [ref]
    states = 0
    disproved = []
    for body, observer in bodies:
        word, explored = product(candidate, [observer, *extra])
        states += explored
        if word is not None:
            assert candidate.replay(word) is None
            assert all(x.replay(word) is not None for x in [observer, *extra])
            local = [x for x in word if x in observer.alphabet]
            disproved.append(
                dict(
                    name=body["name"],
                    entry=body["line"],
                    word=word,
                    local=local,
                    mismatch=observer.replay(local),
                )
            )
    return dict(
        visited=states,
        witnesses=sorted(disproved, key=lambda w: (len(w["word"]), w["word"])),
    )


def run(key, trace, rules=None):
    pack = json.loads((ROOT / "machines" / (key + ".json")).read_text())
    if rules:
        from refine import expand

        pack["bodies"] = [
            expand(b, rules[b["name"]]) if b["name"] in rules else b
            for b in pack["bodies"]
        ]
    info = CASES[key]
    if (pack["sha"], pack["file"]) != (info["head"], info["file"]):
        raise ValueError("Wrong revision or source")
    models = load_models(key)
    ref = graph(models["original"])
    blocks = [(r, procedure(r, ref.alphabet)) for r in pack["bodies"]]
    if set.union(*(set(m.alphabet) for _, m in blocks)) != ref.alphabet:
        raise ValueError("Incomplete machine alphabet")
    hits = trace["hits"]
    paths = {tuple(x for x in raw if x in ref.alphabet) for raw in hits.values()}
    for word in paths:
        assert ref.replay(word) is None and all(
            m.replay(word) is None for _, m in blocks
        )
    results = {}
    for name, model in models.items():
        candidate = graph(model)
        assert candidate.alphabet == ref.alphabet
        extra, _ = product(candidate, [ref])
        missing, _ = product(ref, [candidate])
        r = check(model, blocks)
        if name in ("loose", "any_order"):
            assert missing is None
            assert all(candidate.replay(p) is None for p in paths)
            delta = check(model, blocks, ref)
            r.update(new=delta["witnesses"], delta_states=delta["visited"])
        r.update(adds=extra, loses=missing)
        results[name] = r
    return dict(
        tests=trace["tests"], observed=len(hits), distinct=len(paths), checks=results
    )


def study():
    traces = json.loads(gzip.decompress((PILOT / "paths.json.gz").read_bytes()))
    out = {}
    for case in CASES:
        row = out[case] = run(case, traces[case])
        for k, c in row["checks"].items():
            if k in ("original", "loose", "any_order"):
                print(
                    case,
                    k,
                    "added",
                    c["adds"] is not None,
                    "code",
                    [(w["name"], w["word"][:18]) for w in c["witnesses"]][:2],
                    "new",
                    len(c.get("new", [])),
                    "states",
                    c["visited"],
                )
    return out


if __name__ == "__main__":
    archive = ROOT / "report.json"
    if not __debug__:
        sys.exit("Run with Python assertions enabled")
    scores = study()
    status = json.loads((ROOT / "pdr.json").read_text())
    predicted = {
        k: {
            n: ("violated" if r["witnesses"] else "safe")
            for n, r in v["checks"].items()
        }
        for k, v in scores.items()
    }
    if status != predicted:
        sys.exit("PDR disagreement")
    if "--save" in sys.argv:
        archive.write_text(json.dumps(scores, indent=2) + "\n")
    elif scores != json.loads(archive.read_text()):
        sys.exit("Replay mismatch")
