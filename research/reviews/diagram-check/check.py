"""Blind trace checker. Inputs are named regular paths, a vocabulary, and serial traces."""

import argparse
from collections import defaultdict
import json
from pathlib import Path
import re


def parse(expr):
    tokens = re.findall(r"[0-9]+|[a-z_]+|[^\s]", expr)
    pos = 0

    def accept(token):
        nonlocal pos
        if pos < len(tokens) and tokens[pos] == token:
            pos += 1
            return True
        return False

    def choice():
        options = [sequence()]
        while accept("|"):
            options.append(sequence())
        return ("|", *options) if len(options) > 1 else options[0]

    def sequence():
        nonlocal pos
        items = []
        while pos < len(tokens) and tokens[pos] not in (")", "|"):
            if accept("("):
                term = choice()
                if not accept(")"):
                    raise ValueError("Missing closing parenthesis")
            else:
                term = tokens[pos]
                pos += 1
                if not re.fullmatch("[a-z_]+|[1-9][0-9]*", term):
                    raise ValueError(f"Unexpected token {term}")
            for postfix in "*+?":
                if accept(postfix):
                    term = (postfix, term)
                    break
            items.append(term)
        if not items:
            raise ValueError("Missing action or phase")
        return ("sequence", *items) if len(items) > 1 else items[0]

    tree = choice()
    if pos != len(tokens):
        raise ValueError("Trailing tokens")
    return tree


class Diagram:
    def __init__(self, model):
        self.alphabet = set(map(int, model["actions"]))
        self.edges = defaultdict(lambda: defaultdict(set))
        self.phases = {k: parse(v) for k, v in model["phases"].items()}
        self.last = 1
        self.connect(0, parse(model["diagram"]), 1, set())

    def state(self):
        self.last += 1
        return self.last

    def connect(self, start, node, end, stack):
        if isinstance(node, str):
            if node.isdecimal():
                if int(node) not in self.alphabet:
                    raise ValueError(f"Undeclared observation {node}")
                self.edges[start][int(node)].add(end)
            else:
                if node in stack or node not in self.phases:
                    raise ValueError(f"Unknown or cyclic phase {node}")
                self.connect(start, self.phases[node], end, stack | {node})
            return
        op, *args = node
        if op == "sequence":
            for part in args[:-1]:
                mid = self.state()
                self.connect(start, part, mid, stack)
                start = mid
            self.connect(start, args[-1], end, stack)
        elif op == "|":
            for branch in args:
                self.connect(start, branch, end, stack)
        else:
            # Loop back inside the chosen arm, never to its siblings.
            a, b = self.state(), self.state()
            self.edges[start][None].add(a)
            self.connect(a, args[0], b, stack)
            self.edges[b][None].add(end)
            if op in "*?":
                self.edges[start][None].add(end)
            if op in "*+":
                self.edges[b][None].add(a)

    def closure(self, states):
        work = list(states)
        while work:
            for target in self.edges[work.pop()].get(None, ()):
                if target not in states:
                    states.add(target)
                    work.append(target)
        return states

    def mismatch(self, trace):
        active = self.closure({0})
        for i, event in enumerate([*trace, None]):
            if event is None and 1 in active:
                return None
            dest = {n for q in active for n in self.edges[q].get(event, ())}
            if event is None or not dest:
                allowed = sorted({t for q in active for t in self.edges[q] if t is not None})
                if 1 in active:
                    allowed.append("end")
                return dict(
                    index=i, observed=event if event is not None else "end", expected=allowed
                )
            active = self.closure(dest)


def inspect(packet):
    diagram = Diagram(packet["model"])
    checks = {}
    for name, raw in packet["traces"].items():
        trace = [t for t in raw if t in diagram.alphabet]
        if trace:
            checks[name] = diagram.mismatch(trace)
    return checks


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("packet", type=Path)
    args = parser.parse_args()
    print(json.dumps(inspect(json.loads(args.packet.read_text())), sort_keys=True))
