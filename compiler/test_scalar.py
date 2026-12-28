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
import time
import unittest

import scalar


HERE = Path(__file__).resolve().parent
DRIVER = Path(os.environ.get("CIRCUIT_RUSTC", HERE / "target/release/circuit-rustc"))
ATOMIC_ASSUMPTION = (
    "All loads observe the fixed input value; synchronization and ordering effects are ignored."
)
STRING_DOMAINS = [{"alphabet": ["a", "b"], "max_len": 2}]


@unittest.skipUnless(
    DRIVER.is_file() and shutil.which("rustc"), "build the Rust driver first"
)
class ScalarTests(unittest.TestCase):
    def test_atomic_double_read_is_scoped_and_never_memoized(self):
        rows = self.compile_rows("""
            use std::sync::atomic::{AtomicBool, Ordering};
            pub fn twice(x: &AtomicBool) -> bool {
                x.load(Ordering::Relaxed) == x.load(Ordering::Relaxed)
            }
            pub fn always(x: &AtomicBool) -> bool { true }
        """, with_context=True, include_external=True, cache={})
        by_name = {row["name"]: row for row in rows if row.get("name")}
        twice = by_name["twice"]["program"]
        result = scalar.compare(twice, by_name["always"]["program"])
        self.assertEqual(result["status"], "unknown")
        self.assertEqual(result["bounded"]["status"], "equal")
        self.assertEqual(result["bounded"]["scope"], ["atomic_snapshot"])
        context = twice["context"]
        before = context.atomic_loads
        scalar.run(twice, [0], time.monotonic() + 1)
        self.assertEqual(context.atomic_loads - before, 2)
        self.assertFalse(any("load" in context.names[key] for key, _ in context.proved))

    def test_restricted_shapes_are_recursive(self):
        string = {"string": {"alphabet": ["a", "b"], "max_len": 2}}
        atomic = {"atomic": "AtomicBool", "value": "bool"}
        shape = [{"record": "R", "fields": [{"reference": string},
                                            {"reference": atomic}]}]
        self.assertEqual(scalar.restricted_shapes(shape),
                         {"bounded_strings", "atomic_snapshot"})
        program = {"inputs": shape, "result": "bool", "blocks": [
            [[[[0, []], ["const", 1]]], ["return"]]
        ]}
        result = scalar.compare(program, program)
        self.assertEqual(result["status"], "unknown")
        self.assertEqual(result["bounded"]["scope"],
                         ["atomic_snapshot", "bounded_strings"])

    def compile_rows(
        self, source, with_context=False, cache=None, include_external=False, crate_name="fixture"
    ):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "fixture.rs").write_text(source)
            env = dict(os.environ, CIRCUIT_FACTS=str(root))
            subprocess.run(
                [
                    str(DRIVER.resolve()),
                    shutil.which("rustc"),
                    "--crate-name",
                    crate_name,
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
            rows = [
                row
                for path in root.glob(f"{crate_name}-*.jsonl")
                for line in path.read_text().splitlines()
                for row in [json.loads(line)]
                if "name" in row or (include_external and "external" in row)
            ]
            if with_context:
                from composition import Context

                context = Context(root, cache=cache)
                for row in rows:
                    if row.get("program") is not None:
                        row["program"]["context"] = context
            return rows

    def compile(self, source):
        return {row["name"]: row["program"] for row in self.compile_rows(source)}

    def test_enum_inputs_and_outputs_use_names(self):
        a = self.compile("""
            #[repr(u8)] pub enum Mode { Low = 1, High = 5 }
            pub fn bits(m: &Mode) -> u8 {
                match m { Mode::Low => 8, Mode::High => 12 }
            }
            pub fn from_bits(x: u8) -> Mode {
                if x & 1 == 0 { Mode::Low } else { Mode::High }
            }
            pub fn ref_identity<'a>(m: &'a Mode) -> &'a Mode { m }
        """)
        b = self.compile("""
            #[repr(u8)] pub enum Mode { High = 2, Low = 7 }
            pub fn bits(m: &Mode) -> u8 {
                match m { Mode::Low => 8, Mode::High => 12 }
            }
            pub fn from_bits(x: u8) -> Mode {
                if x & 1 == 0 { Mode::Low } else { Mode::High }
            }
            pub fn ref_identity<'a>(m: &'a Mode) -> &'a Mode { m }
        """)
        self.assertEqual(scalar.compare(a["bits"], b["bits"])["status"], "equal")
        self.assertEqual(scalar.compare(a["from_bits"], b["from_bits"])["checked"], 256)
        self.assertEqual(
            scalar.compare(a["from_bits"], b["from_bits"])["status"], "equal"
        )
        self.assertIsNone(a["ref_identity"])
        self.assertIsNone(b["ref_identity"])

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

    def test_failed_executions_are_not_cached(self):
        cache = {}
        rows = self.compile_rows(
            "pub fn f(x:u8)->u8 { x + 1 }",
            with_context=True,
            cache=cache,
        )
        row = next(row for row in rows if row.get("name") == "f")
        context = row["program"]["context"]
        with self.assertRaises(ValueError):
            context.apply(row["def"], [255], time.monotonic() + 1)
        self.assertEqual(cache, {})
        with self.assertRaises(TimeoutError):
            context.apply(row["def"], [1], -1)
        self.assertEqual(cache, {})

    def test_guarded_atomic_load_and_constructor(self):
        rows = self.compile_rows(
            "#![allow(invalid_atomic_ordering)]\n"
            "use std::sync::atomic::{AtomicBool, Ordering};\n"
            "pub fn relaxed(x: &AtomicBool) -> bool { x.load(Ordering::Relaxed) }\n"
            "pub fn seqcst(x: &AtomicBool) -> bool { x.load(Ordering::SeqCst) }\n"
            "pub fn acquire(x: &AtomicBool) -> bool { x.load(Ordering::Acquire) }\n"
            "pub fn variable(x: &AtomicBool, o: Ordering) -> bool { x.load(o) }\n"
            "pub fn release(x: &AtomicBool) -> bool { x.load(Ordering::Release) }\n"
            "pub fn acqrel(x: &AtomicBool) -> bool { x.load(Ordering::AcqRel) }\n"
            "pub fn make_bool(v: bool) -> AtomicBool { AtomicBool::new(v) }\n"
            "pub fn make_bool_again(v: bool) -> AtomicBool { AtomicBool::new(v) }\n"
            "pub fn store_bool(x: &AtomicBool, v: bool) { x.store(v, Ordering::Relaxed) }\n"
            "pub fn store_bool_again(x: &AtomicBool, v: bool) { x.store(v, Ordering::SeqCst) }\n"
            "pub fn fetch_bool(x: &AtomicBool, v: bool) -> bool { x.fetch_xor(v, Ordering::Relaxed) }\n"
            "pub fn fetch_bool_again(x: &AtomicBool, v: bool) -> bool { x.fetch_xor(v, Ordering::SeqCst) }\n",
            with_context=True,
            cache={},
            include_external=True,
        )
        by_name = {row["name"]: row for row in rows if row.get("name")}
        for name in (
            "relaxed",
            "seqcst",
            "acquire",
            "variable",
            "release",
            "acqrel",
            "make_bool",
            "make_bool_again",
            "store_bool",
            "store_bool_again",
            "fetch_bool",
            "fetch_bool_again",
        ):
            self.assertIsNotNone(by_name[name]["program"], name)
            self.assertIsNone(by_name[name]["unsupported"], name)
        for left, right in (
            ("relaxed", "seqcst"),
            ("relaxed", "acquire"),
            ("make_bool", "make_bool_again"),
        ):
            result = scalar.compare(
                dict(
                    by_name[left]["program"],
                    context=by_name[left]["program"]["context"],
                ),
                dict(
                    by_name[right]["program"],
                    context=by_name[right]["program"]["context"],
                ),
            )
            if left == "make_bool":
                self.assertEqual(result, {"status": "equal", "checked": 2})
            else:
                self.assertEqual(result["status"], "unknown")
                self.assertEqual(result["bounded"], {
                    "status": "equal", "checked": 2, "scope": ["atomic_snapshot"],
                    "atomic_assumption": ATOMIC_ASSUMPTION
                })
        for name in ("variable", "release", "acqrel"):
            program = dict(
                by_name[name]["program"],
                context=by_name[name]["program"]["context"],
            )
            result = scalar.compare(program, program)
            self.assertEqual(result["status"], "unknown", name)
            self.assertIn("panic", result["reason"], name)
        for left, right in (
            ("store_bool", "store_bool_again"),
            ("fetch_bool", "fetch_bool_again"),
        ):
            result = scalar.compare(
                dict(
                    by_name[left]["program"],
                    context=by_name[left]["program"]["context"],
                ),
                dict(
                    by_name[right]["program"],
                    context=by_name[right]["program"]["context"],
                ),
            )
            self.assertEqual(result["status"], "unknown")
            self.assertIn("unsupported or absent callee", result["reason"])
        external = [row for row in rows if row.get("external")]
        load = next(row for row in external if row["external"].endswith("::load"))
        self.assertIsNotNone(load["program"])
        self.assertEqual(load["effects"], ["external", "panic"])
        load_context = load["program"]["context"]
        for ordering in (0, 2, 4):
            self.assertEqual(
                load_context.apply(load["def"], [0, ordering], time.monotonic() + 1),
                0,
            )
        for ordering in (1, 3):
            with self.assertRaises(ValueError):
                load_context.apply(load["def"], [0, ordering], time.monotonic() + 1)
        store = next(row for row in external if row["external"].endswith("::store"))
        self.assertIsNone(store["program"])
        self.assertIn("external", store["effects"])
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            source = root / "native.rs"
            source.write_text(
                "#![allow(invalid_atomic_ordering)]\n"
                "use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};\n"
                "fn main() {\n"
                " let x = AtomicU32::new(5);\n"
                " assert_eq!(x.load(Ordering::Relaxed), 5);\n"
                " assert_eq!(x.fetch_add(3, Ordering::Relaxed), 5);\n"
                " assert_eq!(x.load(Ordering::Relaxed), 8);\n"
                " assert_eq!(x.load(Ordering::Acquire), 8);\n"
                " let release = Ordering::Release;\n"
                " assert!(std::panic::catch_unwind(|| x.load(release)).is_err());\n"
                " let acqrel = Ordering::AcqRel;\n"
                " assert!(std::panic::catch_unwind(|| x.load(acqrel)).is_err());\n"
                " x.store(1, Ordering::Relaxed);\n"
                " assert_eq!(x.load(Ordering::Relaxed), 1);\n"
                " let b = AtomicBool::new(false);\n"
                " assert!(!b.load(Ordering::SeqCst));\n"
                " b.store(true, Ordering::Relaxed);\n"
                " assert!(b.load(Ordering::Relaxed));\n"
                "}\n"
            )
            binary = root / "native"
            subprocess.run(
                [shutil.which("rustc"), str(source), "-o", str(binary)],
                check=True,
                capture_output=True,
            )
            subprocess.run([str(binary)], check=True, capture_output=True)

    def test_no_std_atomic_load_summary(self):
        rows = self.compile_rows(
            "#![no_std]\n"
            "use core::sync::atomic::{AtomicBool, Ordering};\n"
            "pub fn relaxed(x: &AtomicBool) -> bool { x.load(Ordering::Relaxed) }\n"
            "pub fn variable(x: &AtomicBool, o: Ordering) -> bool { x.load(o) }\n",
            with_context=True,
            cache={},
            include_external=True,
        )
        by_name = {row["name"]: row for row in rows if row.get("name")}
        self.assertIsNotNone(by_name["relaxed"]["program"])
        self.assertIsNotNone(by_name["variable"]["program"])
        external = next(
            row
            for row in rows
            if row.get("external")
            and row["external"].endswith("Atomic::<bool>::load")
        )
        self.assertIsNotNone(external["program"])
        self.assertEqual(external["effects"], ["external", "panic"])
        program = dict(
            by_name["variable"]["program"],
            context=by_name["variable"]["program"]["context"],
        )
        result = scalar.compare(program, program)
        self.assertEqual(result["status"], "unknown")
        self.assertIn("panic", result["reason"])

    def test_custom_core_atomic_is_not_an_identity_summary(self):
        rows = self.compile_rows(
            "pub mod sync { pub mod atomic {\n"
            " pub struct Atomic<T>(T);\n"
            " pub enum Ordering { Relaxed, Release, Acquire, AcqRel, SeqCst }\n"
            " impl Atomic<bool> {\n"
            "  pub fn load(&self, ordering: Ordering) -> bool {\n"
            "   match ordering {\n"
            "    Ordering::Relaxed => self.0,\n"
            "    Ordering::Acquire => false,\n"
            "    _ => self.0,\n"
            "   }\n"
            "  }\n"
            " }\n"
            "}}\n"
            "use sync::atomic::{Atomic, Ordering};\n"
            "pub fn relaxed(x: &Atomic<bool>) -> bool { x.load(Ordering::Relaxed) }\n"
            "pub fn acquire(x: &Atomic<bool>) -> bool { x.load(Ordering::Acquire) }\n",
            crate_name="core",
        )
        by_name = {row["name"]: row for row in rows if row.get("name")}
        for name in ("relaxed", "acquire"):
            self.assertIsNone(by_name[name]["program"], name)
            self.assertEqual(by_name[name]["unsupported"]["stage"], "input shape", name)

    def test_external_custom_core_atomic_is_not_an_identity_summary(self):
        dependency = (
            "pub mod sync { pub mod atomic {\n"
            " pub struct Atomic<T>(T);\n"
            " pub enum Ordering { Relaxed, Release, Acquire, AcqRel, SeqCst }\n"
            " impl Atomic<bool> {\n"
            "  pub fn load(&self, ordering: Ordering) -> bool {\n"
            "   match ordering {\n"
            "    Ordering::Relaxed => self.0,\n"
            "    Ordering::Acquire => false,\n"
            "    _ => self.0,\n"
            "   }\n"
            "  }\n"
            " }\n"
            "}}\n"
        )
        caller = (
            "use core::sync::atomic::{Atomic, Ordering};\n"
            "pub fn relaxed(x: &Atomic<bool>) -> bool { x.load(Ordering::Relaxed) }\n"
            "pub fn acquire(x: &Atomic<bool>) -> bool { x.load(Ordering::Acquire) }\n"
        )
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "dependency.rs").write_text(dependency)
            (root / "caller.rs").write_text(caller)
            env = dict(os.environ, RUSTC_BOOTSTRAP="1", CIRCUIT_FACTS=str(root))
            subprocess.run(
                [
                    shutil.which("rustc"),
                    "--crate-name",
                    "core",
                    "--crate-type",
                    "rlib",
                    "-Zalways-encode-mir",
                    "--edition=2024",
                    "-Awarnings",
                    "-o",
                    str(root / "libcore.rlib"),
                    str(root / "dependency.rs"),
                ],
                env=env,
                check=True,
                capture_output=True,
            )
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
                    "--extern",
                    f"core={root / 'libcore.rlib'}",
                    "-o",
                    str(root / "caller.rmeta"),
                    str(root / "caller.rs"),
                ],
                env=env,
                check=True,
                capture_output=True,
            )
            rows = [
                json.loads(line)
                for path in root.glob("*.jsonl")
                for line in path.read_text().splitlines()
            ]
        by_name = {row["name"]: row for row in rows if row.get("name")}
        for name in ("relaxed", "acquire"):
            self.assertIsNone(by_name[name]["program"], name)
            self.assertEqual(by_name[name]["unsupported"]["stage"], "input shape", name)
        external = next(
            row
            for row in rows
            if row.get("external")
            and row["external"].endswith("Atomic::<bool>::load")
        )
        self.assertIsNone(external["program"])
        self.assertEqual(external["effects"], [])

    def test_guarded_atomic_domains_and_cache(self):
        source = (
            "use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicI8, AtomicI32, Ordering};\n"
            "pub fn make_bool(v: bool) -> AtomicBool { AtomicBool::new(v) }\n"
            "pub fn make_bool_again(v: bool) -> AtomicBool { AtomicBool::new(v) }\n"
            "pub fn make_u8(v: u8) -> AtomicU8 { AtomicU8::new(v) }\n"
            "pub fn make_u8_again(v: u8) -> AtomicU8 { AtomicU8::new(v) }\n"
            "pub fn make_u32_from_u8(x: u8) -> AtomicU32 { AtomicU32::new(x as u32) }\n"
            "pub fn make_u32_from_u8_again(x: u8) -> AtomicU32 { AtomicU32::new(x as u32) }\n"
            "pub fn make_i8(v: i8) -> AtomicI8 { AtomicI8::new(v) }\n"
            "pub fn make_i8_again(v: i8) -> AtomicI8 { AtomicI8::new(v) }\n"
            "pub fn make_i32_from_i8(x: i8) -> AtomicI32 { AtomicI32::new(x as i32) }\n"
            "pub fn make_i32_from_i8_again(x: i8) -> AtomicI32 { AtomicI32::new(x as i32) }\n"
            "pub fn different_u32(x: u8) -> AtomicU32 { AtomicU32::new(x as u32) }\n"
            "pub fn load_u8(x: &AtomicU8) -> u8 { x.load(Ordering::Relaxed) }\n"
            "pub fn load_u8_again(x: &AtomicU8) -> u8 { x.load(Ordering::Relaxed) }\n"
            "pub fn load_i8(x: &AtomicI8) -> i8 { x.load(Ordering::Relaxed) }\n"
            "pub fn load_i8_again(x: &AtomicI8) -> i8 { x.load(Ordering::Relaxed) }\n"
            "pub fn load_u32(x: &AtomicU32) -> u32 { x.load(Ordering::Relaxed) }\n"
            "pub fn load_i32(x: &AtomicI32) -> i32 { x.load(Ordering::Relaxed) }\n"
            "pub fn bool_as_u8(x: &AtomicBool) -> u8 { x.load(Ordering::Relaxed) as u8 }\n"
            "pub fn load_bool(x: &AtomicBool) -> bool { x.load(Ordering::Relaxed) }\n"
            "pub fn store_bool(x: &AtomicBool, v: bool) { x.store(v, Ordering::Relaxed) }\n"
            "pub fn fetch_bool(x: &AtomicBool, v: bool) -> bool { x.fetch_xor(v, Ordering::Relaxed) }\n"
        )
        cache = {}
        first = self.compile_rows(
            source, with_context=True, cache=cache, include_external=True
        )
        second = self.compile_rows(
            source, with_context=True, cache=cache, include_external=True
        )
        by_name = {row["name"]: row for row in first if row.get("name")}
        for left, right, checked in (
            ("make_bool", "make_bool_again", 2),
            ("make_u8", "make_u8_again", 256),
            ("make_u32_from_u8", "make_u32_from_u8_again", 256),
            ("make_i8", "make_i8_again", 256),
            ("make_i32_from_i8", "make_i32_from_i8_again", 256),
            ("load_u8", "load_u8_again", 256),
            ("load_i8", "load_i8_again", 256),
        ):
            left_program = dict(
                by_name[left]["program"],
                context=by_name[left]["program"]["context"],
            )
            right_program = dict(
                by_name[right]["program"],
                context=by_name[right]["program"]["context"],
            )
            result = scalar.compare(left_program, right_program)
            if left.startswith("load_"):
                self.assertEqual(result["status"], "unknown")
                self.assertEqual(result["bounded"], {
                    "status": "equal", "checked": checked, "scope": ["atomic_snapshot"],
                    "atomic_assumption": ATOMIC_ASSUMPTION
                })
            else:
                self.assertEqual(result, {"status": "equal", "checked": checked})
        left_program = dict(
            by_name["make_u8"]["program"],
            context=by_name["make_u8"]["program"]["context"],
        )
        right_program = dict(
            by_name["different_u32"]["program"],
            context=by_name["different_u32"]["program"]["context"],
        )
        self.assertEqual(
            scalar.compare(left_program, right_program),
            {"status": "unknown", "reason": "different types", "checked": 0},
        )
        left_program = dict(
            by_name["bool_as_u8"]["program"],
            context=by_name["bool_as_u8"]["program"]["context"],
        )
        right_program = dict(
            by_name["load_u8"]["program"],
            context=by_name["load_u8"]["program"]["context"],
        )
        self.assertEqual(
            scalar.compare(left_program, right_program),
            {"status": "unknown", "reason": "different types", "checked": 0},
        )

        def external(rows, suffix):
            return next(
                row
                for row in rows
                if row.get("external") and row["external"].endswith(suffix)
            )

        new_first = external(first, "Atomic::<bool>::new")
        new_second = external(second, "Atomic::<bool>::new")
        load_first = external(first, "Atomic::<bool>::load")
        store_first = external(first, "Atomic::<bool>::store")
        fetch_first = external(first, "Atomic::<bool>::fetch_xor")
        self.assertEqual(new_first["effects"], [])
        self.assertEqual(load_first["effects"], ["external", "panic"])
        self.assertIsNone(store_first["program"])
        self.assertIsNone(fetch_first["program"])
        for ty, values in (
            ("u32", (0, 255, 2**32 - 1)),
            ("i32", (-(2**31), -1, 0, 2**31 - 1)),
        ):
            row = external(first, f"Atomic::<{ty}>::load")
            context = row["program"]["context"]
            for value in values:
                raw = scalar.encode(ty, value)
                self.assertEqual(
                    context.apply(row["def"], [raw, 0], time.monotonic() + 1), raw
                )
        load_context = load_first["program"]["context"]
        before = dict(cache)
        with self.assertRaises(ValueError):
            load_context.apply(load_first["def"], [0, 1], time.monotonic() + 1)
        self.assertEqual(cache, before)
        first_context = new_first["program"]["context"]
        second_context = new_second["program"]["context"]
        self.assertIsNotNone(first_context.cache_key(new_first["def"], [1]))
        self.assertIsNone(first_context.cache_key(load_first["def"], [0, 0]))
        self.assertEqual(
            first_context.apply(new_first["def"], [1], time.monotonic() + 1), 1
        )
        self.assertEqual(
            second_context.apply(new_second["def"], [1], time.monotonic() + 1), 1
        )
        self.assertGreater(second_context.cache_hits, 0)
        self.assertTrue(cache)

    def test_unsupported_diagnostics_identify_first_stage(self):
        rows = self.compile_rows("""
            unsafe extern "C" { fn external(x: u8) -> u8; }
            pub fn call(x: u8) -> u8 { unsafe { external(x) } }
            pub fn helper<T>(x: T) -> T { x }
            pub fn generic_call(x: u8) -> u8 { helper(x) }
            pub fn const_helper<const N: usize>(x: u8) -> u8 { x + N as u8 }
            pub fn const_call(x: u8) -> u8 { const_helper::<7>(x) }
            pub fn mixed_helper<'a, T>(x: u8) -> u8 where &'a u8: 'a { x }
            pub fn mixed_call(x: u8) -> u8 { mixed_helper::<u8>(x) }
        """)
        by_name = {row["name"]: row for row in rows}
        call = by_name["call"]
        self.assertIsNone(call["program"])
        self.assertEqual(call["unsupported"]["stage"], "call")
        self.assertIn("unavailable body", call["unsupported"]["operation"])
        self.assertIsNotNone(call["unsupported"]["block"])
        generic = by_name["generic_call"]
        self.assertEqual(generic["unsupported"]["stage"], "call")
        self.assertIn("substitutions", generic["unsupported"]["operation"])
        self.assertEqual(by_name["helper"]["unsupported"]["stage"], "input shape")
        const_call = by_name["const_call"]
        self.assertEqual(const_call["unsupported"]["stage"], "call")
        self.assertIn("const substitutions", const_call["unsupported"]["operation"])
        mixed = by_name["mixed_call"]
        self.assertEqual(mixed["unsupported"]["stage"], "call")
        self.assertIn("type substitutions", mixed["unsupported"]["operation"])

    def test_shared_primitive_references_are_evaluated(self):
        rows = self.compile_rows("""
            pub fn helper(x: &u8) -> u8 { *x }
            pub fn call(x: u8) -> u8 { helper(&x) }
        """, with_context=True)
        by_name = {row["name"]: row for row in rows}
        for name in ("helper", "call"):
            self.assertIsNotNone(by_name[name]["program"])
            self.assertIsNone(by_name[name]["unsupported"])
        reference = self.compile("pub fn call(x:u8)->u8{x}")["call"]
        result = scalar.compare(by_name["call"]["program"], reference)
        self.assertEqual(result["status"], "equal")
        self.assertEqual(result["checked"], 256)

    def test_bounded_shared_strings_are_evaluated(self):
        source = """
            pub fn constant(x: &str) -> u8 { 7 }
            pub fn other(x: &str) -> u8 { 7 }
            pub fn different(x: &str) -> u8 { 8 }
            pub fn short(x: &str) -> bool { x.len() <= 2 }
            pub fn always(_: &str) -> bool { true }
            pub fn constant_len(x: &str) -> usize { 1 }
            pub fn length(x: &str) -> usize { x.len() }
            pub fn empty(x: &str) -> bool { x.is_empty() }
            pub fn first(x: &str) -> u8 { if x.is_empty() { 0 } else { 1 } }
            pub fn bytes(x: &str) -> u8 { x.as_bytes()[0] }
        """
        rows = self.compile_rows(source, with_context=True, include_external=True)
        by_name = {row["name"]: row for row in rows if row.get("name")}
        for name in (
            "constant",
            "other",
            "different",
            "constant_len",
            "length",
            "empty",
            "first",
        ):
            self.assertIsNotNone(by_name[name]["program"], name)
            self.assertIsNone(by_name[name]["unsupported"], name)
        external = [row for row in rows if row.get("external")]
        self.assertTrue(external)

        def external_row(suffix):
            return next(row for row in external if row["external"].endswith(suffix))

        length_external = external_row("::len")
        empty_external = external_row("::is_empty")
        for row in (length_external, empty_external):
            self.assertIsNotNone(row["program"])
            self.assertEqual(row["effects"], [])
        unsupported = external_row("::as_bytes")
        self.assertIsNone(unsupported["program"])
        self.assertEqual(unsupported["effects"], [])
        constant = by_name["constant"]["program"]
        short = scalar.compare(by_name["short"]["program"], by_name["always"]["program"])
        self.assertEqual(short["status"], "unknown")
        self.assertEqual(short["bounded"]["checked"], 7)
        witness = scalar.compare(constant, by_name["different"]["program"])
        self.assertEqual(witness["status"], "different")
        self.assertEqual(witness["witness"], [""])
        self.assertEqual(
            scalar.compare(constant, by_name["other"]["program"])["bounded"],
            {"status": "equal", "checked": 7, "scope": ["bounded_strings"],
             "string_domains": STRING_DOMAINS},
        )
        self.assertEqual(
            scalar.compare(constant, by_name["different"]["program"])["bounded"],
            {
                "scope": ["bounded_strings"],
                "string_domains": STRING_DOMAINS,
                "status": "different",
                "witness": [""],
                "left": 7,
                "right": 8,
                "checked": 1,
            },
        )
        context = length_external["program"]["context"]
        for index, expected in enumerate([0, 1, 1, 2, 2, 2, 2]):
            self.assertEqual(
                context.apply(length_external["def"], [index], time.monotonic() + 1),
                expected,
            )
        empty_context = empty_external["program"]["context"]
        for index, expected in enumerate([1, 0, 0, 0, 0, 0, 0]):
            self.assertEqual(
                empty_context.apply(empty_external["def"], [index], time.monotonic() + 1),
                expected,
            )
        self.assertEqual(
            scalar.compare(
                by_name["length"]["program"], by_name["constant_len"]["program"]
            )["bounded"],
            {
                "scope": ["bounded_strings"],
                "string_domains": STRING_DOMAINS,
                "status": "different",
                "witness": [""],
                "left": 0,
                "right": 1,
                "checked": 1,
            },
        )
        legacy = dict(constant)
        legacy["inputs"] = [{"reference": {"string": {}}}]
        self.assertEqual(
            scalar.compare(legacy, constant),
            {"status": "unknown", "reason": "invalid string shape", "checked": 0},
        )
        string_shape = {
            "reference": {"string": {"alphabet": ["a", "b"], "max_len": 2}}
        }
        malformed_term = {
            "inputs": [string_shape, string_shape],
            "result": "bool",
            "blocks": [
                [
                    [],
                    [
                        "string",
                        "starts_with",
                        [],
                        [["read", [1, []]], ["read", [2, []]]],
                        [0, []],
                        1,
                    ],
                ],
                [[], ["return"]],
            ],
        }
        self.assertEqual(
            scalar.compare(malformed_term, malformed_term),
            {
                "status": "unknown",
                "reason": "ValueError: invalid string shape",
                "checked": 0,
            },
        )
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            native = root / "native.rs"
            native.write_text(
                source
                + """
fn main() {
    let expected = [0, 1, 1, 2, 2, 2, 2];
    for (index, value) in ["", "a", "b", "aa", "ab", "ba", "bb"].iter().enumerate() {
        assert_eq!(constant(value), 7);
        assert_eq!(other(value), 7);
        assert_eq!(different(value), 8);
        assert_eq!(constant_len(value), 1);
        assert_eq!(length(value), expected[index]);
        assert_eq!(empty(value), index == 0);
        assert_eq!(first(value), if index == 0 { 0 } else { 1 });
    }
}
"""
            )
            binary = root / "native"
            subprocess.run(
                [shutil.which("rustc"), str(native), "-o", str(binary)],
                check=True,
                capture_output=True,
            )
            subprocess.run([str(binary)], check=True, capture_output=True)

    def test_string_summaries_use_shared_reuse(self):
        cache = {}
        source = "pub fn length(x: &str) -> usize { x.len() }\n"
        first = self.compile_rows(
            source, with_context=True, cache=cache, include_external=True
        )
        second = self.compile_rows(
            source, with_context=True, cache=cache, include_external=True
        )

        def string_row(rows):
            return next(
                row
                for row in rows
                if row.get("external") and row["external"].endswith("::len")
            )

        first_row = string_row(first)
        second_row = string_row(second)
        first_context = first_row["program"]["context"]
        second_context = second_row["program"]["context"]
        self.assertIsNotNone(first_context.cache_key(first_row["def"], [0]))
        self.assertEqual(
            first_context.apply(first_row["def"], [0], time.monotonic() + 1), 0
        )
        self.assertEqual(
            second_context.apply(second_row["def"], [0], time.monotonic() + 1), 0
        )
        self.assertGreater(second_context.cache_hits, 0)
        self.assertTrue(cache)

    def test_guarded_string_predicates(self):
        source = """
            pub fn starts(x: &str, prefix: &str) -> bool { x.starts_with(prefix) }
            pub fn ends(x: &str, suffix: &str) -> bool { x.ends_with(suffix) }
            pub fn contains(x: &str, needle: &str) -> bool { x.contains(needle) }
            pub fn bad(x: &str) -> bool { x.starts_with('a') }
            pub fn bad_contains(x: &str) -> bool { x.contains('a') }
        """
        rows = self.compile_rows(source)
        by_name = {row["name"]: row for row in rows}
        for name in ("starts", "ends", "contains"):
            self.assertIsNotNone(by_name[name]["program"], name)
            self.assertIsNone(by_name[name]["unsupported"], name)
        for name in ("bad", "bad_contains"):
            self.assertIsNone(by_name[name]["program"])
            self.assertEqual(by_name[name]["unsupported"]["stage"], "call")
            self.assertIn("type substitutions", by_name[name]["unsupported"]["operation"])
        shape = by_name["starts"]["program"]["inputs"][0]["reference"]
        values = scalar.string_values(shape)
        for name, method in (
            ("starts", "starts_with"),
            ("ends", "ends_with"),
            ("contains", "contains"),
        ):
            program = by_name[name]["program"]
            for left_index, left in enumerate(values):
                for right_index, right in enumerate(values):
                    if method == "starts_with":
                        expected = int(left.startswith(right))
                    elif method == "ends_with":
                        expected = int(left.endswith(right))
                    else:
                        expected = int(right in left)
                    self.assertEqual(
                        scalar.run(program, [left_index, right_index], time.monotonic() + 1),
                        expected,
                    )
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            native = root / "native.rs"
            native.write_text(
                source
                + """
fn main() {
    let values = ["", "a", "b", "aa", "ab", "ba", "bb"];
    for left in values {
        for right in values {
            assert_eq!(starts(left, right), left.starts_with(right));
            assert_eq!(ends(left, right), left.ends_with(right));
            assert_eq!(contains(left, right), left.contains(right));
        }
    }
}
"""
            )
            binary = root / "native"
            subprocess.run(
                [shutil.which("rustc"), str(native), "-o", str(binary)],
                check=True,
                capture_output=True,
            )
            subprocess.run([str(binary)], check=True, capture_output=True)

    def test_lifetime_only_substitutions_are_evaluated(self):
        rows = self.compile_rows("""
            pub fn helper<'a>(x: u8) -> u8 where &'a u8: 'a { x }
            pub fn call(x: u8) -> u8 { helper(x) }
        """, with_context=True)
        by_name = {row["name"]: row for row in rows}
        for name in ("helper", "call"):
            self.assertIsNotNone(by_name[name]["program"])
            self.assertIsNone(by_name[name]["unsupported"])
        reference = self.compile("pub fn call(x:u8)->u8{x}")["call"]
        result = scalar.compare(by_name["call"]["program"], reference)
        self.assertEqual(result["status"], "equal")
        self.assertEqual(result["checked"], 256)
        self.assertEqual(
            by_name["call"]["calls"][0]["args"],
            "Binder { value: ['{erased}], bound_vars: [] }",
        )

    def test_guarded_token_shapes_are_evaluated(self):
        rows = self.compile_rows("""
            use core::marker::PhantomData;
            trait PeripheralType: Copy + Sized {}
            #[derive(Clone, Copy)] struct Pin;
            impl PeripheralType for Pin {}
            #[derive(Clone, Copy)] struct Byte(u8);
            impl PeripheralType for Byte {}
            struct Peri<'a, T: PeripheralType> {
                inner: T,
                _lifetime: PhantomData<&'a mut T>,
            }
            struct Marker<T>(PhantomData<T>);
            pub fn marker<T>(_: Marker<T>) -> u8 { 0 }
            pub fn generic<'a, T: PeripheralType>(_: Peri<'a, T>) -> u8 { 0 }
            pub fn concrete(_: Peri<'static, Pin>) -> u8 { 0 }
            pub fn concrete_other<'b>(_: Peri<'b, Pin>) -> u8 { 0 }
            pub fn non_zst(p: Peri<'static, Byte>) -> u8 { p.inner.0 }
            pub enum Void {}
            pub struct WithVoid(Void);
            pub fn uninhabited(_: WithVoid) -> u8 { 0 }
            pub fn marker_u8(_: Marker<u8>) -> u8 { 0 }
            pub fn marker_u16(_: Marker<u16>) -> u8 { 0 }
            pub fn make() -> Marker<u8> { Marker(PhantomData) }
            pub fn identity(x: Marker<u8>) -> Marker<u8> { x }
        """)
        by_name = {row["name"]: row for row in rows}
        for name in (
            "marker",
            "concrete",
            "concrete_other",
            "marker_u8",
            "marker_u16",
            "make",
            "identity",
            "non_zst",
        ):
            self.assertIsNotNone(by_name[name]["program"])
            self.assertIsNone(by_name[name]["unsupported"])
        for name in ("generic", "uninhabited"):
            self.assertIsNone(by_name[name]["program"])
            self.assertEqual(by_name[name]["unsupported"]["stage"], "input shape")
        self.assertEqual(
            scalar.compare(by_name["marker"]["program"], by_name["marker"]["program"]),
            {"status": "equal", "checked": 1},
        )
        for name in ("make", "identity"):
            self.assertEqual(
                scalar.compare(by_name[name]["program"], by_name[name]["program"]),
                {"status": "equal", "checked": 1},
            )
        self.assertEqual(
            scalar.compare(by_name["non_zst"]["program"], by_name["non_zst"]["program"]),
            {"status": "equal", "checked": 256},
        )
        self.assertEqual(
            scalar.compare(
                by_name["concrete"]["program"], by_name["concrete_other"]["program"]
            ),
            {"status": "equal", "checked": 1},
        )
        self.assertEqual(
            by_name["concrete"]["program"]["inputs"],
            by_name["concrete_other"]["program"]["inputs"],
        )
        self.assertNotEqual(
            by_name["marker_u8"]["program"]["inputs"],
            by_name["marker_u16"]["program"]["inputs"],
        )
        different = scalar.compare(
            by_name["marker_u8"]["program"], by_name["marker_u16"]["program"]
        )
        self.assertEqual(different["status"], "unknown")
        self.assertEqual(different["reason"], "different types")

    def test_scalar_record_shapes_are_evaluated(self):
        rows = self.compile_rows("""
            struct Byte(u8);
            pub fn read(x: Byte) -> u8 { x.0 }
            pub fn make(x: u8) -> Byte { Byte(x) }
            pub fn make_again(x: u8) -> Byte { Byte(x) }
            pub fn identity(x: Byte) -> Byte { x }
            pub fn ref_read(x: &Byte) -> u8 { x.0 }
            struct Other(u8);
            pub fn other(x: Other) -> u8 { x.0 }
            struct Generic<T>(T);
            pub fn concrete_generic(x: Generic<u8>) -> u8 { x.0 }
            pub fn generic<T>(x: Generic<T>) -> u8 { 0 }
            pub fn make_generic(x: u8) -> Generic<u8> { Generic(x) }
            pub fn make_generic_again(x: u8) -> Generic<u8> { Generic(x) }
            struct Hertz(pub u32);
            pub fn hertz(x: Hertz) -> u32 { x.0 }
        """)
        by_name = {row["name"]: row for row in rows}
        for name in (
            "read",
            "make",
            "make_again",
            "identity",
            "ref_read",
            "hertz",
            "concrete_generic",
            "make_generic",
            "make_generic_again",
        ):
            self.assertIsNotNone(by_name[name]["program"])
            self.assertIsNone(by_name[name]["unsupported"])
        self.assertIsNone(by_name["generic"]["program"])
        self.assertEqual(by_name["generic"]["unsupported"]["stage"], "input shape")
        for name in ("read", "identity", "ref_read"):
            self.assertEqual(
                scalar.compare(by_name[name]["program"], by_name[name]["program"]),
                {"status": "equal", "checked": 256},
            )
        self.assertEqual(
            scalar.compare(by_name["make"]["program"], by_name["make_again"]["program"]),
            {"status": "equal", "checked": 256},
        )
        self.assertEqual(
            scalar.compare(
                by_name["concrete_generic"]["program"],
                by_name["concrete_generic"]["program"],
            ),
            {"status": "equal", "checked": 256},
        )
        self.assertEqual(
            scalar.compare(
                by_name["make_generic"]["program"],
                by_name["make_generic_again"]["program"],
            ),
            {"status": "equal", "checked": 256},
        )
        different = scalar.compare(by_name["read"]["program"], by_name["other"]["program"])
        self.assertEqual(different["status"], "unknown")
        self.assertEqual(different["reason"], "different types")

    def test_local_adt_identity_survives_revision_changes(self):
        base = self.compile_rows(
            "pub struct Marker;\n"
            "pub fn identity(x: Marker) -> u8 { 0 }\n"
            "struct Byte(u8);\n"
            "pub fn read(x: Byte) -> u8 { x.0 }\n"
            "#[repr(u8)] pub enum Mode { Low, High }\n"
            "pub fn mode(x: Mode) -> u8 { match x { Mode::Low => 0, Mode::High => 1 } }\n"
        )
        head = self.compile_rows(
            "pub struct Marker;\n"
            "pub fn identity(x: Marker) -> u8 { 0 }\n"
            "struct Byte(u8);\n"
            "pub fn read(x: Byte) -> u8 { x.0 }\n"
            "#[repr(u8)] pub enum Mode { Low, High }\n"
            "pub fn mode(x: Mode) -> u8 { match x { Mode::Low => 0, Mode::High => 1 } }\n"
            "pub fn changed() -> u8 { 1 }\n"
        )
        changed = self.compile_rows(
            "use core::marker::PhantomData;\n"
            "pub struct Marker(PhantomData<u8>);\n"
            "pub fn identity(x: Marker) -> u8 { 0 }\n"
        )
        base_programs = {row["name"]: row["program"] for row in base if row.get("name")}
        head_programs = {row["name"]: row["program"] for row in head if row.get("name")}
        changed_programs = {
            row["name"]: row["program"] for row in changed if row.get("name")
        }
        for name, checked in (("identity", 1), ("read", 256), ("mode", 2)):
            self.assertEqual(
                scalar.compare(base_programs[name], head_programs[name]),
                {"status": "equal", "checked": checked},
                name,
            )
        self.assertEqual(
            scalar.compare(base_programs["identity"], changed_programs["identity"]),
            {"status": "unknown", "reason": "different types", "checked": 0},
        )

    def test_legacy_token_rows_remain_open(self):
        legacy = {
            "inputs": [{"token": "fixture::Marker::Marker"}],
            "result": "u8",
        }
        other_legacy = {
            "inputs": [{"token": "fixture::Marker::Marker"}],
            "result": "u8",
        }
        fielded = {
            "inputs": [
                {
                    "token": "fixture::Marker::Marker",
                    "fields": [
                        {"token": "core::marker::PhantomData", "fields": []}
                    ],
                }
            ],
            "result": "u8",
        }
        for right in (legacy, other_legacy, fielded):
            self.assertEqual(
                scalar.compare(legacy, right),
                {"status": "unknown", "reason": "incomplete token shape", "checked": 0},
            )

    def test_reference_returns_require_provenance(self):
        rows = self.compile_rows("""
            #[repr(u8)] pub enum One { A = 7 }
            pub fn a(x: &(One, One)) -> &One { &x.0 }
            pub fn b(x: &(One, One)) -> &One { &x.1 }
            pub fn caller(x: &(One, One)) -> u8 { let _ = a(x); 0 }
        """)
        by_name = {row["name"]: row for row in rows}
        for name in ("a", "b"):
            self.assertIsNone(by_name[name]["program"])
            self.assertEqual(
                by_name[name]["unsupported"],
                {
                    "stage": "return shape",
                    "operation": "reference in return value",
                    "block": None,
                    "statement": None,
                },
            )
        self.assertIsNone(by_name["caller"]["program"])
        self.assertEqual(
            by_name["caller"]["unsupported"],
            {
                "stage": "return destination",
                "operation": "reference in return destination",
                "block": 0,
                "statement": None,
            },
        )

    def test_nested_enum_references_keep_type_depth(self):
        programs = self.compile("""
            #[repr(u8)] pub enum Mode { Low, High }
            pub fn one<'a>(x: &'a Mode) -> u8 { 0 }
            pub fn two<'a>(x: &'a &'a Mode) -> u8 { 0 }
        """)
        self.assertNotEqual(programs["one"]["inputs"], programs["two"]["inputs"])
        result = scalar.compare(programs["one"], programs["two"])
        self.assertEqual(result["status"], "unknown")
        self.assertEqual(result["reason"], "different types")
        self.assertEqual(result["checked"], 0)

    def test_mutable_reference_call_destination_is_unsupported(self):
        rows = self.compile_rows("""
            #[allow(static_mut_refs)] pub fn make() -> &'static mut u8 {
                static mut X: u8 = 0;
                unsafe { &mut X }
            }
            pub fn caller() -> u8 { let _ = make(); 0 }
        """)
        by_name = {row["name"]: row for row in rows}
        self.assertIsNone(by_name["make"]["program"])
        self.assertEqual(
            by_name["make"]["unsupported"],
            {
                "stage": "return shape",
                "operation": "return type &mut u8",
                "block": None,
                "statement": None,
            },
        )
        self.assertIsNone(by_name["caller"]["program"])
        self.assertEqual(
            by_name["caller"]["unsupported"],
            {
                "stage": "return destination",
                "operation": "destination type &mut u8",
                "block": 0,
                "statement": None,
            },
        )

    def test_first_unsupported_location_is_stable(self):
        rows = self.compile_rows("""
            pub fn helper(x: &mut u8) -> u8 { *x }
            pub fn call(mut x: u8) -> u8 { helper(&mut x) }
            pub struct Peri<'a, T>(&'a T);
            pub fn peri_helper<'a, T>(x: Peri<'a, T>) -> u8 { 0 }
        """)
        by_name = {row["name"]: row for row in rows}
        self.assertEqual(
            by_name["helper"]["unsupported"],
            {
                "stage": "input shape",
                "operation": "argument 0: &mut u8",
                "block": None,
                "statement": None,
            },
        )
        self.assertEqual(
            by_name["peri_helper"]["unsupported"],
            {
                "stage": "input shape",
                "operation": "argument 0: Peri<'_, T>",
                "block": None,
                "statement": None,
            },
        )
        self.assertEqual(
            by_name["call"]["unsupported"],
            {
                "stage": "projection",
                "operation": "destination type &mut u8",
                "block": 0,
                "statement": 0,
            },
        )

    def test_nested_cross_crate_call_and_missing_body(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            helper = root / "helper.rs"
            helper.write_text(
                "pub fn inner<'a>(x:u8)->u8 where &'a u8: 'a {x^1}\n"
                "pub fn outer(x:u8)->u8{inner(x)}\n"
            )
            helper_facts = root / "helper-facts"
            helper_facts.mkdir()
            library = root / "libhelper.rlib"
            env = dict(
                os.environ, CIRCUIT_FACTS=str(helper_facts), RUSTC_BOOTSTRAP="1"
            )
            subprocess.run(
                [
                    str(DRIVER.resolve()),
                    shutil.which("rustc"),
                    "--crate-name",
                    "helper",
                    "--crate-type",
                    "lib",
                    "--edition=2024",
                    "--emit=link",
                    "-Zalways-encode-mir",
                    "-Awarnings",
                    "-o",
                    str(library),
                    str(helper),
                ],
                env=env,
                check=True,
                capture_output=True,
            )
            caller = root / "caller.rs"
            caller.write_text("pub fn call(x:u8)->u8{helper::outer(x)}\n")
            caller_facts = root / "caller-facts"
            caller_facts.mkdir()
            env = dict(os.environ, CIRCUIT_FACTS=str(caller_facts), RUSTC_BOOTSTRAP="1")
            subprocess.run(
                [
                    str(DRIVER.resolve()),
                    shutil.which("rustc"),
                    "--crate-name",
                    "caller",
                    "--crate-type",
                    "lib",
                    "--edition=2024",
                    "--emit=metadata",
                    "-Awarnings",
                    "-o",
                    str(root / "caller.rmeta"),
                    "--extern",
                    f"helper={library}",
                    str(caller),
                ],
                env=env,
                check=True,
                capture_output=True,
            )
            rows = [
                json.loads(line)
                for path in caller_facts.glob("*.jsonl")
                for line in path.read_text().splitlines()
            ]
            caller_row = next(row for row in rows if row.get("name") == "call")
            from composition import Context

            context = Context(caller_facts)
            reference = self.compile("pub fn call(x:u8)->u8{x^1}")["call"]
            program = dict(caller_row["program"], context=context)
            self.assertEqual(scalar.compare(program, reference)["status"], "equal")
            self.assertEqual(scalar.compare(program, reference)["status"], "equal")
            self.assertGreater(context.reused, 0)
            inner_def = next(
                row["def"] for row in rows if row.get("external") == "helper::inner"
            )
            missing = Context(caller_facts)
            missing.programs.pop(inner_def)
            self.assertEqual(
                scalar.compare(dict(caller_row["program"], context=missing), reference)[
                    "status"
                ],
                "unknown",
            )

    def test_cross_build_proof_reuse_checks_environment_and_dependencies(self):
        from composition import Context

        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)

            def build(name, source):
                folder = root / name
                folder.mkdir()
                (folder / "fixture.rs").write_text(source)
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
                        str(folder / "fixture.rmeta"),
                        str(folder / "fixture.rs"),
                    ],
                    env=dict(os.environ, CIRCUIT_FACTS=str(folder)),
                    check=True,
                    capture_output=True,
                )
                rows = [
                    json.loads(line)
                    for path in folder.glob("*.jsonl")
                    for line in path.read_text().splitlines()
                ]
                return folder, {row["name"]: row for row in rows if "name" in row}

            base = build(
                "base",
                "pub fn inner(x:u8)->u8{x^1}\n"
                "pub fn outer(x:u8)->u8{inner(x)}\n"
                "pub fn caller(x:u8)->u8{outer(x)}\n",
            )
            changed_outer = build(
                "changed-outer",
                "pub fn inner(x:u8)->u8{x^1}\n"
                "pub fn outer(x:u8)->u8{inner(x)^1}\n"
                "pub fn caller(x:u8)->u8{outer(x)}\n",
            )
            changed_inner = build(
                "changed-inner",
                "pub fn inner(x:u8)->u8{x^2}\n"
                "pub fn outer(x:u8)->u8{inner(x)}\n"
                "pub fn caller(x:u8)->u8{outer(x)}\n",
            )
            environment = {
                "features": [],
                "language_features": [],
                "cfg": [],
                "target": ["host"],
                "rustc": ["one"],
                "driver": ["one"],
                "options": ["one"],
            }

            def compare(left, right, cache, left_environment=environment, right_environment=environment):
                left_context = Context(
                    left[0], cache=cache, environment=left_environment
                )
                right_context = Context(
                    right[0], cache=cache, environment=right_environment
                )
                left_program = dict(left[1]["caller"]["program"], context=left_context)
                right_program = dict(
                    right[1]["caller"]["program"], context=right_context
                )
                return (
                    scalar.compare(left_program, right_program),
                    left_context,
                    right_context,
                )

            clean, _, clean_context = compare(base, base, None)
            self.assertEqual(clean, {"status": "equal", "checked": 256})
            self.assertEqual(clean_context.cache_hits, 0)
            cache = {}
            primed, _, _ = compare(base, base, cache)
            self.assertEqual(primed["status"], "equal")
            warm, _, warm_context = compare(base, base, cache)
            self.assertEqual(warm, {"status": "equal", "checked": 256})
            self.assertGreater(warm_context.cache_hits, 0)
            for changed, left, right in (
                (changed_outer, 1, 0),
                (changed_inner, 1, 2),
            ):
                result, _, _ = compare(base, changed, cache)
                self.assertEqual(result["status"], "different")
                self.assertEqual(result["witness"], [0])
                self.assertEqual((result["left"], result["right"]), (left, right))
            automatic_cache = {}
            automatic_left = Context(base[0], cache=automatic_cache)
            automatic_right = Context(changed_inner[0], cache=automatic_cache)
            self.assertIsNotNone(automatic_left.environment)
            self.assertIsNotNone(automatic_right.environment)
            automatic_result = scalar.compare(
                dict(base[1]["caller"]["program"], context=automatic_left),
                dict(changed_inner[1]["caller"]["program"], context=automatic_right),
            )
            self.assertEqual(automatic_result["status"], "different")
            self.assertEqual(automatic_result["witness"], [0])
            self.assertEqual(automatic_right.cache_hits, 0)
            identical = build(
                "identical",
                "pub fn inner(x:u8)->u8{x^1}\n"
                "pub fn outer(x:u8)->u8{inner(x)}\n"
                "pub fn caller(x:u8)->u8{outer(x)}\n",
            )
            identical_cache = {}
            identical_left = Context(base[0], cache=identical_cache)
            identical_right = Context(identical[0], cache=identical_cache)
            self.assertIsNotNone(identical_left.environment)
            self.assertIsNotNone(identical_right.environment)
            identical_result = scalar.compare(
                dict(base[1]["caller"]["program"], context=identical_left),
                dict(identical[1]["caller"]["program"], context=identical_right),
            )
            self.assertEqual(identical_result, {"status": "equal", "checked": 256})
            self.assertGreater(identical_right.cache_hits, 0)
            for field in (
                "features",
                "language_features",
                "cfg",
                "target",
                "rustc",
                "driver",
                "options",
            ):
                changed_environment = dict(environment)
                changed_environment[field] = ["changed"]
                result, _, context = compare(
                    base, base, cache, environment, changed_environment
                )
                self.assertEqual(result, {"status": "equal", "checked": 256})
                self.assertEqual(context.cache_hits, 0)
            missing_environment = dict(environment)
            missing_environment.pop("target")
            result, _, context = compare(
                base, base, cache, environment, missing_environment
            )
            self.assertEqual(result, {"status": "equal", "checked": 256})
            self.assertEqual(context.cache_hits, 0)
            for field in (
                "features",
                "language_features",
                "cfg",
                "target",
                "rustc",
                "driver",
                "options",
            ):
                missing_environment = dict(environment)
                missing_environment.pop(field)
                missing_context = Context(
                    base[0], cache=cache, environment=missing_environment
                )
                self.assertIsNone(missing_context.environment)
                invalid_environment = dict(environment)
                invalid_environment[field] = None
                invalid_context = Context(
                    base[0], cache=cache, environment=invalid_environment
                )
                self.assertIsNone(invalid_context.environment)

    def test_cross_crate_substitutions_are_not_imported(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            helper = root / "helper.rs"
            helper.write_text(
                "pub fn type_helper<T>(x:u8)->u8{x}\n"
                "pub fn const_helper<const N:usize>(x:u8)->u8{x}\n"
                "pub fn both_helper<'a,T,const N:usize>(x:u8)->u8 where &'a u8:'a{x}\n"
            )
            helper_facts = root / "helper-facts"
            helper_facts.mkdir()
            library = root / "libhelper.rlib"
            env = dict(
                os.environ, CIRCUIT_FACTS=str(helper_facts), RUSTC_BOOTSTRAP="1"
            )
            subprocess.run(
                [
                    str(DRIVER.resolve()),
                    shutil.which("rustc"),
                    "--crate-name",
                    "helper",
                    "--crate-type",
                    "lib",
                    "--edition=2024",
                    "--emit=link",
                    "-Zalways-encode-mir",
                    "-Awarnings",
                    "-o",
                    str(library),
                    str(helper),
                ],
                env=env,
                check=True,
                capture_output=True,
            )
            caller = root / "caller.rs"
            caller.write_text(
                "pub fn type_call(x:u8)->u8{helper::type_helper::<u8>(x)}\n"
                "pub fn const_call(x:u8)->u8{helper::const_helper::<7>(x)}\n"
                "pub fn both_call(x:u8)->u8{helper::both_helper::<u8,7>(x)}\n"
            )
            caller_facts = root / "caller-facts"
            caller_facts.mkdir()
            env = dict(os.environ, CIRCUIT_FACTS=str(caller_facts), RUSTC_BOOTSTRAP="1")
            subprocess.run(
                [
                    str(DRIVER.resolve()),
                    shutil.which("rustc"),
                    "--crate-name",
                    "caller",
                    "--crate-type",
                    "lib",
                    "--edition=2024",
                    "--emit=metadata",
                    "-Awarnings",
                    "-o",
                    str(root / "caller.rmeta"),
                    "--extern",
                    f"helper={library}",
                    str(caller),
                ],
                env=env,
                check=True,
                capture_output=True,
            )
            rows = [
                json.loads(line)
                for path in caller_facts.glob("*.jsonl")
                for line in path.read_text().splitlines()
            ]
            by_name = {row["name"]: row for row in rows if "name" in row}
            reference = self.compile("pub fn call(x:u8)->u8{x}")["call"]
            for name, operation in (
                ("type_call", "type substitutions"),
                ("const_call", "const substitutions"),
                ("both_call", "type and const substitutions"),
            ):
                row = by_name[name]
                self.assertIsNone(row["program"])
                self.assertEqual(row["unsupported"]["stage"], "call")
                self.assertIn(operation, row["unsupported"]["operation"])
                self.assertEqual(
                    scalar.compare(row["program"], reference)["status"], "unknown"
                )
            self.assertFalse([row for row in rows if row.get("external")])

    def test_unsupported_external_callee_is_exported(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            helper = root / "helper.rs"
            helper.write_text(
                'unsafe extern "C" { fn external(x:u8)->u8; }\n'
                "pub fn helper(x:u8)->u8 { unsafe { external(x) } }\n"
            )
            helper_facts = root / "helper-facts"
            helper_facts.mkdir()
            library = root / "libhelper.rlib"
            env = dict(
                os.environ, CIRCUIT_FACTS=str(helper_facts), RUSTC_BOOTSTRAP="1"
            )
            subprocess.run(
                [
                    str(DRIVER.resolve()),
                    shutil.which("rustc"),
                    "--crate-name",
                    "helper",
                    "--crate-type",
                    "lib",
                    "--edition=2024",
                    "--emit=link",
                    "-Zalways-encode-mir",
                    "-Awarnings",
                    "-o",
                    str(library),
                    str(helper),
                ],
                env=env,
                check=True,
                capture_output=True,
            )
            caller = root / "caller.rs"
            caller.write_text("pub fn call(x:u8)->u8{helper::helper(x)}\n")
            caller_facts = root / "caller-facts"
            caller_facts.mkdir()
            env = dict(os.environ, CIRCUIT_FACTS=str(caller_facts), RUSTC_BOOTSTRAP="1")
            subprocess.run(
                [
                    str(DRIVER.resolve()),
                    shutil.which("rustc"),
                    "--crate-name",
                    "caller",
                    "--crate-type",
                    "lib",
                    "--edition=2024",
                    "--emit=metadata",
                    "-Awarnings",
                    "-o",
                    str(root / "caller.rmeta"),
                    "--extern",
                    f"helper={library}",
                    str(caller),
                ],
                env=env,
                check=True,
                capture_output=True,
            )
            rows = [
                json.loads(line)
                for path in caller_facts.glob("*.jsonl")
                for line in path.read_text().splitlines()
            ]
            caller_row = next(row for row in rows if row.get("name") == "call")
            external_row = next(
                row for row in rows if row.get("external") == "helper::helper"
            )
            self.assertIsNotNone(caller_row["program"])
            self.assertIsNone(caller_row["unsupported"])
            self.assertIsNone(external_row["program"])
            self.assertEqual(external_row["unsupported"]["stage"], "call")
            self.assertIn("unavailable body", external_row["unsupported"]["operation"])
            self.assertEqual(caller_row["calls"][0]["id"], external_row["def"])
            from composition import Context

            context = Context(caller_facts, cache={})
            self.assertIsNotNone(context.environment)
            self.assertIsNone(context.cache_key(caller_row["def"], [0]))

    def test_generic_instantiations_keep_distinct_diagnostics(self):
        rows = self.compile_rows("""
            pub fn helper<T>(x: T) -> T { x }
            pub fn call_u8(x: u8) -> u8 { helper(x) }
            pub fn call_u16(x: u16) -> u16 { helper(x) }
        """)
        by_name = {row["name"]: row for row in rows}
        first, second = by_name["call_u8"], by_name["call_u16"]
        self.assertIsNone(first["program"])
        self.assertIsNone(second["program"])
        self.assertNotEqual(first["calls"][0]["args"], second["calls"][0]["args"])
        for row in (first, second):
            self.assertEqual(row["unsupported"]["stage"], "call")
            self.assertIn("type substitutions", row["unsupported"]["operation"])
        self.assertEqual(scalar.compare(first["program"], second["program"])["status"], "unknown")

    def test_changed_variant_set_is_unknown(self):
        a = self.compile(
            "pub enum E { A, B } pub fn f(x: E) -> u8 { match x { E::A => 1, E::B => 2 } }"
        )
        b = self.compile(
            "pub enum E { A, B, C } pub fn f(x: E) -> u8 { match x { E::A => 1, E::B => 2, E::C => 3 } }"
        )
        self.assertEqual(scalar.compare(a["f"], b["f"])["status"], "unknown")


class CompositionTests(unittest.TestCase):
    def test_driver_envelopes_require_matching_compilations(self):
        from composition import driver_environment

        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            compilations = {
                "fixture-1": {"fixture"},
                "fixture-2": {"fixture"},
            }

            def write(folder, pid, options):
                folder.mkdir(exist_ok=True)
                (folder / f"circuit-environment-fixture-{pid}.json").write_text(
                    json.dumps(
                        {
                            "schema": 1,
                            "crate": "fixture",
                            "features": [],
                            "language_features": [],
                            "cfg": [],
                            "target": "host",
                            "rustc": "one",
                            "driver": "one",
                            "options": options,
                        }
                    )
                )

            first = root / "first"
            second = root / "second"
            write(first, 1, "b")
            write(first, 2, "a")
            write(second, 1, "a")
            write(second, 2, "b")
            first_environment = driver_environment(first, compilations)
            second_environment = driver_environment(second, compilations)
            self.assertIsNotNone(first_environment)
            self.assertEqual(first_environment, second_environment)
            (first / "circuit-environment-fixture-2.json").unlink()
            self.assertIsNone(driver_environment(first, compilations))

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
            metadata = list(root.glob("circuit-environment-*.json"))
            self.assertEqual(len(metadata), 1)
            envelope = json.loads(metadata[0].read_text())
            self.assertEqual(envelope["schema"], 1)
            self.assertTrue(
                {
                    "features",
                    "language_features",
                    "cfg",
                    "target",
                    "rustc",
                    "driver",
                    "options",
                }.issubset(envelope)
            )
            external = next(
                json.loads(line)
                for path in root.glob("*.jsonl")
                for line in path.read_text().splitlines()
                if "external" in json.loads(line)
            )
            self.assertEqual(external["effects"], [])
            effect_context = Context(root, cache={})
            effect_context.rows[external["def"]]["effects"] = ["external"]
            self.assertIsNone(effect_context.cache_key(row["def"], [0]))
            cache = {}
            shared = Context(root, cache=cache)
            self.assertIsNotNone(shared.environment)
            self.assertEqual(
                scalar.compare(dict(row["program"], context=shared), reference)[
                    "status"
                ],
                "equal",
            )
            self.assertTrue(cache)
            warm = Context(root, cache=cache)
            self.assertEqual(
                scalar.compare(dict(row["program"], context=warm), reference)[
                    "status"
                ],
                "equal",
            )
            self.assertGreater(warm.cache_hits, 0)
            envelope["options"] = "changed"
            metadata[0].write_text(json.dumps(envelope))
            changed_context = Context(root, cache=cache)
            self.assertNotEqual(changed_context.environment, shared.environment)
            self.assertEqual(
                scalar.compare(dict(row["program"], context=changed_context), reference)[
                    "status"
                ],
                "equal",
            )
            self.assertEqual(changed_context.cache_hits, 0)
            for path in metadata:
                path.unlink()
            without_metadata = Context(root, cache=cache)
            self.assertIsNone(without_metadata.environment)
            self.assertEqual(without_metadata.cache_hits, 0)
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
