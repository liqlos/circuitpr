#!/usr/bin/env python3
"""Run the exact Chrono constructor from three Git revisions with rustc."""

import argparse
import hashlib
from pathlib import Path
import re
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
CACHE = ROOT / ".tools/pr-lab/time"
REVISIONS = {
    "review": "addcf663c0a6732b06516c43098b675431990ced",
    "parent": "f8488762482f1ef01c5bedf20ffaa7f8666bf09e",
    "fixed": "ae695a412ce8682639b461b3a521579729379e4e",
}
HASHES = {
    "review": "ca1f73778de378a2194550f0612b3f1217842133a42f8baeafb88b2330ddc694",
    "parent": "f139a24af390433cd3a2537f160fa63640efeb9b49da6b406c23e44910229f1d",
    "fixed": "0e645adfef52860107b0877d36acb211f58b8dbe9b9116986bccda042f06468b",
}


def source(name, sha, fetch):
    path = CACHE / f"chrono-duration-{sha}.rs"
    if fetch or not path.exists():
        raw = subprocess.check_output([
            "gh", "api", f"repos/chronotope/chrono/contents/src/duration.rs?ref={sha}",
            "--jq", ".content",
        ])
        import base64
        raw = base64.b64decode(raw)
        if b"pub struct Duration {" not in raw:
            raise ValueError(f"Unexpected source for {name}")
        path.write_bytes(raw)
    text = path.read_text()
    if hashlib.sha256(text.encode()).hexdigest() != HASHES[name]:
        raise ValueError(f"Unexpected source digest for {name}")
    return text


def block(text, prefix):
    start = text.index(prefix)
    opening = text.index("{", start)
    depth = 1
    end = opening + 1
    while depth:
        depth += (text[end] == "{") - (text[end] == "}")
        end += 1
    return text[start:end]


def exact(text, pattern):
    match = re.search(pattern, text, re.MULTILINE)
    if not match:
        raise ValueError(f"Missing declaration: {pattern}")
    return match.group(0)


def module(name, text):
    declarations = [
        exact(text, r"^const NANOS_PER_MILLI: i32 = [^;]+;"),
        exact(text, r"^pub\(crate\) const NANOS_PER_SEC: i32 = [^;]+;"),
        exact(text, r"^const MILLIS_PER_SEC: i64 = [^;]+;"),
        block(text, "pub struct Duration {"),
        block(text, "pub(crate) const MIN: Duration"),
        block(text, "pub(crate) const MAX: Duration"),
    ]
    # Const declarations end with semicolons in the source.
    declarations[4] += ";"
    declarations[5] += ";"
    match = re.search(r"pub(?:\(crate\))? const fn new\(secs: i64, nanos: u32\)", text)
    if not match:
        raise ValueError("Missing Duration::new")
    function = block(text, match.group(0))
    declarations += [
        "impl Duration {\n" + function + "\n}",
        "pub fn run(secs: i64, nanos: u32) -> Option<(i64, i32)> {",
        "Duration::new(secs, nanos).map(|d| (d.secs, d.nanos))",
        "}",
        "pub fn bounds() -> (i64, i32, i64, i32) {",
        "(MIN.secs, MIN.nanos, MAX.secs, MAX.nanos)",
        "}",
    ]
    return f"mod {name} {{\n" + "\n".join(declarations) + "\n}", function


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--fetch", action="store_true", help="refresh cached GitHub sources")
    parser.add_argument("--output", type=Path, help="write TSV to a new file")
    args = parser.parse_args()
    CACHE.mkdir(parents=True, exist_ok=True)
    sources = {name: source(name, sha, args.fetch) for name, sha in REVISIONS.items()}
    modules, functions = {}, {}
    for name, text in sources.items():
        modules[name], functions[name] = module(name, text)
        digest = hashlib.sha256(text.encode()).hexdigest()
        print(f"{name} {REVISIONS[name]} sha256={digest}", file=__import__("sys").stderr)
    body = lambda s: s[s.index("const fn new"):]
    print(f"review/parent identical after visibility: {body(functions['review']) == body(functions['parent'])}",
          file=__import__("sys").stderr)
    harness = "\n".join(modules.values()) + r"""
fn main() {
    let (min_s, min_n, max_s, max_n) = review::bounds();
    assert_eq!(review::bounds(), parent::bounds());
    assert_eq!(review::bounds(), fixed::bounds());
    println!("seconds\tnanos\treview\tparent\tfixed");
    for secs in [i64::MIN, min_s - 1, min_s, min_s + 1, -1, 0, 1, max_s - 1, max_s, max_s + 1, i64::MAX] {
        for nanos in [0, (min_n - 1) as u32, min_n as u32, (min_n + 1) as u32,
                      (max_n - 1) as u32, max_n as u32, (max_n + 1) as u32,
                      999_999_999, 1_000_000_000, 1_000_000_001, u32::MAX] {
            fn show(value: Option<(i64, i32)>) -> String {
                value.map_or_else(|| "None".into(), |(s, n)| format!("Some({s},{n})"))
            }
            println!("{secs}\t{nanos}\t{}\t{}\t{}",
                show(review::run(secs, nanos)), show(parent::run(secs, nanos)),
                show(fixed::run(secs, nanos)));
        }
    }
}
"""
    with tempfile.TemporaryDirectory(dir=CACHE) as tmp:
        file = Path(tmp) / "main.rs"
        exe = Path(tmp) / "check"
        file.write_text(harness)
        subprocess.run(["rustc", "--edition=2024", str(file), "-o", str(exe)], check=True)
        result = subprocess.check_output([str(exe)], text=True)
    lines = result.splitlines()
    differences = [line for line in lines[1:] if len(set(line.split("\t")[2:])) > 1]
    print(f"{len(lines)-1} rows, {len(differences)} differing rows", file=__import__("sys").stderr)
    if args.output:
        with args.output.open("x") as out:
            out.write(result)
    else:
        print(result, end="")


if __name__ == "__main__":
    main()
