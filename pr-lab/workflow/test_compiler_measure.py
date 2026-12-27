import tempfile
import unittest
from pathlib import Path

from compiler_measure import inspect_matrix, matrix


class MatrixTests(unittest.TestCase):
    def test_expected_paths_include_both_revisions(self):
        paths = matrix("aarch64-apple-darwin")
        self.assertEqual(len(paths), 110)
        self.assertIn(
            "7248/embassy-stm32/thumbv7em-none-eabihf-stm32f407vg/base", paths
        )
        self.assertTrue(
            all(
                name.removesuffix("/base") + "/head" in paths
                for name in paths
                if name.endswith("/base")
            )
        )

    def test_missing_extra_and_truncated_outputs(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            expected = {"1/pkg/config/base", "1/pkg/config/head", "2/pkg/config/base"}
            for name, contents in (
                ("1/pkg/config/base", b'{"def":"a"}\n'),
                ("1/pkg/config/head", b'{"def":'),
                ("3/pkg/config/base", b'{"def":"b"}\n'),
            ):
                directory = root / name
                directory.mkdir(parents=True)
                (directory / "ok").touch()
                (directory / "facts.jsonl").write_bytes(contents)
            valid, report = inspect_matrix(root, expected)
            self.assertEqual(valid, {"1/pkg/config/base"})
            self.assertFalse(report["complete"])
            self.assertEqual(report["missing"], ["2/pkg/config/base"])
            self.assertEqual(report["incomplete"], ["1/pkg/config/head"])
            self.assertEqual(report["extra"], ["3/pkg/config/base"])


if __name__ == "__main__":
    unittest.main()
