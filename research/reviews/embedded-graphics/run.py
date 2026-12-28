#!/usr/bin/env python3
import argparse
import base64
import json
import os
from pathlib import Path
import subprocess
import tempfile

REPO = "embedded-graphics/embedded-graphics"
BASE = "91f2fa1ac8712c24b6f01550ea507ada62a608d9"
HEAD = "e55a81f22efd3695aa6eeb0002cc953727087811"
SOURCE_PATH = "src/image/image_raw.rs"


def source(revision):
    result = subprocess.run(
        ["gh", "api", "--hostname", "github.com", f"repos/{REPO}/contents/{SOURCE_PATH}?ref={revision}"],
        capture_output=True,
        timeout=90,
    )
    if result.returncode:
        raise RuntimeError(result.stderr.decode(errors="replace"))
    return base64.b64decode(json.loads(result.stdout)["content"]).decode()


def function(text):
    start = text.index("fn bytes_per_row")
    end = text.index("\n}\n", start) + 2
    return text[start:end]


def make_harness():
    base = function(source(BASE)).replace("fn bytes_per_row", "fn base_bytes_per_row", 1)
    head = function(source(HEAD)).replace("fn bytes_per_row", "fn head_bytes_per_row", 1)
    harness = f"""{base}
{head}
fn base_outcome(result: Result<usize, Box<dyn std::any::Any + Send>>) -> String {{
    match result {{
        Ok(value) => format!("ok:{{value}}"),
        Err(_) => "panic".into(),
    }}
}}
fn head_outcome(result: Result<u64, Box<dyn std::any::Any + Send>>) -> String {{
    match result {{
        Ok(value) => format!("ok:{{value}}"),
        Err(_) => "panic".into(),
    }}
}}
fn main() {{
    let cases = [(9, 1), (3, 12), (1 << 31, 2), (1 << 30, 4),
                 (u32::MAX, 32), (u32::MAX, u32::MAX as usize)];
    for (width, bits) in cases {{
        let base = std::panic::catch_unwind(|| base_bytes_per_row(width, bits));
        let head = std::panic::catch_unwind(|| head_bytes_per_row(width, bits));
        println!("{{width}}\t{{bits}}\t{{}}\t{{}}", base_outcome(base), head_outcome(head));
    }}
}}
"""
    return harness, {"base_bytes_per_row": base, "head_bytes_per_row": head}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--rustc", default=os.environ.get("RUSTC", "rustc"))
    parser.add_argument("--target", required=True)
    parser.add_argument("--gcc-prefix")
    parser.add_argument("--library-path")
    parser.add_argument("--loader")
    args = parser.parse_args()
    harness, functions = make_harness()
    env = dict(os.environ)
    if args.library_path:
        library_paths = [args.library_path]
        if args.gcc_prefix:
            library_paths.insert(0, args.gcc_prefix)
        env["LIBRARY_PATH"] = os.pathsep.join(library_paths)
        env["LD_LIBRARY_PATH"] = args.library_path + os.pathsep + env.get("LD_LIBRARY_PATH", "")
    with tempfile.TemporaryDirectory(prefix="circuit-embedded-graphics-") as tmp:
        root = Path(tmp)
        source_path = root / "replay.rs"
        binary = root / "replay"
        source_path.write_text(harness)
        command = [args.rustc, "--target", args.target, "--edition=2024", "-C", "overflow-checks=on"]
        if args.gcc_prefix:
            command.extend(["-C", f"link-arg=-B{args.gcc_prefix}"])
        command.extend([str(source_path), "-o", str(binary)])
        compiled = subprocess.run(command, capture_output=True, text=True, env=env)
        if compiled.returncode:
            raise RuntimeError(compiled.stderr)
        version = subprocess.run([args.rustc, "-vV"], capture_output=True, text=True, check=True, env=env).stdout
        run_command = [str(binary)]
        if args.loader:
            run_command = [args.loader, "--library-path", args.library_path or "", str(binary)]
        executed = subprocess.run(run_command, capture_output=True, text=True, check=True, env=env)
    cases = []
    for line in executed.stdout.splitlines():
        width_text, bits_text, base, head = line.split("\t")
        width, bits = int(width_text), int(bits_text)
        expected = (width * bits + 7) // 8
        if head != f"ok:{expected}":
            raise AssertionError(f"head mismatch for {(width, bits)}: {head} != ok:{expected}")
        cases.append({"input": {"width": width, "bits_per_pixel": bits}, "base": base,
                      "head": head, "expected_head": f"ok:{expected}", "distinguishes": base != head})
    report = {
        "pr": f"https://github.com/{REPO}/pull/832",
        "base": BASE,
        "head": HEAD,
        "source_file": SOURCE_PATH,
        "functions": functions,
        "harness_adjustments": ["renamed the extracted helpers", "omitted the const qualifier"],
        "target": args.target,
        "rustc": version,
        "loader": args.loader,
        "overflow_checks": True,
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
