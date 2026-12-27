#!/usr/bin/env python3
"""Build the pinned Tokio sources with rustc and compare Runtime::block_on."""
import argparse
import collections
import hashlib
import io
import os
from pathlib import Path
import shutil
import subprocess
import tarfile
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent.parent
CACHE = ROOT / ".tools/pr-lab/tokio-native"
REVISIONS = {
    "reviewed": (
        "52b4ac7a93078a1f6de32de5150166e73876d440",
        "25697171b071f5210d37cd082484222824db38cb0c722cae532bc83db86a45a8",
    ),
    "fixed": (
        "82a92331abf6e5e40d4b2b8b9f9a88d676626418",
        "6d7ec930ab2c7b686aa9e87a5d01cd81c24edf65cc3551455d89d2c35d31f683",
    ),
}
PIN_SHA = "f120c8d5021b34abd2f2ffd7ee96687cbcd6c54a3e68d86b6169f4a5cd480ffe"


def digest(files):
    h = hashlib.sha256()
    for key, value in sorted(files.items()):
        key = key.encode()
        h.update(len(key).to_bytes(8, "big"))
        h.update(key)
        h.update(len(value).to_bytes(8, "big"))
        h.update(value)
    return h.hexdigest()


def tokio_files(label):
    revision, expected = REVISIONS[label]
    archive = CACHE / (label + ".tar.gz")
    if archive.exists():
        raw = archive.read_bytes()
    else:
        # Only gh receives its ordinary authentication environment.
        raw = subprocess.run(
            ["gh", "api", "repos/tokio-rs/tokio/tarball/" + revision],
            check=True, stdout=subprocess.PIPE, timeout=120,
        ).stdout
    files = {}
    with tarfile.open(fileobj=io.BytesIO(raw), mode="r:gz") as tar:
        for member in tar:
            parts = Path(member.name).parts
            if len(parts) < 3 or parts[1] != "tokio" or not member.isfile():
                continue
            rel = "/".join(parts[2:])
            if rel != "Cargo.toml" and not rel.startswith("src/"):
                continue
            if ".." in Path(rel).parts or rel in files:
                raise ValueError("Invalid archive path")
            files[rel] = tar.extractfile(member).read()
    if digest(files) != expected:
        raise ValueError("Unexpected Tokio source digest for " + revision)
    if not archive.exists():
        CACHE.mkdir(parents=True, exist_ok=True)
        with archive.open("xb") as out:
            out.write(raw)
    return files


def pin_archive(override):
    if override:
        choices = [Path(override)]
    else:
        cargo = Path(os.environ.get("CARGO_HOME", str(Path.home() / ".cargo")))
        choices = list((cargo / "registry/cache").glob("*/pin-project-lite-0.2.19.crate"))
    for path in choices:
        raw = path.read_bytes()
        if hashlib.sha256(raw).hexdigest() == PIN_SHA:
            return raw
    raise ValueError("Verified pin-project-lite 0.2.19 not found. Run cargo fetch --locked in the project root or use --pin-archive.")


def checked(args, env, cwd, timeout=180):
    proc = subprocess.run(args, cwd=cwd, env=env, capture_output=True, text=True, timeout=timeout)
    if proc.returncode:
        raise RuntimeError(f"{args[0]} exited {proc.returncode}\n{proc.stderr[-4000:]}")
    return proc.stdout.strip()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--runs", type=int, default=12)
    parser.add_argument("--pin-archive")
    parser.add_argument("--sysroot")
    args = parser.parse_args()
    if not 1 <= args.runs <= 1000:
        parser.error("--runs must be between 1 and 1000")
    sources = {label: tokio_files(label) for label in REVISIONS}
    pin = pin_archive(args.pin_archive)
    if args.sysroot:
        sysroot = Path(args.sysroot).resolve()
    else:
        rustc = shutil.which("rustc")
        if not rustc:
            raise ValueError("rustc not found")
        lookup = {"HOME": str(Path.home()), "PATH": str(Path(rustc).parent) + ":/usr/bin:/bin"}
        if "RUSTUP_HOME" in os.environ:
            lookup["RUSTUP_HOME"] = os.environ["RUSTUP_HOME"]
        sysroot = Path(checked([rustc, "--print", "sysroot"], lookup, ROOT)).resolve()
    rustc = sysroot / "bin/rustc"
    CACHE.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="probe-", dir=CACHE) as temp:
        work = Path(temp)
        home = work / "home"
        home.mkdir()
        env = {
            "HOME": str(home),
            "PATH": "/usr/bin:/bin:/usr/sbin:/sbin",
            "DYLD_LIBRARY_PATH": str(sysroot / "lib"),
            "LD_LIBRARY_PATH": str(sysroot / "lib"),
        }
        pin_src = work / "pin/lib.rs"
        pin_src.parent.mkdir()
        with tarfile.open(fileobj=io.BytesIO(pin), mode="r:gz") as tar:
            pin_src.write_bytes(tar.extractfile("pin-project-lite-0.2.19/src/lib.rs").read())
        pin_rlib = work / "libpin_project_lite.rlib"
        checked([str(rustc), "--crate-name", "pin_project_lite", "--crate-type", "rlib",
                 "--edition=2018", str(pin_src), "-o", str(pin_rlib)], env, work)
        for label, files in sources.items():
            src = work / label
            for rel, data in files.items():
                target = src / rel
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_bytes(data)
            lib = work / ("libtokio_" + label + ".rlib")
            checked([
                str(rustc), "--crate-name", "tokio", "--crate-type", "rlib", "--edition=2021",
                "--cfg", 'feature="rt"', "--cfg", 'feature="rt-multi-thread"', "--cfg", "tokio_unstable",
                "--extern", "pin_project_lite=" + str(pin_rlib),
                str(src / "src/lib.rs"), "-o", str(lib),
            ], env, work)
            probe = work / (label + "-probe")
            checked([
                str(rustc), "--crate-name", "probe", "--edition=2021", "--cfg", "tokio_unstable",
                "--extern", "tokio=" + str(lib), "-L", "dependency=" + str(work),
                str(HERE / "main.rs"), "-o", str(probe),
            ], env, work)
            for mode in ("shutdown", "ignore"):
                results = collections.Counter(
                    checked([str(probe), mode], env, work, timeout=15) for _ in range(args.runs)
                )
                print(label, mode, dict(results), flush=True)
                expected = (
                    "shutdown=false returned=42 polled=true" if mode == "ignore"
                    else "shutdown=true returned=42 polled=true" if label == "reviewed"
                    else "shutdown=true panicked polled=false"
                )
                if results != {expected: args.runs}:
                    raise AssertionError("Unexpected behavior: " + str(results))


if __name__ == "__main__":
    main()
