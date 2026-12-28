"""Build an instrumented library and a separate, ordinary Rust client."""

import json
import os
from pathlib import Path
import shutil
import subprocess
import sys


def run(args, **kwargs):
    p = subprocess.run(args, capture_output=True, **kwargs)
    if p.returncode:
        print(p.stderr.decode(errors="replace"), file=sys.stderr)
        raise RuntimeError(f"{Path(args[0]).name} {args[1]} failed")
    return p.stdout.decode()


def prepare(side, target):
    project = Path.cwd() / side
    shutil.copytree("/" + side, project, symlinks=True)
    locked = (project / "Cargo.lock").exists()
    run(["cargo", "fetch", "--target", target, *(["--locked"] if locked else [])], cwd=project)


def packages(root):
    manifest = json.loads(
        run(["cargo", "metadata", "--no-deps", "--frozen", "--format-version=1"], cwd=root)
    )
    return {
        package["name"]: Path(package["manifest_path"]).parent
        for package in manifest["packages"]
        if any("lib" in t["kind"] or "rlib" in t["kind"] for t in package["targets"])
    }


class Library:
    def __init__(self, side, package):
        self.root = Path.cwd() / side
        self.out = Path.cwd() / f"build-{side}"
        self.out.mkdir(exist_ok=True)
        self.flags = ["--lib", "--frozen", "--package", package]
        self.env = dict(
            os.environ,
            CARGO_TARGET_DIR=str(self.out),
            CARGO_INCREMENTAL="0",
            CARGO_PROFILE_DEV_DEBUG="0",
        )
        self.docs = None
        self.name = next(
            target["name"]
            for pkg in json.loads(
                run(["cargo", "metadata", "--no-deps", "--frozen", "--format-version=1"], cwd=self.root)
            )["packages"]
            if pkg["name"] == package
            for target in pkg["targets"]
            if "lib" in target["kind"] or "rlib" in target["kind"]
        )
        # Instrument the subject, without adding coverage runtime dependencies to build scripts.
        if side == "base":
            self.docs = self.public_api()
        build = run(
            [
                "cargo",
                "rustc",
                *self.flags,
                "--message-format=json-render-diagnostics",
                "--",
                "-Cinstrument-coverage",
            ],
            cwd=self.root,
            env=self.env,
        )
        deps = set()
        self.rlib = None
        for item in map(json.loads, build.splitlines()):
            if item["reason"] != "compiler-artifact":
                continue
            for file in map(Path, item["filenames"]):
                deps.add(file.parent)
                if file.suffix == ".rlib" and file.parent == self.out / "debug":
                    self.rlib = file
                    self.name = item["target"]["name"]
                    self.features = item["features"]
        if not self.rlib:
            raise RuntimeError(f"No public rlib for {package}")
        self.link = [
            "rustc",
            "--edition=2021",
            "-Cinstrument-coverage",
            "--extern",
            f"{self.name}={self.rlib}",
            *(f"-Ldependency={p}" for p in sorted(deps)),
        ]

    def public_api(self):
        # The unstable rustdoc JSON is only used to propose clients. Normal rustc, without
        # bootstrap, must type-check each identical external invocation on both sides.
        if self.docs is not None:
            return self.docs
        run(
            [
                "cargo",
                "rustdoc",
                *self.flags,
                "--",
                "-Z",
                "unstable-options",
                "--output-format",
                "json",
                "--document-private-items",
                "--cap-lints",
                "allow",
            ],
            cwd=self.root,
            env=dict(self.env, RUSTC_BOOTSTRAP="1"),
        )
        return json.loads((self.out / "doc" / f"{self.name}.json").read_text())
