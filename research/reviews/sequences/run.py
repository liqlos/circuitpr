#!/usr/bin/env python3
"""Reproduce the two source-level experiments without executing upstream build scripts."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parent
CACHE = ROOT.parent.parent.parent / ".tools/pr-lab/utils/sequences"
SOURCES = ROOT / "sources"
HASHES = {
    "itertools-after": "4eb99b5385e3f3b68f134c5d6073485b8d6558544ab2067a19b2789de3939d3c",
    "itertools-before": "6e77e1fe8b8704893881c159449556e96d2801510e66974a92016e2b779f99b0",
    "uutils-after": "52f4afbd55b42df105575996ae3ba6c7996f6b83096b7a6b21fb5cc73a567087",
    "uutils-before": "b2c05eea13ec7eefde387cbca49aeeebd50e9003d5cb474f891289986df0bc9f",
}
PREFIX = """use clap::{Arg, ArgAction, Command};
use regex::Regex;
use std::ffi::OsString;
const TAB: char = '\\t';
"""
# Only these CLI options are used by the input family. Their relevant clap
# settings match the upstream uu_app; localized help and other options are omitted.
SUFFIX = """
pub fn transform(args: &[&str]) -> (Vec<String>, Option<String>, Option<String>) {
    let cmd = Command::new("pr")
        .arg(Arg::new("number-lines").short('n').long("number-lines")
            .allow_hyphen_values(true).num_args(0..=1))
        .arg(Arg::new("omit-header").short('t').long("omit-header")
            .overrides_with("omit-pagination").action(ArgAction::SetTrue))
        .arg(Arg::new("omit-pagination").short('T').long("omit-pagination")
            .action(ArgAction::SetTrue))
        .arg(Arg::new("header").short('h').long("header").allow_hyphen_values(true));
    let args = args.iter().map(OsString::from).collect::<Vec<_>>();
    let (args, operands) = recreate_arguments(&args, &cmd);
    (args.into_iter().map(|x| x.into_string().unwrap()).collect(),
     operands.column, operands.page)
}
"""

def source(name):
    data = (SOURCES / (name + ".rs")).read_bytes()
    actual = hashlib.sha256(data).hexdigest()
    if actual != HASHES[name]:
        raise ValueError(f"Source checksum mismatch for {name}: {actual}")
    return data.decode()

def uutils(src):
    mode = src[src.index("struct NumberingMode {"):src.index("#[derive(Debug)]\nstruct ExpandTabsOptions")]
    implementation = src[src.index("fn recreate_arguments("):src.index("fn print_error(")]
    return PREFIX + mode + implementation + SUFFIX

def itertools_fixed(src):
    start = src.index("#[derive(Debug, Clone)]\nstruct ArrayWindowsInner")
    end = src.index("impl<I, const N: usize> Iterator for ArrayWindows")
    circular = src.index("/// An iterator over all windows, wrapping back")
    return "use std::iter::Fuse;\n" + src[start:end] + src[circular:]

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--write", action="store_true", help="replace the recorded results")
    args = ap.parse_args()
    generated = CACHE / "generated"
    generated.mkdir(parents=True, exist_ok=True)
    for name in ("uutils-before", "uutils-after", "itertools-before", "itertools-after"):
        src = source(name)
        if name.startswith("uutils"):
            src = uutils(src)
        elif name == "itertools-after":
            src = itertools_fixed(src)
        (generated / (name + ".rs")).write_text(src)
    env = dict(os.environ, CIRCUIT_SEQUENCES_GENERATED=str(generated),
               CARGO_TARGET_DIR=str(CACHE / "target"), CARGO_NET_OFFLINE="true")
    output = subprocess.check_output(
        ["cargo", "run", "--quiet", "--locked", "--offline", "--manifest-path", str(ROOT / "Cargo.toml")],
        env=env, text=True,
    )
    rows = [json.loads(line) for line in output.splitlines()]
    assert len(rows) == 70
    windows = [r for r in rows if r["case"] == "windows"]
    assert all(r["before"]["windows"] == r["after"]["windows"] for r in windows)
    assert all(r["before"]["actual_remaining"] == r["after"]["actual_remaining"] for r in windows)
    assert any(r["before"]["after_first_len"] != r["before"]["actual_remaining"] for r in windows)
    example = next(r for r in rows if r.get("input") == ["-n=3", "-t", "-n", "file.txt"])
    assert example["before"]["args"] == ["-n", "=3", "-t", "5", "-n", "file.txt"]
    assert example["after"]["args"] == ["-n", "=3", "-t", "-n", "5", "file.txt"]
    result = json.dumps(rows, ensure_ascii=False, separators=(",", ":")) + "\n"
    destination = ROOT / "results.json"
    if args.write:
        destination.write_text(result)
    elif destination.read_text() != result:
        raise SystemExit("Recorded results differ; inspect before using --write")
    print(f"{len(rows)} cases, {sum(r['case'] == 'windows' and r['before']['after_first_len'] != r['before']['actual_remaining'] for r in rows)} incorrect length hints")

if __name__ == "__main__":
    main()
