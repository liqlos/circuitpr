"""Change complete child invocations without using the replay target to pick bindings."""

from collections import Counter
import gzip
import json
from pathlib import Path
import sys

from ingest import revisions
from positives import divide, import_library
from projection import check
from packets import verify


def examples(case, entries):
    # Keep the shortest full example for each ordered caller/child pair.
    pairs = {}
    for name, trace in case["traces"].items():
        if name in case["incomplete"]:
            continue
        frames = []
        for i, e in enumerate(trace):
            if e in entries:
                if frames:
                    frames[-1][1].append((e, i))
                frames.append((i, []))
            if e < 0:
                start, sites = frames.pop()
                for c, site in sites:
                    key = (-e, c)
                    if key not in pairs or i - start + 1 < len(pairs[key][0]):
                        pairs[key] = (
                            tuple(trace[start : i + 1]),
                            site - start,
                            name,
                            start,
                        )
    for (parent, child), (packet, site, name, start) in pairs.items():
        yield parent, child, packet, site, name, start


def cases(case, entries):
    candidates = {}
    for e in divide(case):
        if e[0] not in candidates or len(e) < len(candidates[e[0]]):
            candidates[e[0]] = e
    for parent, child, packet, site, _, _ in examples(case, entries):
        depth = 0
        for i in range(site, len(packet)):
            e = packet[i]
            depth += int(e in entries) - int(e < 0)
            if depth == 0:
                break
        if packet[i] != -child:
            raise ValueError("Incomplete packet")
        yield parent, child, "original", packet
        yield parent, child, "delete", packet[:site] + packet[i + 1 :]
        for alt, payload in candidates.items():
            if alt == child:
                continue
            yield (
                parent,
                child,
                "replace",
                packet[:site] + payload + (-alt,) + packet[i + 1 :],
            )
        yield (
            parent,
            child,
            "extra",
            packet[:site] + packet[site : i + 1] + packet[site:],
        )
        if i + 2 < len(packet):
            yield (
                parent,
                child,
                "resume",
                packet[:site]
                + packet[site + 1 : i]
                + packet[i + 1 : -1]
                + (-child, packet[-1]),
            )


def controls(work, k, case):
    bodies, entries, owners, _ = import_library(work, k, case["events"])
    visible = {
        key: event
        for rows in owners.values()
        for j, labels in rows
        for key, event in labels.items()
    }
    for e, rows in owners.items():
        for j, _ in rows:
            for p, b in bodies[j]["blocks"].items():
                if b["lines"][-1] == "return;":
                    visible[j, p] = -e
    labels = {
        j: {p: value for (_, p), value in packet.items()}
        for ms in owners.values()
        for j, packet in ms
    }
    index = {evt: ms[0][0] for evt, ms in owners.items() if len(ms) == 1}
    balanced = entries == index.keys() and len(labels) == len(bodies)

    def run(j, word, kind):
        if balanced:
            if kind == "resume":
                return check(bodies, j, visible, word, seconds=1).status
            return verify(bodies, j, labels, index, word, seconds=1).status
        return check(bodies, j, visible, word, seconds=1).status

    totals = Counter()
    results = []
    for parent, child, kind, word in cases(case, entries):
        verdicts = [run(j, word, kind) for j, v in owners[parent]]
        if not verdicts:
            raise ValueError("Unresolved entry")
        result = (
            "open"
            if "open" in verdicts
            else "unknown"
            if "unknown" in verdicts
            else "excluded"
        )
        if kind == "original" and result != "open":
            raise AssertionError(f"Original no longer explained: {k} entry {parent}")
        totals[kind, result] += 1
        results.append(dict(parent=parent, child=child, kind=kind, status=result))
    print(k, dict(totals), flush=True)
    return results


if __name__ == "__main__":
    path = Path(sys.argv[1])
    obs = json.load(gzip.open("observations/observed.json.gz"))
    report = {k: controls(path, k, obs[k]) for k in revisions()}
    (path / "mutations.json").write_text(json.dumps(report, indent=2))
