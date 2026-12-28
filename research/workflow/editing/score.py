"""Evaluate saved snapshots without running their build scripts or reading agent tests."""

import json
from pathlib import Path
import subprocess
import tempfile

from pilot import cases, root

cli = Path("target/release/circuit").resolve()


def inputs(case, step):
    if case == "screen":
        for x in range(256):
            for plain in range(1 + (step >= 2)):
                yes = x in (127, 194, 216, 226, 239) or x < 32 and x not in (9, 10, 12)
                if plain and x >= 128:
                    yes = False
                if x == 32:
                    yes = step < 5 or plain
                if step >= 4 and (x == 160 or x == 9 and plain):
                    yes = True
                yield [x, plain], bool(yes)
    elif case == "escape":
        for x in range(256):
            for controls in (False, True):
                for html in range(1 + (step >= 2)):
                    yes = x in (34, 92) or controls and (x < 32 or x == 127)
                    if html and x in (38, 60, 62):
                        yes = True
                    if step >= 4 and controls and x in (9, 47):
                        yes = html
                    if step == 5 and x == 127:
                        yes = controls and html
                    yield [x, controls, html], bool(yes)
    elif case == "space":
        for x in [*range(65537), 0x10FFFF, 2**32 - 1]:
            for space in (False, True):
                for strict in range(1 + (step >= 2)):
                    accepted = {8206}
                    if not strict:
                        accepted.add(8207)
                        if step < 5:
                            accepted.add(65279)
                        if step >= 4:
                            accepted.add(8203)
                    elif step >= 4:
                        accepted.add(65279)
                    yield [x, space, strict], space or x in accepted
    elif case == "row":
        for x in [*range(65537), *(2**32 - i for i in range(1, 34))]:
            for compact in range(1 + (step >= 2)):
                align = 8
                if compact and x <= 64 or step == 5 and not compact and x <= 255:
                    align = 4
                if step >= 4 and x > 255 and (not compact or x > 511):
                    align = 16
                yield [x, compact], (-x) % align


def checks(case, step):
    name, parameters, _, _, _, _ = cases[case]
    n = parameters.count(",") + 1 + (step >= 2)
    rows = []
    for args, expected in inputs(case, step):
        values = [args[0], *map(bool, args[1:n])]
        rows.append(" ".join(str(x).lower() for x in [*values, expected]))
    types = [x.split(": ")[1] for x in parameters.split(", ")]
    if step >= 2:
        types.append("bool")
    call = ",".join(f"fields.next().unwrap().parse::<{t}>().unwrap()" for t in types)
    harness = f"""extern crate sample;
fn main() {{
    for row in include_str!("inputs").lines() {{
        let mut fields=row.split_whitespace();
        assert_eq!(sample::{name}({call}),fields.next().unwrap().parse().unwrap(),"{{row}}");
    }}
}}"""
    return harness, "\n".join(rows)


def test(src, tmp):
    for args in [
        [
            "rustc",
            "--edition=2021",
            "--crate-type=lib",
            "--crate-name=sample",
            src,
            "-o",
            "libsample.rlib",
        ],
        [
            "rustc",
            "--edition=2021",
            "check.rs",
            "--extern",
            "sample=libsample.rlib",
            "-o",
            "check",
        ],
        ["./check"],
    ]:
        proc = subprocess.run(args, cwd=tmp, capture_output=True, text=True, timeout=30)
        if proc.returncode:
            return "compile" if args[0] == "rustc" else "mismatch"
    return "pass"


def correspondence(snap, *flags):
    result = subprocess.run(
        [cli, "-C", snap, "verify", "--strict", "--json", *flags],
        capture_output=True,
        timeout=30,
    )
    report = json.loads(result.stdout)
    checks = report["checks"]
    if (
        result.returncode == 0
        and checks
        and all(x["status"] == "proved" for x in checks)
    ):
        return "proved"
    return [x.get("reason", x["status"]) for x in checks] or ["uncovered"]


def score(base, i):
    case, mode = base.name.split("-")
    snap = (base / str(i)).resolve()
    src = snap / "src/lib.rs"
    harness, rows = checks(case, i)
    with tempfile.TemporaryDirectory(dir=root) as temp:
        path = Path(temp).resolve()
        (path / "check.rs").write_text(harness)
        (path / "inputs").write_text(rows)

        def grade(source):
            verdict = test(source, path)
            if case == "space" and i >= 4 and verdict == "mismatch":
                # Two defensible readings of the fourth instruction.
                alt = rows.replace(
                    "\n8203 true true true\n", "\n8203 true true false\n"
                )
                assert rows != alt
                (path / "inputs").write_text(alt)
                other = test(source, path)
                (path / "inputs").write_text(rows)
                if other == "pass":
                    return "exception priority"
            return verdict

        result = dict(inputs=rows.count("\n") + 1, rust=grade(src))
        if i >= 3:
            result["manual"] = (
                "// Manual hot path\n    " + cases[case][4]
            ) in src.read_text()
        if mode == "schema":
            build = subprocess.run(
                [cli, "-C", snap, "compile", "--out", path / "generated"],
                capture_output=True,
            )
            result["schema"] = (
                grade(path / "generated/src/lib.rs")
                if not build.returncode
                else "generation failed"
            )
            (snap / "Cargo.toml").write_text(
                '[package]\nname="sample"\nversion="0.1.0"\nedition="2021"\n'
            )
            subprocess.run(
                ["cargo", "generate-lockfile", "--offline"], cwd=snap, check=True
            )
            result["strict"] = correspondence(snap)
            result["mir"] = correspondence(snap, "--mir")
            if i >= 3 and result["manual"]:
                control = path / "without-branch"
                (control / "src").mkdir(parents=True)
                (control / "circuit.json").write_bytes(
                    (snap / "circuit.json").read_bytes()
                )
                branch = "// Manual hot path\n    " + cases[case][4]
                (control / "src/lib.rs").write_text(
                    src.read_text().replace(branch, "", 1)
                )
                result["without_branch"] = correspondence(control)
        if mode == "text":
            result["notes"] = (snap / "RULES.md").exists()
    return result


if __name__ == "__main__":
    results = {}
    # Replay the archived function bodies and models, without the original test trees.
    root.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=root) as temp:
        for line in (
            Path(__file__).with_name("submissions.jsonl").read_text().splitlines()
        ):
            item = json.loads(line)
            base = Path(temp) / item["run"]
            i = item["step"]
            snap = base / str(i)
            (snap / "src").mkdir(parents=True)
            (snap / "src/lib.rs").write_text(item["source"])
            if "model" in item:
                (snap / "circuit.json").write_text(item["model"])
            if "rules" in item:
                (snap / "RULES.md").write_text(item["rules"])
            result = score(base, i)
            result["seconds"] = item["seconds"]
            results.setdefault(base.name, []).append(result)
            print(base.name, i, result, flush=True)
    (root / "scores.json").write_text(json.dumps(results, indent=2) + "\n")
