"""Recalculate counts against the frozen assignments. The labels are human-readable judgments."""
from collections import Counter
import json
from pathlib import Path
from zipfile import ZipFile

HERE = Path(__file__).parent


def assignment(slot):
    if isinstance(slot, dict):
        return slot["case"], slot["version"], slot["view"], slot["observations"]
    case, version, view, *obs = slot
    if isinstance(view, int):
        view = ["rust", "flow"][view]
    return case, ["review", "fixed"][version], view, obs[0] if obs else None


def inspect(series, filename, archive):
    key = json.loads(archive.read(f"{series}/key.json"))
    pending = {(name, i): assignment(slot) for name, items in key.items() for i, slot in enumerate(items, 1)}
    data = json.loads((HERE / filename).read_text())
    groups = {}
    for r in data:
        name = "set-" + r["session"] if series == "packets" else r["session"]
        actual = r["case"], r["version"], r["view"], r.get("observations")
        assert actual == pending.pop((name, r["task"])), (name, actual)
        group = groups.setdefault(actual[1:], Counter())
        group[r["classification"]] += 1
    assert not pending
    print(series, len(data))
    for group, counts in sorted(groups.items()):
        print(" ", *group, "n =", counts.total(), dict(counts))


if __name__ == "__main__":
    with ZipFile(HERE / "review-inputs.zip") as z:
        inspect("packets", "reviews.json", z)
        inspect("holdout", "holdout-reviews.json", z)
        inspect("retest", "retest-reviews.json", z)
