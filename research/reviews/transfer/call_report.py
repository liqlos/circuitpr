"""Summarize independent replays without letting one acceptance mask a lost invocation."""

from collections import Counter
import json
from pathlib import Path
import sys

from ingest import revisions


def build(work):
    def load(name):
        return json.loads((work / (name + ".json")).read_text())

    legacy = load("legacy")
    static = load("instances")
    summarized = load("summarized")
    full = load("all-calls")
    cold = load("calls-1s")
    mutations = load("mutations")
    rows = {}
    for k, (repo, sha) in revisions().items():
        stats = {}
        for name, data in [
            ("original", legacy),
            ("instances", static),
            ("summarized", summarized),
            ("cold", cold),
            ("automatic", full),
        ]:
            nested = data[k]["nested"]
            stats[name] = dict(
                total=nested["all"],
                distinct=nested["distinct"],
                counts=nested["counts"],
            )
            if (nested["all"], nested["distinct"]) != (
                legacy[k]["nested"]["all"],
                legacy[k]["nested"]["distinct"],
            ):
                raise ValueError("Different inputs")
        current = full[k]
        changed = [c for c in mutations[k] if c["kind"] != "original"]
        rows[k] = dict(
            head=repo,
            revision=sha,
            tests=stats,
            entries=current["local"]["functions"],
            local=current["local"]["counts"],
            most_events=current["nested"]["longest"],
            peak_states=current["nested"]["peak_states"],
            engines=current["engines"],
            seconds_replay_unique=round(current["nested"]["elapsed"] / 1000, 4),
            edges=Counter(e["kind"] for e in current["bindings"]),
            mutation_outcomes=Counter(s["kind"] + "/" + s["status"] for s in changed),
            unexcluded_edits=[s for s in changed if s["status"] != "excluded"],
            input_controls=sum(r["kind"] == "original" for r in mutations[k]),
        )
    return rows


if __name__ == "__main__":
    result = build(Path(sys.argv[1]))
    for label in ("original", "instances", "summarized", "cold", "automatic"):
        total = Counter()
        for rec in result.values():
            total.update(rec["tests"][label]["counts"])
        print(label, dict(total))
    print("controls", sum(x["input_controls"] for x in result.values()))
    print(
        "costs",
        [
            (k, r["seconds_replay_unique"], r["engines"])
            for k, r in result.items()
            if r["most_events"]
        ],
    )
    print("edges", sum((Counter(rec["edges"]) for rec in result.values()), Counter()))
    (Path(sys.argv[1]) / "call-evidence.json").write_text(
        json.dumps(result, indent=2) + "\n"
    )
