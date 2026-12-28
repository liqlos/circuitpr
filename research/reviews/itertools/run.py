#!/usr/bin/env python3
import argparse
import base64
import json
import math
import os
from pathlib import Path
import subprocess
import tempfile

REPO = "rust-itertools/itertools"
BASE = "a409cdd86c6bb19a9cbe181315d735807514cf02"
HEAD = "7ed4bbfcf28e63901e23da8d4167c76b95f2ff5b"


def source(revision, path):
    result = subprocess.run(
        ["gh", "api", "--hostname", "github.com", f"repos/{REPO}/contents/{path}?ref={revision}"],
        capture_output=True,
        timeout=90,
    )
    if result.returncode:
        raise RuntimeError(result.stderr.decode(errors="replace"))
    return base64.b64decode(json.loads(result.stdout)["content"]).decode()


def function(text, name):
    start = text.index(f"fn {name}")
    end = text.index("\n}\n", start) + 2
    return text[start:end]


def make_harness():
    base_helper = function(source(BASE, "tests/quick.rs"), "binomial")
    head_helper = function(source(HEAD, "tests/quick.rs"), "binomial")
    checked = function(source(HEAD, "src/adaptors/mod.rs"), "checked_binomial")
    base_helper = base_helper.replace("fn binomial", "fn base_binomial", 1)
    head_helper = head_helper.replace("fn binomial", "fn head_binomial", 1)
    head_helper = head_helper.replace("itertools::checked_binomial", "checked_binomial")
    harness = f"""{base_helper}
{checked}
{head_helper}
fn outcome(result: Result<usize, Box<dyn std::any::Any + Send>>) -> String {{
    match result {{
        Ok(value) => format!("ok:{{value}}"),
        Err(_) => "panic".into(),
    }}
}}
fn main() {{
    for (n, k) in [(21, 19), (27, 7), (5, 2), (0, 0), (3, 5)] {{
        let base = std::panic::catch_unwind(|| base_binomial(n, k));
        let head = std::panic::catch_unwind(|| head_binomial(n, k));
        println!("{{n}}\t{{k}}\t{{}}\t{{}}", outcome(base), outcome(head));
    }}
}}
"""
    return harness, {
        "base_helper": base_helper,
        "head_checked_binomial": checked,
        "head_helper": head_helper,
    }


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--rustc", default=os.environ.get("RUSTC", "rustc"))
    args = parser.parse_args()
    harness, functions = make_harness()
    with tempfile.TemporaryDirectory(prefix="circuit-itertools-") as tmp:
        root = Path(tmp)
        source_path = root / "replay.rs"
        binary = root / "replay"
        source_path.write_text(harness)
        compiled = subprocess.run(
            [args.rustc, "--edition=2024", "-C", "overflow-checks=on", str(source_path), "-o", str(binary)],
            capture_output=True,
            text=True,
        )
        if compiled.returncode:
            raise RuntimeError(compiled.stderr)
        version = subprocess.run([args.rustc, "-vV"], capture_output=True, text=True, check=True).stdout
        executed = subprocess.run([str(binary)], capture_output=True, text=True, check=True)
    cases = []
    for line in executed.stdout.splitlines():
        n_text, k_text, base, head = line.split("\t")
        n, k = int(n_text), int(k_text)
        expected = math.comb(n, k) if n >= k else 0
        if head != f"ok:{expected}":
            raise AssertionError(f"head mismatch for {(n, k)}: {head} != ok:{expected}")
        cases.append({"input": {"n": n, "k": k}, "base": base, "head": head,
                      "expected_head": f"ok:{expected}", "distinguishes": base != head})
    report = {
        "pr": f"https://github.com/{REPO}/pull/1131",
        "base": BASE,
        "head": HEAD,
        "source_files": ["tests/quick.rs", "src/adaptors/mod.rs"],
        "functions": functions,
        "harness_adjustments": ["renamed the extracted helpers", "replaced itertools::checked_binomial with a local function"],
        "rustc": version,
        "overflow_checks": True,
        "target_scope": "native host target recorded in rustc; C(27,7) is a 32-bit case and is a control on this host",
        "cases": cases,
        "distinguishing_cases": sum(case["distinguishes"] for case in cases),
        "head_matches_independent_contract": True,
        "evidence": "native standalone replay; not a MIR proof or full upstream test run",
    }
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n")
    print(json.dumps({"output": str(args.output), "cases": len(cases),
                      "distinguishing_cases": report["distinguishing_cases"]}, indent=2))


if __name__ == "__main__":
    main()
