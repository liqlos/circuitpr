#!/usr/bin/env python3
"""Extract and run the exact Rapier contact RHS from two pinned revisions."""
import argparse
import hashlib
from pathlib import Path
import os
import subprocess
import tempfile
import textwrap

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
CACHE = ROOT / ".tools/pr-lab/engine"
REVS = {
    "review": ("f79dcf981e69c70910708839e448d86b003d1d11",
               "f796750411b43f36ad788f970f7b3f2d3becab050f35bddae0cd7f079bc0b903"),
    "fixed": ("5e7eedc3fdf74b49ecd999b003570bf352ee3f11",
              "7ac4b368624dcf953446ebc31b51aea0ff6d403c808b7bbff94d7c272b7a5dc6"),
}
CONTACT_HASH = "7527e716051c7fbd727e865b5ff5723644e0041d354b33bbf71081e1a9d423ba"
VELOCITY = "src/dynamics/solver/velocity_constraint.rs"
CONTACT = "src/geometry/contact_pair.rs"

def source(rev, path, digest, fetch):
    CACHE.mkdir(parents=True, exist_ok=True)
    dest = CACHE / (rev + "-" + path.replace("/", "_"))
    if fetch or not dest.exists():
        content = subprocess.check_output([
            "gh", "api", f"repos/dimforge/rapier/contents/{path}?ref={rev}",
            "-H", "Accept: application/vnd.github.raw+json",
        ])
        if hashlib.sha256(content).hexdigest() != digest:
            raise ValueError(f"Unexpected digest for {rev}:{path}")
        dest.write_bytes(content)
    content = dest.read_bytes()
    if hashlib.sha256(content).hexdigest() != digest:
        raise ValueError(f"Unexpected digest for {dest}")
    return content.decode()

def method(text, start):
    pos = text.index(start)
    opening = text.index("{", pos)
    depth = 1
    end = opening + 1
    while depth:
        depth += (text[end] == "{") - (text[end] == "}")
        end += 1
    return text[pos:end]

def rhs(text):
    # The selected statement is inside VelocityConstraint::generate.
    start = text.index("let rhs =", text.index("impl VelocityConstraint {"))
    end = text.index(";", start) + 1
    before = text.rfind("let is_bouncy =", text.index("impl VelocityConstraint {"), start)
    if before >= 0:
        start = before
    return textwrap.dedent(" " * 20 + text[start:end])

def render(velocity, contact):
    bouncing = method(contact, "pub fn is_bouncy(&self) -> bool")
    statement = rhs(velocity)
    return """pub type Real = f32;

#[derive(Clone, Copy)]
pub struct Vector(pub f32, pub f32);

impl std::ops::Sub for Vector {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        Self(self.0 - rhs.0, self.1 - rhs.1)
    }
}

impl Vector {
    pub fn dot(&self, rhs: &Self) -> Real {
        self.0 * rhs.0 + self.1 * rhs.1
    }
}

#[derive(Clone, Copy)]
pub struct ContactData { pub impulse: Real }

#[derive(Clone, Copy)]
pub struct SolverContact {
    pub dist: Real,
    pub restitution: Real,
    pub data: ContactData,
}

impl SolverContact {
    """ + bouncing + """
}

pub fn contact_rhs(manifold_point: &SolverContact, vel1: Vector, vel2: Vector,
                   force_dir1: Vector, inv_dt: Real) -> Real {
""" + textwrap.indent(statement, "    ") + """
    rhs
}
"""

def main():
    p = argparse.ArgumentParser()
    p.add_argument("--fetch", action="store_true", help="refresh pinned sources through gh")
    p.add_argument("--write-sources", action="store_true", help="write extracted wrappers")
    a = p.parse_args()
    for name, (rev, digest) in REVS.items():
        vel = source(rev, VELOCITY, digest, a.fetch)
        contact = source(rev, CONTACT, CONTACT_HASH, a.fetch)
        code = render(vel, contact)
        dest = HERE / (name + ".rs")
        if a.write_sources:
            dest.write_text(code)
        elif dest.read_text() != code:
            raise ValueError(f"{dest} differs from pinned upstream statements")
    with tempfile.TemporaryDirectory(prefix="circuit-rapier-") as td:
        exe = Path(td) / ("check.exe" if os.name == "nt" else "check")
        subprocess.run(["rustc", "--edition=2024", str(HERE / "main.rs"), "-o", str(exe)],
                       check=True)
        subprocess.run([str(exe)], check=True)

if __name__ == "__main__":
    main()
