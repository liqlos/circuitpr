#!/usr/bin/env python3
"""Execute the exact Ruff cell classifier from two pinned revisions."""
import argparse
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[3]
CACHE = ROOT / ".tools/pr-lab/editor"
SOURCE = "crates/ruff_notebook/src/cell.rs"
VERSIONS = {
    "review": ("46bff5f945dcf38512c5f75f9a01b37de29d40ed", "321a9ebde5143e8f9e2a248042997d1546bee6cfa6c5c285620b595b8ebfde1c"),
    "fixed": ("e54f9c6844d16d3f2edbbede53f4c3d7c44553eb", "50aa0c666de5c5d064ab976635f0590af37e63152afc47a587bf89d5eea68306"),
}

HARNESS = r"""
// Ruff's Line::as_str excludes the terminating newline. The test inputs use LF.
#[derive(Clone, Copy)]
struct Line<'a>(&'a str);
impl<'a> Line<'a> {
    fn as_str(&self) -> &'a str { self.0 }
}
mod review {
    use super::Line;
    struct Cell;
    impl Cell {
        REVIEW
    }
    pub fn check(s: &str) -> bool {
        Cell::is_magic_cell(s.lines().map(Line))
    }
}
mod fixed {
    use super::Line;
    struct Cell;
    impl Cell {
        FIXED
    }
    pub fn check(s: &str) -> bool {
        Cell::is_magic_cell(s.lines().map(Line))
    }
}
fn main() {
    let cases = [
        ("leading blank automagic", "\npip install requests", true),
        ("several blank lines", "  \n\n  pip install requests", true),
        ("leading blank cell magic", "\n%%bash\necho hello", true),
        ("supported magic", "%%time\nx = 1", false),
        ("Python before magic", "x = 1\n%%bash", false),
        ("ordinary Python", "\ncolors = 6", false),
        ("automagic", "pip install requests", true),
        ("empty", "\n  \n", false),
    ];
    println!("case\treview\tfixed\texpected");
    for (name, text, expected) in cases {
        let a = review::check(text);
        let b = fixed::check(text);
        println!("{name}\t{a}\t{b}\t{expected}");
        assert_eq!(b, expected, "{name}");
    }
}
"""


def source(label, offline):
    sha, digest = VERSIONS[label]
    path = CACHE / f"{sha}.cell.rs"
    if not path.exists():
        if offline:
            raise FileNotFoundError(path)
        data = subprocess.check_output([
            "gh", "api", f"repos/astral-sh/ruff/contents/{SOURCE}?ref={sha}",
            "-H", "Accept: application/vnd.github.raw+json",
        ])
    else:
        data = path.read_bytes()
    if hashlib.sha256(data).hexdigest() != digest:
        raise ValueError(f"Unexpected source digest for {sha}")
    if not path.exists():
        path.write_bytes(data)
    return data.decode()


def function(text):
    # In this source the method is the final member of impl Cell.
    start = text.index("    fn is_magic_cell<'a>(")
    end = text.index("\n    }\n}", start) + len("\n    }")
    return text[start:end]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--offline", action="store_true")
    args = parser.parse_args()
    CACHE.mkdir(parents=True, exist_ok=True)
    fragments = {name: function(source(name, args.offline)) for name in VERSIONS}
    rustc = subprocess.check_output(["rustup", "which", "rustc"], text=True).strip()
    program = HARNESS.replace("REVIEW", fragments["review"]).replace("FIXED", fragments["fixed"])
    with tempfile.TemporaryDirectory(dir=CACHE) as temp:
        tmp = Path(temp)
        src, exe = tmp / "main.rs", tmp / "probe"
        src.write_text(program)
        env = {"PATH": "/usr/bin:/bin", "HOME": temp, "TMPDIR": temp, "LC_ALL": "C"}
        subprocess.run([rustc, "--edition=2021", str(src), "-o", str(exe)], check=True, env=env, timeout=60)
        subprocess.run([str(exe)], check=True, env=env, timeout=10)


if __name__ == "__main__":
    main()
