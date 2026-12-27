import json
import tempfile
import unittest
from pathlib import Path

from unittest.mock import patch

import compiler_measure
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

    def test_relocated_archive_keeps_pr_and_revision_identity(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            build = root / "archive/1/pkg/config/base"
            build.mkdir(parents=True)
            (build / "ok").touch()
            source = root / "sources/1/base/src/lib.rs"
            source.parent.mkdir(parents=True)
            source.write_text("fn f() {}")
            rows = [
                dict(
                    before_start=1,
                    before_path="src/lib.rs",
                    before=source.read_text(),
                    function="f",
                )
            ]
            facts = build / "facts.jsonl"

            def record(side):
                return (
                    json.dumps(
                        dict(
                            file=f"/old checkout/.tools/compiler-sources/{side}/src/lib.rs",
                            expanded=False,
                            name="f",
                            line=1,
                            crate="pkg",
                            target="host",
                        ),
                        separators=(",", ":"),
                    )
                    + "\n"
                )

            with patch.multiple(
                compiler_measure, lab=root / "archive", sources=root / "sources"
            ):
                facts.write_text(record("2/base") + record("1/head") + record("1/base"))
                result = compiler_measure.read(1, "base", "before", rows)
                self.assertEqual(list(result), [(0, "pkg/config", "pkg", "host")])
                facts.write_text(record("1/head"))
                with self.assertRaisesRegex(ValueError, "no source facts"):
                    compiler_measure.read(1, "base", "before", rows)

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
