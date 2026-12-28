import unittest
from experiment import graph
from product import product, procedure


def diagram(expr):
    return graph(dict(diagram=expr, phases={}, actions={"1": "a", "2": "b"}))


class Containment(unittest.TestCase):
    def test_all_alignments_and_declared_alphabet(self):
        reference = diagram("1 (1 | 2) | 1 2 1")
        self.assertIsNone(product(diagram("1 2 1"), [reference])[0])
        self.assertEqual(product(reference, [diagram("1 1")])[0], [1, 2])

    def test_loop_beyond_first_unroll(self):
        short = diagram(" ".join(["1?"] * 80))
        self.assertEqual(product(diagram("(1)*"), [short])[0], [1] * 81)

    def test_call_boundary(self):
        proc = procedure(
            dict(nodes={0: [1, [1], False], 1: [2, [2], False], 2: [None, [], True]}),
            {1, 2},
        )
        self.assertIsNone(proc.replay([1, 2, 1, 2]))
        self.assertEqual(proc.replay([1])["observed"], "end")

    def test_absence_in_sample_is_not_exclusion(self):
        code = diagram("1 | 2")
        limited = diagram("1")
        self.assertIsNotNone(limited.replay([2]))
        self.assertIsNone(product(diagram("2"), [code])[0])


class Calibration(unittest.TestCase):
    def test_withhold_longest_observed_word(self):
        import json
        import gzip
        from experiment import PILOT, ROOT, load_models

        traces = json.loads(gzip.decompress((PILOT / "paths.json.gz").read_bytes()))
        for case, data in traces.items():
            ref = graph(load_models(case)["original"])
            words = {
                tuple(i for i in seq if i in ref.alphabet)
                for seq in data["hits"].values()
            }
            word = max(words, key=lambda w: (len(w), w))
            held_out = [
                seq
                for seq in data["hits"].values()
                if tuple(i for i in seq if i in ref.alphabet) == word
            ]
            self.assertTrue(held_out)
            retained = [seq for seq in data["hits"].values() if seq not in held_out]
            self.assertTrue(retained)
            self.assertFalse(
                any(
                    tuple(i for i in seq if i in ref.alphabet) == word
                    for seq in retained
                )
            )
            bodies = json.loads((ROOT / "machines" / (case + ".json")).read_text())[
                "bodies"
            ]
            for b in bodies:
                self.assertIsNone(procedure(b, ref.alphabet).replay(word))

    def test_incompatible_guards(self):
        # if x { emit(1) } if !x { emit(2) } with the same immutable x.
        body = dict(
            nodes={
                0: [None, [1, 2], False],
                1: [1, [2], False],
                2: [None, [3, 4], False],
                3: [2, [4], False],
                4: [None, [], True],
            }
        )
        self.assertIsNone(procedure(body, {1, 2}).replay([1, 2]))
        self.assertFalse(any(x and not x for x in [False, True]))


class IteratorCounts(unittest.TestCase):
    def test_completed_iteration_consumes_every_push_once(self):
        from refine import expand

        body = dict(
            nodes={
                "0": [None, [1], False],
                "1": [None, [2, 3], False],
                "2": [1, [1], False],
                "3": [None, [4, 5], False],
                "4": [2, [3], False],
                "5": [None, [], True],
            }
        )
        rule = dict(init=0, push=2, branch=3, empty=5, full=4)
        refined = procedure(expand(body, rule), {1, 2})
        self.assertIsNotNone(refined.replay([2]))
        self.assertIsNotNone(refined.replay([1]))
        self.assertIsNotNone(refined.replay([1, 2, 2]))
        for n in (0, 1, 2, 3, 50):
            self.assertIsNone(refined.replay([1] * n + [2] * n))
