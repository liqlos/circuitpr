"""Intern balanced observation packets, preserving scalar argument / result relations."""

from dataclasses import dataclass
from time import perf_counter

from projection import stream, Answer
from stack import bind


@dataclass(frozen=True)
class Call:
    proc: int
    packet: int


def pack(trace, entries):
    # Build a straight-line grammar: equal balanced subtrees share an ID.
    tree = {}
    packets = []
    path = []
    root = None
    for e in trace:
        if e in entries:
            if root:
                raise ValueError("Unexpected second root")
            path.append([e])
        elif e < 0:
            if not path or path[-1][0] != -e:
                raise ValueError("Unmatched continuation")
            word = tuple(path.pop())
            if word not in tree:
                tree[word] = len(packets)
                packets.append(word)
            item = Call(entries[-e], tree[word])
            if path:
                path[-1].append(item)
            else:
                root = item
        elif path:
            path[-1].append(e)
        else:
            raise ValueError("Event outside frame")
    if path or not root:
        raise ValueError("Incomplete observation")
    return packets, root


class Request(Exception):
    pass


class Summaries:
    def __init__(self, bodies, labels, packets, seconds):
        self.bodies = bodies
        self.labels = labels
        self.packets = packets
        self.rows = {}
        self.stop = perf_counter() + seconds if seconds is not None else None
        self.peak = self.states = self.dropped = self.widened = 0

    def invoke(self, token, term, env):
        actual = bind(self.bodies[token.proc], term, env)
        key = (token, tuple(sorted(actual.items())))
        if key not in self.rows:
            raise Request(key)
        return self.rows[key]

    def run(self, root):
        first = (root, ())
        pending = [first]
        while pending:
            query = pending[-1]
            ref, args = query
            tags = set()
            left = None if self.stop is None else self.stop - perf_counter()
            try:
                result = stream(
                    self.bodies[ref.proc],
                    self.labels[ref.proc],
                    self.packets[ref.packet],
                    seconds=left,
                    packet=(dict(args), tags, self.invoke),
                )
            except Request as missing:
                pending.append(missing.args[0])
                continue
            self.states += result.states
            self.peak = max(self.peak, result.peak)
            self.dropped += result.dropped
            self.widened += result.widened
            if result.status == "unknown":
                return "unknown"
            self.rows[query] = frozenset(tags)
            pending.pop()
        return "open" if self.rows[first] else "excluded"


def verify(bodies, root, markers, entries, trace, *, seconds=None):
    """Use this specialization only when instrumented direct calls are visible."""
    start = perf_counter()
    packed, outer = pack(trace, entries)
    if outer.proc != root:
        raise ValueError("Wrong root")
    left = seconds - (perf_counter() - start) if seconds is not None else None
    solver = Summaries(bodies, markers, packed, left)
    verdict = solver.run(outer)
    return Answer(
        verdict,
        solver.states,
        solver.peak,
        len(solver.rows),
        solver.dropped,
        solver.widened,
        round((perf_counter() - start) * 1000, 3),
    )
