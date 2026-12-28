from pathlib import Path as P
import json
import re
import subprocess
import sys
from mir import ROOT, PILOT, CASES, archive
import gzip

sys.path.insert(0, str(PILOT))
from collect import read_log

inputs, root, image = sys.argv[1:]
traces = json.loads(gzip.decompress((PILOT / "paths.json.gz").read_bytes()))
root = P(root).resolve()
root.mkdir(parents=True, exist_ok=False)


def build(k, info):
    d = P(inputs).resolve() / k
    trial = root / k
    trial.mkdir()
    (trial / "wrapper").write_bytes((ROOT / "wrapper").read_bytes())
    (trial / "wrapper").chmod(0o755)
    if (
        subprocess.check_output(
            ["git", "-C", d / "source", "rev-parse", "HEAD"], text=True
        ).strip()
        != info["head"]
    ):
        raise ValueError("Wrong source revision")
    file = info["file"]
    src = (d / "patched.rs").read_text()

    def marker(m):
        i = m.group(1)
        return (
            "#[inline(never)] fn __circuit_hit_"
            + i
            + "(){"
            + m.group(0)
            + "} __circuit_hit_"
            + i
            + "();"
        )

    patched, n = re.subn(
        r'extern crate std as __cpr; __cpr::eprintln!\("CPR:\{\}",([0-9]+)\);',
        marker,
        src,
    )
    print(k, n, flush=True)
    assert n == len(json.load(open(d / "events.json")))
    (trial / "modified.rs").write_text(patched)
    tool = subprocess.check_output(
        ["docker", "run", "--rm", image, "rustup", "show", "active-toolchain"],
        text=True,
    ).split()[0]
    cmd = [
        "docker",
        "run",
        "--rm",
        "--cap-drop=ALL",
        "--security-opt=no-new-privileges",
        "--network",
        "none",
        "-e",
        "RUSTUP_TOOLCHAIN=" + tool,
        "-v",
        f"{d}/source:/head:ro",
        "-v",
        f"{d}/cache:/cache",
        "-e",
        "CARGO_HOME=/cache",
        "-v",
        f"{trial}:/trial",
        "-e",
        "CARGO_PROFILE_TEST_DEBUG=0",
        "-e",
        "CARGO_INCREMENTAL=0",
        "-e",
        "CARGO_TARGET_DIR=/trial/target",
        "-e",
        "RUSTC_WRAPPER=/trial/wrapper",
        image,
        "bash",
        "-ec",
        'cp -r /head/. /tmp/src; cd /tmp/src; cp /trial/modified.rs "$1"; shift; cargo test --offline --quiet "$@" -- --show-output --format pretty --test-threads=1',
        "_",
        file,
        *info["suite"],
    ]
    with (trial / "log").open("wb") as log:
        subprocess.run(cmd, check=True, stdout=log, stderr=subprocess.STDOUT)

    actual = read_log(trial / "log")
    expected = traces[k]
    if len(actual) != expected["tests"] or any(
        v != expected["hits"].get(t, []) for t, v in actual.items()
    ):
        raise ValueError("Upstream replay changed " + k)


for key, meta in CASES.items():
    build(key, meta)
archive(root, root / "machines")
for key in CASES:
    if json.loads((root / "machines" / (key + ".json")).read_text()) != json.loads(
        (ROOT / "machines" / (key + ".json")).read_text()
    ):
        sys.exit("Machine changed " + key)
