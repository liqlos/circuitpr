"""Compiler-backed checks for the MIR interpreter.

Build compiler/build.sh first, then run python3 -m unittest discover -s compiler.
Set CIRCUIT_RUSTC to select a different driver binary.
"""

import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

import scalar


HERE = Path(__file__).resolve().parent
DRIVER = Path(os.environ.get("CIRCUIT_RUSTC", HERE / "target/release/circuit-rustc"))


@unittest.skipUnless(
    DRIVER.is_file() and shutil.which("rustc"), "build the Rust driver first"
)
class ScalarTests(unittest.TestCase):
    def compile(self, source):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "fixture.rs").write_text(source)
            env = dict(os.environ, CIRCUIT_FACTS=str(root))
            subprocess.run(
                [
                    str(DRIVER.resolve()),
                    shutil.which("rustc"),
                    "--crate-name",
                    "fixture",
                    "--crate-type",
                    "lib",
                    "--edition=2024",
                    "--emit=metadata",
                    "-Awarnings",
                    "-o",
                    str(root / "fixture.rmeta"),
                    str(root / "fixture.rs"),
                ],
                env=env,
                check=True,
                capture_output=True,
            )
            return {
                row["name"]: row["program"]
                for path in root.glob("fixture-*.jsonl")
                for line in path.read_text().splitlines()
                for row in [json.loads(line)]
                if "name" in row
            }

    def test_enum_inputs_and_outputs_use_names(self):
        a = self.compile("""
            #[repr(u8)] pub enum Mode { Low = 1, High = 5 }
            pub fn bits(m: &Mode) -> u8 {
                match m { Mode::Low => 8, Mode::High => 12 }
            }
            pub fn from_bits(x: u8) -> Mode {
                if x & 1 == 0 { Mode::Low } else { Mode::High }
            }
        """)
        b = self.compile("""
            #[repr(u8)] pub enum Mode { High = 2, Low = 7 }
            pub fn bits(m: &Mode) -> u8 {
                match m { Mode::Low => 8, Mode::High => 12 }
            }
            pub fn from_bits(x: u8) -> Mode {
                if x & 1 == 0 { Mode::Low } else { Mode::High }
            }
        """)
        self.assertEqual(scalar.compare(a["bits"], b["bits"])["status"], "equal")
        self.assertEqual(scalar.compare(a["from_bits"], b["from_bits"])["checked"], 256)
        self.assertEqual(
            scalar.compare(a["from_bits"], b["from_bits"])["status"], "equal"
        )

    def test_difference_and_signed_values(self):
        a = self.compile("pub fn calc(x: i8) -> i16 { x as i16 }")
        b = self.compile("pub fn calc(x: i8) -> i16 { x as u8 as i16 }")
        result = scalar.compare(a["calc"], b["calc"])
        self.assertEqual(result["status"], "different")
        self.assertEqual(result["witness"], [-128])
        self.assertEqual((result["left"], result["right"]), (-128, 128))

    def test_unsupported_effects_and_budget(self):
        programs = self.compile("""
            pub enum WithDrop { One, Two }
            impl Drop for WithDrop { fn drop(&mut self) {} }
            pub fn consume(x: WithDrop) -> u8 { match x { WithDrop::One => 1, WithDrop::Two => 2 } }
            pub fn mutate(x: &mut u8) { *x = 7; }
            unsafe extern "C" { fn external(x: u8) -> u8; }
            pub fn call(x: u8) -> u8 { unsafe { external(x) } }
            pub fn identity(x: u32) -> u32 { x }
        """)
        for name in ("consume", "mutate", "call"):
            self.assertIsNone(programs[name], name)
            self.assertEqual(
                scalar.compare(programs[name], programs[name])["status"], "unknown"
            )
        self.assertEqual(
            scalar.compare(programs["identity"], programs["identity"], seconds=0)[
                "status"
            ],
            "unknown",
        )

    def test_changed_variant_set_is_unknown(self):
        a = self.compile(
            "pub enum E { A, B } pub fn f(x: E) -> u8 { match x { E::A => 1, E::B => 2 } }"
        )
        b = self.compile(
            "pub enum E { A, B, C } pub fn f(x: E) -> u8 { match x { E::A => 1, E::B => 2, E::C => 3 } }"
        )
        self.assertEqual(scalar.compare(a["f"], b["f"])["status"], "unknown")


class CompositionTests(unittest.TestCase):
    def test_external_summary_and_changed_helper(self):
        from composition import Context

        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            driver = ScalarTests()
            source = "pub fn outer(x:u8)->u8 { x.abs_diff(5) }"
            (root / "case.rs").write_text(source)
            subprocess.run(
                [
                    str(DRIVER.resolve()),
                    shutil.which("rustc"),
                    "--crate-name",
                    "case",
                    "--crate-type",
                    "lib",
                    "--emit=metadata",
                    "-o",
                    str(root / "case.rmeta"),
                    str(root / "case.rs"),
                ],
                env=dict(os.environ, CIRCUIT_FACTS=tmp),
                check=True,
            )
            context = Context(root)
            row = next(
                json.loads(line)
                for f in root.glob("*.jsonl")
                for line in f.read_text().splitlines()
                if '"name":"outer"' in line
            )
            program = dict(row["program"], context=context)
            reference = driver.compile("pub fn f(x:u8)->u8 {if x>5{x-5}else{5-x}}")["f"]
            self.assertEqual(scalar.compare(program, reference)["status"], "equal")
            self.assertEqual(len(context.proved), 256)
            self.assertTrue(context.external)
            self.assertEqual(scalar.compare(program, reference)["status"], "equal")
            self.assertEqual(context.reused, 256)
            missing = Context(root)
            missing.programs.clear()
            self.assertEqual(
                scalar.compare(dict(program, context=missing), reference)["status"],
                "unknown",
            )
            changed = driver.compile("pub fn f(x:u8)->u8 {if x>6{x-6}else{6-x}}")["f"]
            self.assertEqual(scalar.compare(program, changed)["status"], "different")


if __name__ == "__main__":
    unittest.main()
