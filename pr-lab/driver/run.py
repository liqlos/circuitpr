"""Reproduce a full upstream SD/MMC stack regression on a RAM block device."""
import argparse
import hashlib
import io
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tarfile
import tempfile

ROOT = Path(__file__).resolve().parents[2]
LAB = Path(__file__).resolve().parent
CACHE = ROOT / ".tools/pr-lab/driver"
REPO = "rust-embedded-community/embedded-sdmmc-rs"
VERSIONS = {
    "base": ("a1242532fc450a5a27a0262dfefffbdb4d4457e4", "bfa35ffae4ad2b59fc6cee647b49f1eb838500e2284e70ea04cade58b70eb9c8"),
    "fixed": ("e340414fd84627ae1b918d629708b359fbd60cf2", "ea949d5db577e770ea711b741ce6a53dd946ab715a86a480ee62cc0f73ac8997"),
}


def tree_digest(root):
    h = hashlib.sha256()
    for path in sorted(p for p in root.rglob("*") if p.is_file()):
        if path.is_symlink():
            raise ValueError(f"Unexpected symlink: {path}")
        h.update(path.relative_to(root).as_posix().encode() + b"\0")
        h.update(hashlib.sha256(path.read_bytes()).digest())
    return h.hexdigest()


def source(sha, digest, offline):
    root = CACHE / sha
    if not root.exists():
        if offline:
            raise FileNotFoundError(root)
        raw = subprocess.check_output(["gh", "api", f"repos/{REPO}/tarball/{sha}"])
        with tempfile.TemporaryDirectory(dir=CACHE) as temp:
            with tarfile.open(fileobj=io.BytesIO(raw), mode="r:gz") as archive:
                archive.extractall(temp, filter="data")
            roots = list(Path(temp).iterdir())
            if len(roots) != 1 or tree_digest(roots[0]) != digest:
                raise ValueError("Unexpected source archive")
            shutil.copytree(roots[0], root)
    if tree_digest(root) != digest:
        raise ValueError(f"Source digest mismatch: {root}")
    return root


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--offline", action="store_true", help="Use cached sources and crates only")
    parser.add_argument("--output", type=Path, help="Write the observed table to a new JSON file")
    parser.add_argument("--upstream", action="store_true", help="Also run the upstream truncation regression test")
    args = parser.parse_args()
    CACHE.mkdir(parents=True, exist_ok=True)
    sysroot = Path(subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip())
    probe = (LAB / "probe.rs").read_bytes()
    lock = (LAB / "Cargo.lock").read_bytes()
    build_id = hashlib.sha256(probe + lock).hexdigest()[:12]
    results = {}
    for label, (sha, digest) in VERSIONS.items():
        original = source(sha, digest, args.offline)
        with tempfile.TemporaryDirectory(dir=CACHE) as temp:
            work = Path(temp) / "project"
            shutil.copytree(original, work)
            (work / "Cargo.lock").write_bytes(lock)
            (work / "embedded-sdmmc/tests/circuit_probe.rs").write_bytes(probe)
            env = {
                "HOME": str(CACHE), "PATH": f"{sysroot}/bin:/usr/bin:/bin",
                "DYLD_LIBRARY_PATH": str(sysroot / "lib"), "RUSTC": str(sysroot / "bin/rustc"),
                "CARGO_HOME": str(CACHE / "cargo"), "CARGO_TARGET_DIR": str(CACHE / f"target-{label}-{build_id}"),
                "CARGO_BUILD_JOBS": "2", "CARGO_PROFILE_TEST_DEBUG": "0", "CARGO_INCREMENTAL": "0",
            }
            command = [str(sysroot / "bin/cargo"), "test", "--locked",
                       "--manifest-path", str(work / "embedded-sdmmc/Cargo.toml"),
                       "--test", "circuit_probe", "--", "--nocapture", "--test-threads=1"]
            if args.offline:
                command.insert(2, "--offline")
            run = subprocess.run(command, env=env, cwd=work, text=True, stdout=subprocess.PIPE,
                                 stderr=subprocess.PIPE, timeout=600)
            match = re.search(r"fs=(\d+ \d+ \d+ \d+ \d+) fat=(\d+ \d+ \d+ \d+ \d+)", run.stdout)
            if not match:
                raise RuntimeError(f"{label} did not execute the probe: {run.stderr[-2000:]}")
            values = [list(map(int, part.split())) for part in match.groups()]
            if (label == "base" and run.returncode != 101) or (label == "fixed" and run.returncode != 0):
                raise RuntimeError(f"Unexpected {label} exit {run.returncode}: {run.stderr[-1000:]}")
            results[label] = values
            print(label, values, "exit", run.returncode)
            if args.upstream and label == "fixed":
                upstream = [str(sysroot / "bin/cargo"), "test", "--locked",
                            "--manifest-path", str(work / "embedded-sdmmc/Cargo.toml"),
                            "--test", "write_file", "truncate_counts_every_freed_cluster",
                            "--", "--exact", "--test-threads=1"]
                if args.offline:
                    upstream.insert(2, "--offline")
                test = subprocess.run(upstream, env=env, cwd=work, text=True, capture_output=True, timeout=600)
                if test.returncode or "1 passed" not in test.stdout:
                    raise RuntimeError(f"Upstream test failed or did not run: {test.stderr[-2000:]}")
                print("upstream truncate_counts_every_freed_cluster passed")
    phases = ["Начало", "После записи 8192 байт", "После удаления", "После повторной записи", "После усечения"]
    table = {
        "scope": "Число свободных кластеров в FSInfo и непосредственно в FAT32 после закрытия тома. Полная библиотека и RAM BlockDevice, образ upstream.",
        "columns": ["Действие", "До · FSInfo / FAT", "После · FSInfo / FAT"],
        "rows": [[phase, f"{a} / {b}", f"{c} / {d}"]
                 for phase, a, b, c, d in zip(phases, *results["base"], *results["fixed"])],
    }
    if args.output:
        with args.output.open("x") as f:
            json.dump(table, f, ensure_ascii=False, indent=2)
            f.write("\n")
    print(json.dumps(table, ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()
