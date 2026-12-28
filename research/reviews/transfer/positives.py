"""Replay observed complete invocations. Unsupported alignments stay in the denominator."""

from collections import defaultdict, Counter
from pathlib import Path
import argparse
import json
import re
import gzip

from ingest import read, revisions
from monitor import prepare, transition
from frames import frames as inspect_frames
from projection import check, stream


def divide(case):
    roots = {m["id"] for m in case["events"] if m["kind"] == "entry"}
    words = Counter()
    for name, trace in case["traces"].items():
        if name in case["incomplete"]:
            continue
        stack = []
        for e in trace:
            if e in roots:
                stack.append([e])
            elif e < 0:
                invocation = stack.pop()
                if invocation[0] != -e:
                    raise ValueError("Return without matching entry")
                words[tuple(invocation)] += 1
            elif stack:
                stack[-1].append(e)
        if stack:
            raise ValueError("Missing return")
    return words


def align(work, k, case, seconds):
    bodies = [prepare(b) for b in read(work, k, marked=True)]
    roots = {a["id"] for a in case["events"] if a["kind"] == "entry"}
    machines = defaultdict(list)
    for j, b in enumerate(bodies):
        visible = {}
        for p, node in b["blocks"].items():
            term = node["lines"][-1]
            marker = re.search(r" = __circuit_hit_(\d+)\(\) -> ", term)
            if not marker:
                marker = re.search(
                    r' = Arguments::[^ ]+\(const "CPR:(\d+)\\n"\) -> ', term
                )
            if marker:
                visible[j, p] = int(marker[1])
        for e in set(visible.values()) & roots:
            machines[e].append((j, visible))
    local = divide(case)
    nested = Counter()
    for name, seq in case["traces"].items():
        if name in case["incomplete"]:
            continue
        frames = []
        for at, e in enumerate(seq):
            if e in roots:
                frames.append(at)
            if e < 0:
                first = frames.pop()
                local_word = tuple(seq[first : at + 1])
                if any(token < 0 for token in local_word[:-1]):
                    nested[local_word] += 1
    global_labels = {
        site: ev
        for copies in machines.values()
        for _, packet in copies
        for site, ev in packet.items()
    }
    for j, b in enumerate(bodies):
        entry = {e for (fn, q), e in global_labels.items() if fn == j and e in roots}
        if len(entry) == 1:
            for q, node in b["blocks"].items():
                if node["lines"][-1] == "return;":
                    global_labels[j, q] = -next(iter(entry))

    def assess(words, linked):
        counts = Counter()
        costs = []
        times = []
        notes = []
        for word, mult in words.items():
            outcomes = []
            for j, visible in machines[word[0]]:
                a = (
                    check(bodies, j, global_labels, word, seconds=seconds)
                    if linked
                    else stream(
                        bodies[j],
                        {q: s for (_, q), s in visible.items()},
                        word,
                        opaque=True,
                        seconds=seconds,
                    )
                )
                if a.status == "open" and not linked:
                    naive = check(
                        bodies,
                        j,
                        visible,
                        word,
                        link=False,
                        semantic=False,
                        seconds=seconds,
                    )
                    if naive.status == "unknown":
                        counts["first_timeout"] += mult
                    elif naive.route:
                        if (
                            transition(
                                bodies[j], [p for _, p in naive.route], True, True
                            )[0]
                            == "switch"
                        ):
                            counts["first_bad"] += mult
                            counts["distinct_bad"] += 1
                times.append(a.milliseconds)
                costs.append((a.states, a.milliseconds))
                outcomes.append(a.status)
                if a.status == "open":
                    break
            if "open" in outcomes:
                result = "open"
            elif not outcomes:
                result = "unbound"
            elif "unknown" in outcomes:
                result = "unknown"
            else:
                structural = [
                    check(
                        bodies,
                        j,
                        global_labels if linked else v,
                        word,
                        link=linked,
                        semantic=False,
                        seconds=seconds,
                    )
                    for j, v in machines[word[0]]
                ]
                if any(t.status == "open" for t in structural):
                    result = "semantic"
                elif any(t.status == "unknown" for t in structural):
                    result = "unknown"
                else:
                    result = "control"
            counts[result] += mult
            counts["distinct_" + result] += 1
            if result != "open":
                notes.append(
                    dict(status=result, count=mult, length=len(word), prefix=word[:1])
                )
        print(
            k,
            len(words),
            sum(words.values()),
            dict(counts),
            max(costs, default=None),
            flush=True,
        )
        return dict(
            elapsed=sum(times),
            all=sum(words.values()),
            distinct=len(words),
            functions=len({w[0] for w in words}),
            sites=len({x for w in words for x in w}),
            counts=dict(counts),
            issues=notes,
            peak_states=max((s for s, t in costs), default=0),
            longest=max(map(len, words), default=0),
        )

    return dict(
        local=assess(local, False),
        nested=assess(nested, True),
        frames=inspect_frames(case, bodies, machines, seconds),
    )


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("work", type=Path)
    cli.add_argument("cases", nargs="*")
    cli.add_argument("--seconds", type=float)
    args = cli.parse_args()
    keys = args.cases or list(revisions())
    bundle = args.work / "observed.json.gz"
    if not bundle.exists():
        bundle = Path("observations/observed.json.gz")
    observations = json.loads(gzip.decompress(bundle.read_bytes()))
    report = {}
    for k in keys:
        r = observations[k]
        report[k] = align(args.work, k, r, args.seconds)
    (args.work / "positives.json").write_text(json.dumps(report, indent=2))
