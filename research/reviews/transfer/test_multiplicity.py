import unittest
from math import inf

from counts import activations, parse, verdict
from multiplicity import bounds, grammar


class Multiplicity(unittest.TestCase):
    def test_recursive_helper_counts_only_returning_derivations(self):
        # Balanced recursion can execute a handler on both sides of a call.
        rules = {
            "root": [(None, ("helper", "after"))],
            "helper": [(7, ("helper", "after")), (None, ())],
            "after": [(7, ()), (7, ("abort",))],
            "abort": [(7, ("abort",))],
        }
        self.assertEqual(bounds(rules, "root", 7), (1, inf))
        self.assertEqual(bounds(rules, "root", 8), (0, 0))
        self.assertIsNone(bounds(rules, "abort", 7))

    def test_visible_children_cut_off_grandchildren(self):
        def call(target, edge):
            return dict(lines=["call"], edges=[edge], callee=target)

        end = dict(lines=["return;"], edges=[])
        bodies = [
            dict(blocks={0: call(1, 1), 1: call(2, 2), 2: end}),
            dict(blocks={0: call(2, 1), 1: end}),
            dict(blocks={0: call(3, 1), 1: end}),
            dict(blocks={0: end}),
        ]
        rules = grammar(bodies, {0: 10, 2: 11, 3: 12}, 0)
        self.assertEqual(bounds(rules, (0, 0), 11), (2, 2))
        self.assertEqual(bounds(rules, (0, 0), 12), (0, 0))

    def test_same_total_different_activation(self):
        reference = parse("COUNT:1:0:{2: 2}\nCOUNT:1:1:{}")
        incoming = (1, 2, -2, -1, 1, 2, -2, -1)
        rows = list(activations(incoming, {1, 2}))
        self.assertEqual(
            [
                verdict(reference.get(key), counts)
                for _, key, counts in rows
                if key[0] == 1
            ],
            ["conflict", "conflict"],
        )
        self.assertEqual(verdict(None, {}), "unknown")
        self.assertIsNone(parse("COUNT:1:0:{}\nCOUNT:1:0:{}"))


if __name__ == "__main__":
    unittest.main()
