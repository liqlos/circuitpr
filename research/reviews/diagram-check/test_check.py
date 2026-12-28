import unittest

from check import Diagram, inspect


class DiagramTest(unittest.TestCase):
    def test_alternative_cannot_enter_loop_via_another_path(self):
        model = {
            "actions": {"1": "send", "2": "exit", "3": "retry"},
            "phases": {"block": "(1 | 2 3+)"},
            "diagram": "block*",
        }
        check = Diagram(model)
        self.assertIsNone(check.mismatch([1, 2, 3, 3, 1]))
        self.assertEqual(check.mismatch([1, 3])["index"], 1)
        self.assertEqual(check.mismatch([2])["observed"], "end")

    def test_dropped_event_is_still_visible_and_missing_trace_is_open(self):
        model = {"actions": {"1": "write", "2": "exit"}, "phases": {}, "diagram": "2"}
        result = inspect(dict(model=model, traces={"hit": [1, 2], "miss": [3]}))
        self.assertEqual(result["hit"]["observed"], 1)
        self.assertNotIn("miss", result)

    def test_cycles_and_unbound_events_fail_closed(self):
        for expression in ["thing", "99", "1|", "(1", ".*"]:
            with self.assertRaises(ValueError):
                Diagram(
                    {"actions": {"1": "do"}, "diagram": expression, "phases": {"thing": "thing"}}
                )
