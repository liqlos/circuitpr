"""Compiler and summary controls. No project vocabulary is supplied to the resolver."""

from pathlib import Path
import unittest
import sys

from bindings import carrier_uses, normal_skeleton
from packets import verify
from positives import import_library
from projection import check
from test_projection import node, body, STOP


class StaticInference(unittest.TestCase):
    def test_join_keeps_only_values_not_overwritten(self):
        b = body(
            node("switchInt(copy _1) -> [0: bb1, otherwise: bb2];", 1, 2),
            node("_2 = install() -> [return: bb3, unwind continue];", 3),
            node("_2 = alt() -> [return: bb3, unwind continue];", 3),
            node(
                "_4 = opaque(move _3) -> [return: bb4, unwind continue];",
                4,
                lines=["_3 = (move _2,);"],
            ),
            node(
                "_0 = unknown(move _2) -> [return: bb5, unwind continue];",
                5,
                lines=["_2 = fresh;"],
            ),
            STOP,
        )
        self.assertEqual(carrier_uses(b, {1: {7}, 2: {5}}), {3: {5, 7}})
        self.assertEqual(carrier_uses(b, {}), {})

    def test_unwind_cannot_supply_a_normal_child(self):
        graph = normal_skeleton("""start:
  invoke void @leaf()
   to label %continuation unwind label %cleanup, !dbg !3
continuation:
  ret void
cleanup:
  resume { ptr, i32 } %old
}""")
        self.assertEqual(graph["start"][1], ["continuation"])
        self.assertTrue(graph["continuation"][2])

    def test_return_tags_do_not_leak_across_frame_boundaries(self):
        caller = body(
            node("goto -> bb1;", 1),
            node("_1 = read() -> [return: bb2, unwind continue];", 2, callee=1),
            node("switchInt(copy _1) -> [0: bb3, otherwise: bb4];", 3, 4),
            STOP,
            STOP,
        )
        callee = body(
            node("switchInt(copy _1) -> [0: bb1, otherwise: bb2];", 1, 2),
            node("return;", lines=["_0 = const false;"]),
            node("return;", lines=["_0 = const true;"]),
        )
        labels = {0: {0: 1, 3: 5, 4: 6}, 1: {0: 2, 1: 3, 2: 4}}
        for payload in (3, 4):
            for outcome in (5, 6):
                trace = (1, 2, payload, -2, outcome, -1)
                result = verify([caller, callee], 0, labels, {1: 0, 2: 1}, trace)
                self.assertEqual(
                    result.status, "open" if outcome == payload + 2 else "excluded"
                )
        with self.assertRaises(ValueError):
            verify([caller, callee], 0, labels, {1: 0, 2: 1}, (1, 2, -1, -2))


class BuiltInstances(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if not hasattr(cls, "work"):
            raise unittest.SkipTest("Build observations/dispatch.sh first")
        inventory = [dict(id=i, kind="entry") for i in range(1, 6)]
        cls.program, _, sites, cls.links = import_library(cls.work, "check", inventory)
        cls.roots = {e: rows[0][0] for e, rows in sites.items()}
        cls.events = {
            site: label
            for rows in sites.values()
            for i, packet in rows
            for site, label in packet.items()
        }
        for e, i in cls.roots.items():
            for p, n in cls.program[i]["blocks"].items():
                if n["lines"][-1] == "return;":
                    cls.events[i, p] = -e

    def test_distinct_monomorphizations(self):
        self.assertEqual(sum(s["kind"] == "wrapper" for s in self.links), 2)
        for seq in [[2, 3], [3, 2], [2, 2], [3, 3], [2]]:
            word = [1] + [e for x in seq for e in (x, -x)] + [-1]
            verdict = check(self.program, self.roots[1], self.events, word)
            self.assertEqual(
                verdict.status, "open" if seq == [2, 3] else "excluded", word
            )

    def test_callback_cannot_jump_to_an_unrelated_implementation(self):
        self.assertEqual(
            [(s["caller"], s["entry"]) for s in self.links if s["kind"] == "pointer"],
            [(4, 5)],
        )
        for e in (5, 3, 2):
            verdict = check(self.program, self.roots[4], self.events, [4, e, -e, -4])
            self.assertEqual(verdict.status, "open" if e == 5 else "excluded")


if __name__ == "__main__":
    BuiltInstances.work = Path(sys.argv.pop())
    unittest.main()
