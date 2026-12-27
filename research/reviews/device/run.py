#!/usr/bin/env python3
import hashlib
import os
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[3]
CACHE = ROOT / ".tools/pr-lab/device"
FILE = "embassy-stm32/src/lcd.rs"
VERSIONS = {
    "reviewed": ("2d2e026e2fb8f51498b19e7f06ae4f566a4e244e", "e1a50871b492cbdda14fb9e75bfa245aa40f98702f76d60a6ba6263935e9ae7f"),
    "fixed": ("c88895b6bb1bedf7294f71fbbc8a7c0238a843f7", "fa8ea402715a2ac1e598dc0ae3586532afaca293b3b27475f05cb72f0a021022"),
}

def source(sha, digest):
    path = CACHE / f"lcd-{sha}.rs"
    if not path.exists():
        CACHE.mkdir(parents=True, exist_ok=True)
        raw = subprocess.check_output(["gh", "api", f"repos/embassy-rs/embassy/contents/{FILE}?ref={sha}", "-H", "Accept: application/vnd.github.raw+json"])
        if hashlib.sha256(raw).hexdigest() != digest:
            raise ValueError("GitHub source digest mismatch")
        path.write_bytes(raw)
    raw = path.read_bytes()
    if hashlib.sha256(raw).hexdigest() != digest:
        raise ValueError("Cached source digest mismatch")
    return raw.decode()

def block(text, marker):
    start = text.index(marker)
    opening = text.index("{", start)
    depth = 0
    for index in range(opening, len(text)):
        if text[index] == "{":
            depth += 1
        elif text[index] == "}":
            depth -= 1
            if depth == 0:
                return text[start:index + 1]
    raise ValueError("Unclosed block")

def selection(text):
    start = text.index("let target_clock = config.target_fps.0 * duty_divider;")
    end = text.index("let ck_div =", start)
    return text[start:end]

def main():
    reviewed, fixed = (source(*VERSIONS[key]) for key in ("reviewed", "fixed"))
    helper = block(reviewed, "fn previous_power_of_two(")
    assert "previous_power_of_two(target_division" in selection(reviewed)
    assert ".checked_ilog2()" in selection(fixed)
    functions = ""
    for name, text in (("reviewed", reviewed), ("fixed", fixed)):
        functions += f"""
fn {name}(lcd_clk: Hertz, config: Config, duty_divider: u32) -> Option<(u32, u32, u32)> {{
{selection(text)}
    if best_fps_match == u32::MAX || ps > 0xF {{ None }}
    else {{ Some((ps, div, best_fps_match)) }}
}}
"""
    program = """
struct Hertz(u32);
struct Config { target_fps: Hertz }
""" + helper + functions + """
fn oracle(clock: u32, target: u32, duty: u32) -> Option<u32> {
    let mut best = None;
    for ps in 0..=15 {
        for div in 0..15 {
            let fps = clock / ((1 << ps) * (div + 16)) / duty;
            if fps >= target && best.map_or(true, |previous| fps < previous) {
                best = Some(fps);
            }
        }
    }
    best
}
fn main() {
    println!("reviewed previous_power_of_two(5) = {}", previous_power_of_two(5));
    let mut total = 0;
    let mut reviewed_mismatches = 0;
    let mut fixed_mismatches = 0;
    let mut control = false;
    for target in 20..=64 {
        for duty in [1, 2, 3, 4, 8] {
            let expected = oracle(32768, target, duty);
            let old = reviewed(Hertz(32768), Config { target_fps: Hertz(target) }, duty);
            let new = fixed(Hertz(32768), Config { target_fps: Hertz(target) }, duty);
            if old.map(|v| v.2) != expected {
                reviewed_mismatches += 1;
                if reviewed_mismatches <= 3 {
                    println!("target={target} duty={duty} reviewed={old:?} fixed={new:?} oracle={expected:?}");
                }
            }
            if !control && expected.is_some() && old.map(|v| v.2) == expected && new.map(|v| v.2) == expected {
                println!("control target={target} duty={duty} reviewed={old:?} fixed={new:?} oracle={expected:?}");
                control = true;
            }
            if new.map(|v| v.2) != expected { fixed_mismatches += 1; }
            total += 1;
        }
    }
    println!("cases={total} reviewed_mismatches={reviewed_mismatches} fixed_mismatches={fixed_mismatches}");
    assert!(control);
    assert!(reviewed_mismatches > 0);
    assert_eq!(fixed_mismatches, 0);
    println!("Post-review examples, separate from the grid:");
    for (clock,target) in [(32768,41),(1000,1),(1000,20),(1048576,1),(2000000,1),(1073741824,1),(16777216,1)] {
        let old=reviewed(Hertz(clock), Config {target_fps:Hertz(target)},1);
        let new=fixed(Hertz(clock), Config {target_fps:Hertz(target)},1);
        let best=oracle(clock,target,1);
        println!("clock={clock} target={target} duty=1 reviewed={old:?} fixed={new:?} oracle={best:?}");
    }
}
"""
    sysroot = subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip()
    rustc = str(Path(sysroot) / "bin/rustc")
    with tempfile.TemporaryDirectory(dir=CACHE) as directory:
        path = Path(directory)
        (path / "main.rs").write_text(program)
        env = {"PATH": os.defpath}
        subprocess.run([rustc, "--edition=2021", "-C", "overflow-checks=yes", str(path / "main.rs"), "-o", str(path / "check")], env=env, check=True)
        subprocess.run([str(path / "check")], env=env, check=True)

if __name__ == "__main__":
    main()
