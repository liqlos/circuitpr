"""Small semantic regressions independent of external compiler checkouts."""

import unittest

from monitor import prepare, transition
from projection import check, stream


def node(term, *edges, lines=(), **meta):
    return dict(lines=[*lines, term], edges=list(edges), **meta)


def body(*blocks):
    return prepare(
        dict(decl={"_1": "bool"}, scalar_args={}, blocks=dict(enumerate(blocks)))
    )


STOP = node("return;")


class HiddenChoices(unittest.TestCase):
    def test_contradictory_first_alignment_has_a_real_alternative(self):
        b = body(
            node("switchInt(copy _1) -> [0: bb1, otherwise: bb2];", 1, 2),
            node("goto -> bb3;", 3),
            node("goto -> bb5;", 5),
            node("switchInt(copy _1) -> [0: bb4, otherwise: bb6];", 4, 6),
            STOP,
            node("goto -> bb3;", 3),
            STOP,
        )
        markers = {(0, 6): "found"}
        short = check([b], 0, markers, ["found"], semantic=False)
        route = [p for _, p in short.route]
        self.assertEqual(transition(b, route)[0], "switch")
        result = check([b], 0, markers, ["found"])
        self.assertEqual(result.route, [(0, p) for p in [0, 2, 5, 3, 6]])
        self.assertEqual(stream(b, {6: "found"}, ["found"]).status, "open")
        markers[0, 1] = "first"
        self.assertEqual(check([b], 0, markers, ["first", "found"]).status, "excluded")

    def test_silent_cycle_and_repeated_labels(self):
        b = body(
            node(
                "switchInt(copy _2) -> [0: bb0, otherwise: bb1];",
                0,
                1,
                lines=["_2 = opaque;"],
            ),
            STOP,
        )
        self.assertEqual(check([b], 0, {(0, 1): "stop"}, []).status, "excluded")
        self.assertEqual(check([b], 0, {(0, 0): "loop"}, ["loop"] * 45).status, "open")
        self.assertEqual(check([b], 0, {}, [], seconds=0).status, "unknown")
        self.assertEqual(
            stream(b, {0: "event", 1: "event"}, ["event"]).status, "excluded"
        )
        self.assertEqual(
            stream(b, {0: "event", 1: "event"}, ["event"] * 2).status, "open"
        )

    def test_silent_recursion_and_matched_continuations(self):
        b = body(
            node("switchInt(copy _2) -> [0: bb1, otherwise: bb2];", 1, 2),
            node("_0 = foo() -> [return: bb2, unwind continue];", 2, callee=0),
            STOP,
        )
        self.assertEqual(check([b], 0, {(0, 2): "exit"}, ["exit"] * 6).status, "open")
        self.assertEqual(check([b], 0, {(0, 2): "exit"}, []).status, "excluded")
        # Removing the base case leaves only a recursive request, never a return.
        loop = body(
            node("_0 = f() -> [return: bb1, unwind continue];", 1, callee=0), STOP
        )
        self.assertEqual(check([loop], 0, {}, []).status, "excluded")

    def test_hidden_call_tag_is_jointly_constrained(self):
        parent = body(
            node("_1 = child() -> [return: bb1, unwind continue];", 1, callee=1),
            node("switchInt(copy _1) -> [0: bb2, otherwise: bb3];", 2, 3),
            STOP,
            STOP,
        )
        child = body(
            node("switchInt(copy _1) -> [0: bb1, otherwise: bb2];", 1, 2),
            node("return;", lines=["_0 = const false;"]),
            node("return;", lines=["_0 = const true;"]),
        )
        labels = {(1, 1): "negative", (1, 2): "positive", (0, 2): "off", (0, 3): "on"}
        self.assertEqual(
            check([parent, child], 0, labels, ["positive", "off"]).status, "excluded"
        )
        alt = check([parent, child], 0, {(0, 2): "off", (0, 3): "on"}, ["off"])
        self.assertEqual(alt.status, "open")
        self.assertIn((1, 1), alt.route)
        self.assertEqual(
            check([parent, child], 0, labels, ["positive", "on"]).status, "open"
        )
