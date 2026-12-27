"""Join successful rustc builds to the original PR census. Run from the project root."""

from collections import Counter, defaultdict
import json
import os
import sys
import re
import subprocess
from pathlib import Path
import argparse

root = Path.cwd()
lab = Path(os.environ.get("CIRCUIT_LAB", root / ".tools/compiler-build"))
sources = root / ".tools/compiler-sources"
here = Path(__file__).resolve().parent
sys.path.insert(0, str(root / "compiler"))


def matrix(host=None):
    command = ["bash", str(here / "compiler_build.sh"), "--list"]
    if host:
        command.append(host)
    paths = subprocess.check_output(command, cwd=root, text=True).splitlines()
    if len(paths) != len(set(paths)):
        raise ValueError("Duplicate build configurations in matrix")
    return set(paths)


def inspect_matrix(directory, expected):
    found = {
        p.relative_to(directory).as_posix()
        for side in ("base", "head")
        for p in directory.glob(f"[0-9]*/**/{side}")
        if p.is_dir()
    }
    incomplete = []
    valid = set()
    for name in sorted(found & expected):
        path = directory / name
        files = list(path.glob("*.jsonl"))
        if not (path / "ok").is_file() or not any(f.stat().st_size for f in files):
            incomplete.append(name)
            continue
        for file in files:
            if file.stat().st_size:
                with file.open("rb") as stream:
                    stream.seek(-1, 2)
                    if stream.read(1) != b"\n":
                        incomplete.append(name)
                        break
        else:
            valid.add(name)
    return valid, dict(
        complete=valid == expected and not (found - expected),
        missing=sorted(expected - found),
        incomplete=sorted(incomplete),
        extra=sorted(found - expected),
    )


def read(n, side, which, rows, valid_builds=None):
    index = defaultdict(list)
    directory = sources / str(n) / side
    lines = {}
    for i, r in enumerate(rows):
        if r[which + "_start"]:
            path = r[which + "_path"]
            if path not in lines:
                lines[path] = (directory / path).read_text().splitlines()
            start = r[which + "_start"] - 1
            if (
                "\n".join(lines[path][start : start + 1 + r[which].count("\n")])
                != r[which]
            ):
                raise ValueError(f"{n} {side} {path} does not match review")
            index[path, r["function"].split("::")[-1].removeprefix("r#")].append(i)
    result = defaultdict(list)
    marker = f"/.tools/compiler-sources/{n}/{side}/".encode()
    files = {json.dumps(path, ensure_ascii=False).encode()[1:-1]: path for path in lines}
    filename = re.compile(rb'"file":("(?:[^"\\]|\\.)*")')
    for success in sorted((lab / str(n)).glob("**/" + side + "/ok")):
        if (
            valid_builds is not None
            and success.parent.relative_to(lab).as_posix() not in valid_builds
        ):
            continue
        config = str(success.parent.parent.relative_to(lab / str(n)))
        found_source = False
        for path in success.parent.glob("*.jsonl"):
            with path.open("rb") as f:
                for line in f:
                    match = filename.search(line)
                    if match is None:
                        if b'"external":' in line and "external" in json.loads(line):
                            continue
                        raise ValueError(f"Invalid compiler row: {path}")
                    _, separator, suffix = match[1][1:-1].rpartition(marker)
                    if not separator:
                        continue
                    found_source = True
                    relative = files.get(suffix)
                    if relative is None:
                        continue
                    d = json.loads(line)
                    if d["expanded"]:
                        continue
                    for i in index[relative, d["name"].removeprefix("r#")]:
                        start = rows[i][which + "_start"]
                        if start <= d["line"] <= start + rows[i][which].count("\n"):
                            d.pop("mir", None)
                            result[i, config, d["crate"], d["target"]].append(d)
        if not found_source:
            raise ValueError(
                f"{success.parent}: no source facts under {marker.decode()}. "
                "Check the archived PR, revision and source layout."
            )
    return {key: items[0] for key, items in result.items() if len(items) == 1}


