"""Finite trace containment by reachable product of epsilon-closed automata."""

from collections import defaultdict, deque
from functools import cache


class Observer:
    def __init__(self, edges, alphabet, entry=0, exit=1):
        self.edges = edges
        self.alphabet = frozenset(alphabet)
        self.initial = self.close({entry})
        self.exit = exit
        self.advance = cache(self._advance)

    def close(self, states):
        todo = list(states)
        while todo:
            for dest in self.edges[todo.pop()].get(None, ()):
                if dest not in states:
                    states.add(dest)
                    todo.append(dest)
        return frozenset(states)

    def _advance(self, states, event):
        # Events of another procedure disappear under local projection.
        if event not in self.alphabet:
            return states
        return self.close({t for q in states for t in self.edges[q].get(event, ())})

    def replay(self, word):
        states = self.initial
        for i, label in enumerate(word):
            step = self.advance(states, label)
            if not step:
                return self.failure(states, i, label)
            states = step
        if self.exit not in states:
            return self.failure(states, len(word), "end")

    def failure(self, active, index, observed):
        allowed = sorted({t for q in active for t in self.edges[q] if t is not None})
        if self.exit in active:
            allowed.append("end")
        return dict(index=index, observed=observed, expected=allowed)


def procedure(body, vocabulary):
    # bb0 starts each fresh invocation. Only normal MIR returns can
    # complete an invocation and permit its next serial entry.
    edges = defaultdict(lambda: defaultdict(set))
    alphabet = set()
    start = -1
    edges[start][None].add(0)
    for key, (event, next_blocks, returns) in body["nodes"].items():
        source = int(key)
        if event not in vocabulary:
            event = None
        else:
            alphabet.add(event)
        edges[source][event].update(next_blocks)
        if returns:
            edges[source][None].add(start)
    return Observer(edges, alphabet, start, start)


def witness(parent, node):
    steps = []
    while parent[node] is not None:
        node, action = parent[node]
        steps.append(action)
    return steps[::-1]


def product(proposal, excluded):
    """Shortest word permitted by proposal and rejected by every listed observer.

    Reachability to a fixed point if no such word exists. No loop unroll depth.
    """
    alphabet = sorted(proposal.alphabet)
    start = (proposal.initial, *(m.initial for m in excluded))
    parent = {start: None}
    queue = deque([start])
    while queue:
        current = queue.popleft()
        left, *rest = current
        if proposal.exit in left and all(
            m.exit not in q for m, q in zip(excluded, rest)
        ):
            return witness(parent, current), len(parent)
        for sym in alphabet:
            following = proposal.advance(left, sym)
            if not following:
                continue
            nxt = (following, *(m.advance(q, sym) for m, q in zip(excluded, rest)))
            if nxt not in parent:
                parent[nxt] = (current, sym)
                queue.append(nxt)
    return None, len(parent)
