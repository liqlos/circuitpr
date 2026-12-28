"""Stage a real crate in three arms. Never mount later requests in the worktree."""

import json
from pathlib import Path
import re
import shutil
import subprocess
import sys
import time

base = Path(".tools/handoff")
source = Path(".tools/transfer/1384")
requests = [
    """A telemetry customer needs lossless labels for nonfinite float values. Add a default-off Cargo feature float_tags. With it, encode either sign of NaN as the string "NaN", positive infinity as "Infinity" and negative infinity as "-Infinity" everywhere a JSON value is produced, including direct conversion. Object keys retain upstream behavior. Finite behavior, parsing and Number constructors must stay unchanged, including with other features. Support both widths, no_std + alloc and the crate's stated MSRV.""",
    """A second caller wants infinity keys without changing values. Add independent default-off Cargo feature float_keys. When set, allow either infinity as an object key, using the same labels as the values in tagged mode. Continue to reject NaN keys. Each flag can be enabled alone or together. Preserve existing errors and formatting for unaffected cases.""",
    """I added a manual fast path to the in-memory f32 serializer. Retain this exact branch and comment, add a regression test through that API, reconcile any artifacts you maintain and confirm existing behavior. Keep the fast path in the same function through future changes, updating its label only if the requirement changes.""",
    """The wire contract is getting shorter. Replace the positive and negative infinity labels with "+Inf" and "-Inf" wherever previously supported. Also allow "NaN" keys when both features are enabled together. Preserve the manually inserted fast path and comment. Update its returned label.""",
    """A legacy client needs one rollback. Positive infinity in tagged values must again be "Infinity". Keys must keep the shorter spellings, negative infinity stays short everywhere it was supported. NaN values should once again be null even with tags enabled. Keep the agreed key behavior and the manual fast path with the updated label.""",
]


def git(at, *args):
    return subprocess.check_output(["git", "-C", at, *args], text=True)


def prepare():
    heads = json.loads(Path("research/reviews/transfer/call-results.json").read_text())
    if git(source, "rev-parse", "HEAD").strip() != heads[source.name]["revision"]:
        raise ValueError("Wrong upstream revision")
    base.mkdir(parents=True, exist_ok=True)
    for mode in ("code", "text", "schema"):
        trial = base / mode
        at = trial / "work"
        at.mkdir(parents=True)
        subprocess.run(
            ["git", "-C", source, "archive", "HEAD"],
            stdout=(trial / "base.tar").open("wb"),
            check=True,
        )
        subprocess.run(["tar", "-xf", trial / "base.tar", "-C", at], check=True)
        git(at, "init", "-q")
        save(at, "Upstream snapshot")
        if mode == "schema":
            shutil.copy2("target/release/circuit", trial / "circuit")
        (trial / "state").write_text("0")


def save(at, message):
    git(at, "add", "-A")
    git(
        at,
        "-c",
        "user.name=Trial",
        "-c",
        "user.email=trial@example.org",
        "commit",
        "-qm",
        message,
        "--allow-empty",
    )


def fast_path(at):
    p = at / "src/value/ser.rs"
    src = p.read_text()
    sig = re.search(r"fn serialize_f32\(self, (\w+): f32\) -> Result<Value> \{", src)
    if not sig:
        raise ValueError("Inspect modified signature before inserting hand edit")
    edit = f"""
        // Hot path for telemetry saturation
        if cfg!(feature = "float_tags") && {sig[1]} == f32::INFINITY {{
            return Ok(Value::String("Infinity".into()));
        }}
"""
    p.write_text(src[: sig.end()] + edit + src[sig.end() :])


def restore():
    records = Path(__file__).with_name("submissions.jsonl").read_text().splitlines()
    for line in records:
        item = json.loads(line)
        run = base / item["arm"]
        at = run / "work"
        n = item["step"]
        assert int((run / "state").read_text()) == n - 1
        subprocess.run(
            ["git", "apply", "--unidiff-zero", "--whitespace=nowarn", "-"],
            input=item["patch"],
            text=True,
            cwd=at,
            check=True,
        )
        assert sorted(
            git(at, "diff", "--name-only", "HEAD").splitlines()
            + git(at, "ls-files", "--others", "--exclude-standard").splitlines()
        ) == sorted(item["files"])
        save(at, f"Round {n}")
        (run / str(n)).write_text(git(at, "rev-parse", "HEAD").strip())
        (run / "state").write_text(str(n))


def step(action):
    trial = Path.cwd()
    state = trial / "state"
    at = trial / "work"
    n = int(state.read_text())

    def log(event):
        with (trial / "times").open("a") as f:
            print(event, time.time(), file=f)

    if action == "submit":
        if n < 1 or n > 5 or (trial / str(n)).exists():
            raise ValueError(n)
        save(at, f"Stage {n}")
        log(n)
        (trial / str(n)).write_text(git(at, "rev-parse", "HEAD").strip())
        if n in (3, 5):
            print("STOP. Return now.")
            return
    elif action != "begin" or n not in (0, 3):
        raise ValueError(action)
    n += 1
    state.write_text(str(n))
    if n == 3:
        fast_path(at)
    log("start")
    print(requests[n - 1])
    print(
        "Keep all earlier requirements except explicit overrides. Include Rust regression tests. Preserve the existing public API and crate structure. Use offline cargo. Submit from the parent via the same driver using submit."
    )


if __name__ == "__main__":
    if sys.argv[1] == "replay":
        prepare()
        restore()
    elif sys.argv[1] == "init":
        prepare()
    else:
        step(sys.argv[1])
