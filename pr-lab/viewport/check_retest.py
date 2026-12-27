#!/usr/bin/env python3
"""Probe the four retest examples against the pinned Ratatui source."""
import os
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
SCRATCH = ROOT / ".tools/pr-lab/viewport"
REPO = ROOT / ".tools/pr-lab/retest/ratatui"
SHA = "b599254609911b51b5a187f0600968c229c613bb"
FILE = "ratatui-core/src/terminal/resize.rs"
MARKER = "    use crate::terminal::{Terminal, TerminalOptions, Viewport};"
PROBE = r"""
    #[test]
    fn retest_viewport_examples() {
        extern crate std;
        fn setup(screen: u16, width: u16, height: u16, top: u16) -> Terminal<TestBackend> {
            let mut backend = TestBackend::new(width, screen);
            backend.set_cursor_position(Position::new(0, top)).unwrap();
            Terminal::with_options(backend, TerminalOptions {
                viewport: Viewport::Inline(height),
            }).unwrap()
        }
        fn report(id: u16, step: u16, t: &Terminal<TestBackend>) {
            std::println!("VIEWCHECK {id} step={step} area={:?} cursor={:?} known={:?}",
                t.viewport_area, t.backend().cursor_position(), t.last_known_cursor_pos);
        }
        // 8: previously fitting viewport, then shrink the screen.
        let mut t = setup(12, 8, 3, 9);
        t.set_cursor_position(Position::new(0, 9)).unwrap();
        t.backend_mut().resize(8, 10);
        report(8, 0, &t);
        t.resize(Rect::new(0, 0, 8, 10)).unwrap();
        report(8, 1, &t);
        // 20: top 6 and cursor 8 must be established before shrinking to 9.
        let mut t = setup(11, 8, 5, 6);
        t.set_cursor_position(Position::new(0, 8)).unwrap();
        t.backend_mut().resize(8, 9);
        report(20, 0, &t);
        t.resize(Rect::new(0, 0, 8, 9)).unwrap();
        report(20, 1, &t);
        // 10: unspecified screen heights chosen as 10, 12, 14.
        let mut t = setup(10, 8, 2, 2);
        t.set_cursor_position(Position::new(0, 3)).unwrap();
        t.backend_mut().set_cursor_position(Position::new(0, 2)).unwrap();
        report(10, 0, &t);
        t.backend_mut().resize(8, 12);
        t.resize(Rect::new(0, 0, 8, 12)).unwrap();
        report(10, 1, &t);
        t.backend_mut().resize(8, 14);
        t.resize(Rect::new(0, 0, 8, 14)).unwrap();
        report(10, 2, &t);
        // 16: use the upstream test's cursor setup with width 12.
        let mut t = setup(10, 12, 4, 4);
        t.set_cursor_position(Position::new(0, 5)).unwrap();
        t.backend_mut().set_cursor_position(Position::new(0, 4)).unwrap();
        report(16, 0, &t);
        t.backend_mut().resize(12, 12);
        t.resize(Rect::new(0, 0, 12, 12)).unwrap();
        report(16, 1, &t);
        t.backend_mut().resize(12, 14);
        t.resize(Rect::new(0, 0, 12, 14)).unwrap();
        report(16, 2, &t);
    }
"""
SCRATCH.mkdir(parents=True, exist_ok=True)
with tempfile.TemporaryDirectory(prefix="retest-examples-", dir=SCRATCH) as temp:
    folder = Path(temp)
    archive = subprocess.Popen(["git", "-C", str(REPO), "archive", SHA], stdout=subprocess.PIPE)
    try:
        subprocess.run(["tar", "-xf", "-", "-C", str(folder)], stdin=archive.stdout, check=True)
    finally:
        archive.stdout.close()
    if archive.wait():
        raise RuntimeError("git archive failed")
    path = folder / FILE
    source = path.read_text()
    if source.count(MARKER) != 1:
        raise RuntimeError("test insertion point changed")
    path.write_text(source.replace(MARKER, MARKER + "\n" + PROBE, 1))
    env = dict(os.environ, CARGO_TARGET_DIR=str(SCRATCH / "retest-target"), CARGO_BUILD_JOBS="4")
    result = subprocess.run(
        ["cargo", "test", "--locked", "--offline", "-p", "ratatui-core", "--lib",
         "retest_viewport_examples", "--", "--nocapture"],
        cwd=folder, env=env, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
    )
    (SCRATCH / "retest-examples.log").write_text(result.stdout)
    result.check_returncode()
    for line in result.stdout.splitlines():
        if "VIEWCHECK" in line:
            print(line)
