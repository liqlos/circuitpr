"""Combine the three transfer replay outputs without treating inconclusive cases as passes."""

import json
from collections import Counter
from pathlib import Path
import sys

from ingest import revisions


def combine(work, observations):
    prior = json.loads((work / "projections.json").read_text())
    graph = json.loads((work / "growth.json").read_text())
    runs = json.loads((observations / "positives.json").read_text())
    results = {}
    for k, (name, sha) in revisions().items():
        rows = prior[k]
        calls = Counter(
            (r["level"] + "/" + r["status"])
            for r in rows
            if r["level"].startswith(("matched-", "redirected-", "nested-"))
        )
        local = runs[k]["local"]
        matched = runs[k]["nested"]
        stats = dict(
            pr=name,
            local=local["counts"],
            events=local["longest"],
            functions=local["functions"],
            nested=matched["counts"],
            folded=runs[k]["frames"]["counts"],
            nested_size=matched["longest"],
            calls=dict(sorted(calls.items())),
        )
        for level in ("exact", "targets", "source", "effects"):
            subset = [r for r in rows if r["level"] == level]
            stats[level] = dict(
                candidates=len(subset),
                verdicts=dict(Counter(r["status"] for r in subset)),
                states=sum(r["states"] for r in subset),
                peak_states=max(r["states"] for r in subset),
                first_bad=sum(
                    r["first"] == "switch" and r["status"] == "open" for r in subset
                ),
            )
        stats["ambiguity"] = dict(
            words=len(graph[k]),
            silent_cycles=sum(s["alignments"] == "cycle" for s in graph[k]),
            maximum=max(
                (s["alignments"] for s in graph[k] if isinstance(s["alignments"], int)),
                default=0,
            ),
            untrimmed=sum(s["raw"] for s in graph[k]),
            trimmed=sum(s["trimmed"] for s in graph[k]),
        )
        results[k] = stats
    return results


if __name__ == "__main__":
    summary = combine(*map(Path, sys.argv[1:3]))
    print(json.dumps(summary, indent=2))
