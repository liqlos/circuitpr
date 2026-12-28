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

    def test_definition_diagnostics_distinguish_missing_and_ambiguous(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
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

            def record(expanded=False):
                return (
                    json.dumps(
                        dict(
                            file=f"/old checkout/.tools/compiler-sources/1/base/src/lib.rs",
                            expanded=expanded,
                            name="f",
                            line=1,
                            crate="pkg",
                            target="host",
                        ),
                        separators=(",", ":"),
                    )
                    + "\n"
                )

            for config, contents in (
                ("config-a", record() + record()),
                ("config-b", record(expanded=True)),
            ):
                build = root / "archive/1/pkg" / config / "base"
                build.mkdir(parents=True)
                (build / "ok").touch()
                (build / "facts.jsonl").write_text(contents)
            with patch.multiple(
                compiler_measure, lab=root / "archive", sources=root / "sources"
            ):
                diagnostics = []
                result = compiler_measure.read(
                    1, "base", "before", rows, diagnostics=diagnostics
                )
            self.assertEqual(result, {})
            self.assertEqual(
                {(d["side"], d["operation"], tuple(d["configs"])) for d in diagnostics},
                {
                    ("before", "ambiguous definition", ("pkg/config-a",)),
                    ("before", "missing definition", ("pkg/config-b",)),
                },
            )

    def test_external_failure_is_attached_to_caller(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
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
            build = root / "archive/1/pkg/config/base"
            build.mkdir(parents=True)
            (build / "ok").touch()
            local = dict(
                file="/old checkout/.tools/compiler-sources/1/base/src/lib.rs",
                expanded=False,
                name="f",
                line=1,
                crate="pkg",
                target="host",
                program={"inputs": []},
                calls=[{"id": "helper-def"}],
            )
            external = {
                "external": "helper::helper",
                "def": "helper-def",
                "program": None,
                "unsupported": dict(
                    stage="input shape",
                    operation="argument 0: &u8",
                    block=None,
                    statement=None,
                ),
            }
            (build / "facts.jsonl").write_text(
                json.dumps(local, separators=(",", ":"))
                + "\n"
                + json.dumps(external, separators=(",", ":"))
                + "\n"
            )
            with patch.multiple(
                compiler_measure, lab=root / "archive", sources=root / "sources"
            ):
                diagnostics = []
                result = compiler_measure.read(
                    1, "base", "before", rows, diagnostics=diagnostics
                )
            self.assertEqual(len(result), 1)
            self.assertEqual(
                diagnostics,
                [
                    dict(
                        row=0,
                        config="pkg/config",
                        side="before",
                        external="helper::helper",
                        stage="input shape",
                        operation="argument 0: &u8",
                        block=None,
                        statement=None,
                    )
                ],
            )

    def test_pair_diagnostics_keep_side_and_configuration(self):
        rows = [
            dict(
                before_start=1,
                before_path="src/lib.rs",
                before="fn f() {}",
                after_start=1,
                after_path="src/lib.rs",
                after="fn f() {}",
                function="f",
                path="src/lib.rs",
            )
        ]

        def fact(body, stage):
            return dict(
                body=body,
                inputs=[],
                result="u8",
                calls=[],
                drop=False,
                generic=False,
                program=None,
                unsupported=dict(
                    stage=stage,
                    operation="unsupported operation",
                    block=0,
                    statement=None,
                ),
            )

        key = (0, "pkg/config", "pkg", "host")
        with patch.object(
            compiler_measure,
            "read",
            side_effect=[{key: fact("old", "call")}, {key: fact("new", "instance")}],
        ):
            result = list(compiler_measure.measure(1, rows, 0))
        diagnostics = result[0]["diagnostics"]
        self.assertEqual(
            [(d["side"], d["config"], d["stage"]) for d in diagnostics],
            [("before", "pkg/config", "call"), ("after", "pkg/config", "instance")],
        )
        self.assertEqual(
            compiler_measure.unsupported_reason({"program": None}),
            {"stage": "legacy", "operation": "unsupported MIR"},
        )

    def test_shared_cache_is_opt_in_and_reported(self):
        rows = [
            dict(
                before_start=1,
                before_path="src/lib.rs",
                before="fn f() {}",
                after_start=1,
                after_path="src/lib.rs",
                after="fn f() {}",
                function="f",
                path="src/lib.rs",
            )
        ]
        key = (0, "pkg/config", "pkg", "host")
        program = {
            "inputs": [],
            "result": "u8",
            "blocks": [[[], ["call", "helper", [], 1, 2]]],
        }
        fact = dict(
            body="same",
            inputs=[],
            result="u8",
            calls=[],
            drop=False,
            generic=False,
            program=program,
        )

        class FakeContext:
            def __init__(self, folder, cache=None):
                self.cache = cache
                self.proved = {}
                self.reused = 0
                self.cache_hits = int(str(folder).endswith("base"))

        def fake_read(n, side, which, rows, valid_builds=None, diagnostics=None):
            return {key: fact}

        with (
            patch.object(compiler_measure, "read", new=fake_read),
            patch("composition.definitions", return_value=({}, {})),
            patch(
                "composition.obligations",
                return_value={"definitions": 1, "open": []},
            ),
            patch("composition.Context", FakeContext),
            patch(
                "scalar.compare",
                side_effect=lambda *args, **kwargs: {"status": "equal", "checked": 1},
            ),
        ):
            shared = list(compiler_measure.measure(1, rows, 0, shared_cache={}))[0]
            plain = list(compiler_measure.measure(1, rows, 0))[0]
            with patch("scalar.compare", return_value={
                "status": "unknown", "checked": 7,
                "bounded": {"status": "equal", "scope": ["bounded_strings"],
                            "string_domains": [{"alphabet": ["a", "b"], "max_len": 2}]},
            }):
                bounded = list(compiler_measure.measure(1, rows, 0))[0]
        self.assertEqual(shared["evidence"][0]["cache_hits"], [1, 0])
        self.assertNotIn("cache_hits", plain["evidence"][0])
        self.assertEqual(bounded["status"], "unknown")
        self.assertIn("bounded", bounded["metrics"])
        self.assertEqual(bounded["evidence"][0]["bounded"]["status"], "equal")

    def test_unmatched_fact_keeps_lowering_diagnostic(self):
        rows = [dict(path="src/lib.rs", function="f")]
        key = (0, "pkg/config", "pkg", "host")
        fact = dict(
            body="old",
            inputs=[],
            result="u8",
            calls=[],
            drop=False,
            generic=False,
            program=None,
            unsupported=dict(
                stage="call", operation="unsupported operation", block=0, statement=None
            ),
        )
        for left, right, side in (
            ({key: fact}, {}, "before"),
            ({}, {key: fact}, "after"),
        ):
            with self.subTest(side=side), patch.object(
                compiler_measure, "read", side_effect=[left, right]
            ):
                result = list(compiler_measure.measure(1, rows, 0))[0]
            self.assertEqual(result["metrics"], ["only_partial"])
            self.assertEqual(
                result["diagnostics"],
                [
                    dict(
                        row=0,
                        config="pkg/config",
                        side=side,
                        stage="call",
                        operation="unsupported operation",
                        block=0,
                        statement=None,
                    )
                ],
            )

    def test_diagnostics_are_isolated_per_row(self):
        rows = [
            dict(
                before_start=1,
                before_path="src/lib.rs",
                before="fn f() {}",
                after_start=1,
                after_path="src/lib.rs",
                after="fn f() {}",
                function=name,
                path="src/lib.rs",
            )
            for name in ("f", "g")
        ]

        def fact(body, stage):
            return dict(
                body=body,
                inputs=[],
                result="u8",
                calls=[],
                drop=False,
                generic=False,
                program=None,
                unsupported=dict(
                    stage=stage, operation="unsupported", block=0, statement=None
                ),
            )

        keys = [(0, "pkg/config", "pkg", "host"), (1, "pkg/config", "pkg", "host")]
        left = {keys[0]: fact("old", "call"), keys[1]: fact("old", "instance")}
        right = {keys[0]: fact("new", "call"), keys[1]: fact("new", "instance")}
        with patch.object(compiler_measure, "read", side_effect=[left, right]):
            results = list(compiler_measure.measure(1, rows, 0))
        self.assertEqual([len(result["diagnostics"]) for result in results], [2, 2])
        self.assertEqual(
            [[d["row"] for d in result["diagnostics"]] for result in results],
            [[0, 0], [1, 1]],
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
