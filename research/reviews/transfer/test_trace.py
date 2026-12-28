"""Compare independently printed Rust events with the normal block monitor."""

from pathlib import Path
from collections import deque
import re
import sys
import unittest
from ingest import read
from monitor import prepare
from stack import replay


def match_packet(bs, entry, observations):
    # A unique observed call site per code. Use control only, never the facts being tested.
    todo = deque([(entry, 0, (), 0, [])])
    seen = set()
    while todo:
        who, p, stack, i, path = todo.popleft()
        if (who, p, stack, i) in seen:
            continue
        seen.add((who, p, stack, i))
        path = path + [(who, p)]
        b = bs[who]["blocks"][p]
        line = b["lines"][-1]
        if hit := re.search(r" = report\(const (\d+)_u8\)", line):
            if i >= len(observations) or observations[i] != int(hit[1]):
                continue
            i += 1
        if line == "return;":
            if not stack:
                if i == len(observations):
                    return path
                continue
            caller, target = stack[-1]
            todo.append((caller, target, stack[:-1], i, path))
        elif "callee" in b and not hit:
            todo.append((b["callee"], 0, stack + ((who, b["edges"][0]),), i, path))
        else:
            for dst in b["edges"]:
                todo.append((who, dst, stack, i, path))


class Cases(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if not hasattr(cls, "work"):
            raise unittest.SkipTest("Run test_trace.py with compiler artifacts")
        cls.bs = [prepare(b) for b in read(cls.work, "control")]
        (cls.entry,) = [i for i, b in enumerate(cls.bs) if b["name"] == "inspect"]
        cls.seq = [
            list(map(int, line.split()))
            for line in (cls.work / "control-out/observed").read_text().splitlines()
        ]
        for b in cls.bs:
            for n in b["blocks"].values():
                if " = report(" in n["lines"][-1]:
                    n.pop("callee", None)

    def check_word(self, seq, reason, **kwargs):
        word = match_packet(self.bs, self.entry, seq)
        self.assertIsNotNone(word)
        self.assertEqual(replay(self.bs, self.entry, word, **kwargs)[0], reason, seq)
        return word

    def test_observed(self):
        self.assertTrue(self.seq)
        for seq in self.seq:
            self.check_word(seq, "open")

    def test_separate_domains(self):
        for seq in self.seq:
            for position, disabled in [
                (2, "values"),
                (3, "guards"),
                (5, "values"),
                (-1, "vectors"),
            ]:
                mutant = seq.copy()
                if position == -1:
                    mutant.insert(-1, 12)
                else:
                    mutant[position] += 1 if seq[position] % 2 else -1
                self.check_word(mutant, "switch")
                self.check_word(mutant, "open", **{disabled: False})

    def test_callee_can_agree_with_caller_but_contradict_argument(self):
        for seq in self.seq:
            altered = seq.copy()
            for index in (1, 2):
                altered[index] += 1 if seq[index] % 2 else -1
            self.check_word(altered, "switch")
            self.check_word(altered, "open", arguments=False)

    def test_wrong_site(self):
        for seq in self.seq:
            valid = self.check_word(seq, "open")
            ends = [
                i
                for i, (f, p) in enumerate(valid)
                if f != self.entry and self.bs[f]["blocks"][p]["lines"][-1] == "return;"
            ]
            first, last = ends
            bad = valid.copy()
            bad[first + 1] = valid[last + 1]
            self.assertEqual(replay(self.bs, self.entry, bad)[0], "resume")


if __name__ == "__main__":
    Cases.work = Path(sys.argv.pop())
    unittest.main()
