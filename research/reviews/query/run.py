#!/usr/bin/env python3
"""Run the exact DataFusion SUM statistics method with a limited type adapter."""
import argparse
import hashlib
import os
from pathlib import Path
import re
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[3]
HERE = Path(__file__).resolve().parent
CACHE = ROOT / ".tools/pr-lab/query"
HASHES = {
    "review": "c12b87938774041fc45f7bb84328efbfe0b6faba4521b5a78a9a615b5bf625c9",
    "fixed": "b38e5c497fd58043e895a6623ba403cf81c61703753d47a44d1f7b8d8f129271",
}
REVISIONS = {
    "review": "9ebc2891e8028b2ec99147628027cefe7c73abbe",
    "fixed": "e8a83fa47e19757525c58cc33c02bd9b6f77ab2c",
}


def source(name):
    data = (HERE / "sources" / (name + ".rs")).read_bytes()
    if hashlib.sha256(data).hexdigest() != HASHES[name]:
        raise ValueError(f"Unexpected source digest: {name}")
    return data.decode()


def method(text):
    start = text.index("    fn value_from_stats(")
    end = text.index("\n    }\n}", start) + len("\n    }")
    return "impl Sum {\n" + text[start:end] + "\n}\n"


def run(name, directory, rustc):
    extracted = directory / (name + ".rs")
    extracted.write_text(method(source(name)))
    executable = directory / (name + "-probe")
    env = {"PATH": os.defpath, "HOME": str(directory), "TMPDIR": str(directory),
           "CIRCUIT_METHOD": str(extracted)}
    subprocess.run([str(rustc), "--edition=2024", str(HERE / "harness.rs"),
                    "-o", str(executable)], env=env, check=True)
    return subprocess.check_output([str(executable)], env=env, text=True).splitlines()


def expected(value, rows, nulls, distinct):
    if distinct == "true" or value == "fNULL":
        return "decline"
    r = int(rows) if rows.isdigit() else None
    n = int(nulls) if nulls.isdigit() else None
    if r == 0 or (r is not None and n == r):
        return "null-i64" if value.startswith("i") else "null-f64"
    if (r is None or n is None) and value in ("f+0", "f-0", "i0"):
        return "decline"
    return {
        "f+0": "f64:0000000000000000", "f-0": "f64:8000000000000000",
        "f+2": "f64:4000000000000000", "f-2": "f64:c000000000000000",
        "i0": "i64:0", "i2": "i64:2",
    }[value]


def feasible(value, rows, nulls):
    if rows == "0" and value in ("f+2", "f-2", "i2"):
        return False
    if not rows.isdigit() or not nulls.isdigit():
        return True
    r, n = int(rows), int(nulls)
    if n > r:
        return False
    if n == r and value in ("f+2", "f-2", "i2"):
        return False
    return True


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path, help="write results to a new file")
    args = parser.parse_args()
    sysroot = subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip()
    rustc = Path(sysroot) / "bin" / ("rustc.exe" if os.name == "nt" else "rustc")
    CACHE.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=CACHE) as tmp:
        runs = {name: run(name, Path(tmp), rustc) for name in REVISIONS}
    if len(runs["review"]) != len(runs["fixed"]):
        raise ValueError("Run lengths differ")
    rows_out = ["value\trows\tnulls\tdistinct\treview\tfixed\texpected"]
    mismatches = []
    checked = 0
    for a, b in zip(runs["review"], runs["fixed"]):
        *inputs, actual_a = a.split("\t")
        *other_inputs, actual_b = b.split("\t")
        if inputs != other_inputs:
            raise ValueError("Run inputs differ")
        value, rows, nulls, distinct = inputs
        if not feasible(value, rows, nulls):
            continue
        truth = expected(*inputs)
        checked += 1
        rows_out.append("\t".join(inputs + [actual_a, actual_b, truth]))
        if actual_b != truth:
            raise ValueError(f"Fixed result differs from independent oracle: {rows_out[-1]}")
        if actual_a != truth:
            mismatches.append(rows_out[-1])
    print(f"{checked} feasible cases, {len(mismatches)} reviewed mismatches, 0 fixed mismatches")
    for line in mismatches[:3]:
        print(line)
    if not mismatches:
        raise ValueError("Expected regression not reproduced")
    if args.output:
        with args.output.open("x") as out:
            out.write("\n".join(rows_out) + "\n")


if __name__ == "__main__":
    main()
