"""Finite resource-lifecycle model for the SD/MMC allocation-chain experiment."""
from dataclasses import dataclass
from itertools import product
import json


@dataclass
class State:
    root: int | None
    links: dict[int, int | None]
    count: int | None

    def reachable(self):
        seen = set()
        current = self.root
        while current is not None:
            if current in seen or current not in self.links:
                raise AssertionError("A live reference reaches a free or cyclic cluster")
            seen.add(current)
            current = self.links[current]
        return seen

    def check(self, capacity):
        assert self.reachable() <= self.links.keys()
        assert self.count is None or self.count == capacity - len(self.links)


def run(length, operation, strategy, fail_at=None, count_known=True):
    capacity = 6
    links = {i: i + 1 if i < length else None for i in range(1, length + 1)}
    state = State(1, links, capacity - length if count_known else None)
    saved_tail = list(range(2, length + 1))
    trace = []
    actions = []
    if operation == "delete":
        if strategy == "free-first":
            actions.append(("free", 1))
        actions.append(("unlink", None))
        if strategy == "fixed":
            actions.extend(("free", i) for i in range(1, length + 1))
    else:
        actions.append(("cut", 1))
        if strategy == "fixed":
            actions.append(("length", 0))
        actions.extend(("free", i) for i in saved_tail)
        if strategy == "base":
            actions.append(("length", 0))
    for index, (action, value) in enumerate(actions):
        if index == fail_at:
            break
        if action == "unlink":
            state.root = None
        elif action == "cut":
            state.links[value] = None
        elif action == "free":
            del state.links[value]
            # The old truncation loop did not count its final freed cluster.
            counted = not (strategy == "base" and operation == "truncate" and value == length)
            if state.count is not None and counted:
                state.count += 1
        state.reachable()
        trace.append(action)
    return state, trace


def main():
    checked = 0
    stale_counts = []
    orphans = []
    for length, operation, known in product(range(1, 5), ("delete", "truncate"), (False, True)):
        expected_live = 0 if operation == "delete" else 1
        final, trace = run(length, operation, "fixed", count_known=known)
        final.check(6)
        assert len(final.links) == len(final.reachable()) == expected_live
        for failure in range(len(trace)):
            partial, _ = run(length, operation, "fixed", fail_at=failure, count_known=known)
            partial.check(6)
            if len(partial.links) > len(partial.reachable()):
                orphans.append([length, operation, failure])
            checked += 1
        baseline, _ = run(length, operation, "base", count_known=known)
        if known and baseline.count != 6 - len(baseline.links):
            stale_counts.append([length, operation])
    try:
        run(2, "delete", "free-first", fail_at=1)
    except AssertionError:
        rejects_free_first = True
    else:
        raise AssertionError("The invariant failed to detect a live reference to a free cluster")
    print(json.dumps({
        "rejects_free_before_unlink": rejects_free_first,
        "scope": "Abstract allocation chain of length 1–4, six clusters, failure before each modeled action",
        "failure_prefixes_checked": checked,
        "baseline_stale_counts": stale_counts,
        "fixed_partial_orphans": len(orphans),
        "first_partial_orphan": orphans[0] if orphans else None,
        "limits": "No sector atomicity, cache, directory length consistency, power loss or real device modeled",
    }, indent=2))


if __name__ == "__main__":
    main()