def measure(n, rows, seconds, complete=True, valid_builds=None):
    left = read(n, "base", "before", rows, valid_builds)
    right = read(n, "head", "after", rows, valid_builds)
    from composition import Context, definitions, obligations

    by_row = defaultdict(list)
    for k in sorted(left.keys() & right.keys()):
        by_row[k[0]].append((k[1], left[k], right[k]))
    seen = {k[0] for k in left} | {k[0] for k in right}
    graphs = {}
    contexts = {}
    for i, row in enumerate(rows):
        pairs = by_row[i]
        flags = {
            "paired": bool(pairs),
            "only_partial": not pairs and i in seen,
            "unmapped": i not in seen,
        }
        verdict = "unknown"
        evidence = []
        dependencies = []
        for cfg, a, b in pairs:
            if a["body"] != b["body"]:
                continue
            if cfg not in graphs:
                graphs[cfg] = tuple(
                    definitions(lab / str(n) / cfg / side) for side in ("base", "head")
                )
            dependencies.append(dict(config=cfg, **obligations(a, b, *graphs[cfg])))
        if dependencies:
            flags["local_chain"] = any(d["definitions"] > 1 for d in dependencies)
            flags["open_dependency"] = any(d["open"] for d in dependencies)
        if pairs:
            facts = [d for _, a, b in pairs for d in (a, b)]
            calls = [c for d in facts for c in d["calls"]]
            flags.update(
                calls=bool(calls),
                indirect=any("indirect" in c for c in calls),
                unresolved=any(not c.get("instance") for c in calls),
                drops=any(d["drop"] for d in facts),
                generic=any(d["generic"] for d in facts),
                async_fn=any("async fn " in row[s] for s in ("before", "after")),
                matching_hash=all(a["body"] == b["body"] for _, a, b in pairs),
                supported_caller=any(
                    d.get("program")
                    and any(t[0] == "call" for _, t in d["program"]["blocks"])
                    for d in facts
                ),
                no_calls_or_drops=not calls and not any(d["drop"] for d in facts),
            )
            for cfg, a, b in pairs:
                if a.get("program") is None or b.get("program") is None:
                    continue
                from scalar import compare

                flags["scalar"] = True
                programs = [a["program"], b["program"]]
                if any(
                    term[0] == "call"
                    for program in programs
                    for _, term in program["blocks"]
                ):
                    if cfg not in contexts:
                        contexts[cfg] = [
                            Context(lab / str(n) / cfg / side)
                            for side in ("base", "head")
                        ]
                    programs = [
                        dict(p, context=c) for p, c in zip(programs, contexts[cfg])
                    ]
                    flags["composed"] = True
                comparison = compare(*programs, seconds=seconds)
                if "context" in programs[0]:
                    comparison["proved_inputs"] = [len(c.proved) for c in contexts[cfg]]
                    comparison["reused"] = [c.reused for c in contexts[cfg]]
                evidence.append(dict(config=cfg, **comparison))
            if any(e["status"] == "different" for e in evidence):
                verdict = "different"
            elif (
                complete
                and len(evidence) == len(pairs)
                and all(e["status"] == "equal" for e in evidence)
            ):
                verdict = "equal"
        yield dict(
            number=n,
            path=row["path"],
            function=row["function"],
            configs=[t[0] for t in pairs],
            metrics=[k for k, v in flags.items() if v],
            status=verdict,
            dependencies=dependencies,
            evidence=evidence,
        )


def summary(items):
    return dict(
        total=len(items),
        **Counter(r["status"] for r in items),
        **Counter(k for r in items for k in r["metrics"]),
    )


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--seconds", type=float, default=5, help="wall time per scalar comparison"
    )
    parser.add_argument("--out", type=Path, default=lab / "summary.json")
    parser.add_argument(
        "--allow-partial",
        action="store_true",
        help="report incomplete matrices explicitly",
    )
    parser.add_argument(
        "--matrix-host", help="host triple used by the build machine, if different"
    )
    args = parser.parse_args()
    if not lab.is_dir():
        parser.error(f"No compiler output at {lab}")
    expected = matrix(args.matrix_host)
    accepted, completeness = inspect_matrix(lab, expected)
    if not completeness["complete"] and not args.allow_partial:
        parser.error(
            "Incomplete or unexpected build outputs: " + json.dumps(completeness)
        )
    details_path = args.out.with_suffix(".details.json")
    if args.out == details_path or args.out.exists() or details_path.exists():
        parser.error("Choose a new --out path; existing reports are not overwritten")
    incomplete_prs = {name.split("/", 1)[0] for name in expected - accepted}
    census = json.loads((root / ".tools/compiler-sample/rows.json").read_text())
    sample = json.loads((here.parent / "workflow/measured.json").read_text())["rows"]
    totals = {}
    details = []
    for item in sample:
        n = int(item["url"].split("/")[-1])
        rows = [r for r in census if r["number"] == n]
        if any(r["repo"] not in item["url"] for r in rows) or len(rows) != sum(
            item["scalar"].values()
        ):
            raise ValueError(f"Census changed for {n}")
        results = list(
            measure(n, rows, args.seconds, str(n) not in incomplete_prs, accepted)
        )
        totals[n] = summary(results)
        print(n, totals[n], flush=True)
        details.extend(results)
    imported = Counter()
    for marker in lab.glob("[0-9]*/**/ok"):
        if marker.parent.relative_to(lab).as_posix() not in accepted:
            continue
        paths = set()
        for artifact in marker.parent.glob("*.jsonl"):
            with artifact.open("rb") as lines:
                for line in lines:
                    if b'"external":' in line:
                        record = json.loads(line)
                        if "external" in record:
                            paths.add(record["def"])
        imported["definitions_per_build_sum"] += len(paths)
        imported["builds_with_external_mir"] += bool(paths)
    report = dict(
        matrix=completeness,
        imports=dict(imported),
        builds=len(accepted),
        total=summary(details),
        other_prs=summary([r for r in details if r["number"] != 7248]),
        prs=totals,
        results=[r for r in details if r["evidence"] or r["dependencies"]],
    )
    print(report["total"])
    details_path.write_text(json.dumps(details, indent=2) + "\n")
    args.out.write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    main()
