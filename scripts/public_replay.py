"""Run public replay in disposable containers with no host credentials."""

import json
from pathlib import Path
import subprocess
import sys
import tempfile

ENGINE = Path(__file__).resolve().parent / "replay"
IMAGE = "circuitpr-replay"


def run_replay(base: Path, head: Path, review: Path, package: str | None, output: Path):
    base, head, review = (p.resolve(strict=True) for p in (base, head, review))
    subprocess.run(
        ["docker", "build", "-t", IMAGE, "-"],
        input=(ENGINE / "Dockerfile").read_bytes(),
        stdout=sys.stderr,
        check=True,
    )
    with tempfile.TemporaryDirectory(prefix="circuit-replay-") as work:
        common = [
            "docker",
            "run",
            "--rm",
            "--cap-drop=ALL",
            "--security-opt=no-new-privileges",
            "--mount",
            f"type=bind,source={base},target=/base,readonly",
            "--mount",
            f"type=bind,source={head},target=/head,readonly",
            "--mount",
            f"type=bind,source={review},target=/review.json,readonly",
            "--mount",
            f"type=bind,source={ENGINE},target=/engine,readonly",
            "--mount",
            f"type=bind,source={work},target=/work",
            "-w",
            "/work",
            "-e",
            "CARGO_HOME=/work/cargo",
        ]
        extra = ["--package", package] if package else []
        subprocess.run(
            [*common, IMAGE, "python3", "-B", "/engine/run.py", "fetch", *extra],
            stdout=sys.stderr,
            check=True,
        )
        result = subprocess.run(
            [*common, "--network", "none", IMAGE, "python3", "-B", "/engine/run.py", "search", *extra],
            capture_output=True,
        )
        sys.stderr.buffer.write(result.stderr)
        result.check_returncode()
        report = json.loads(result.stdout)
        with output.open("x") as f:
            json.dump(report, f, indent=2)
            f.write("\n")
