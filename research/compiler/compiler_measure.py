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


def read(n, side, which, rows, valid_builds=None, diagnostics=None):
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
    configs = set()
    external_failures = {}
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
        configs.add(config)
        found_source = False
        for path in success.parent.glob("*.jsonl"):
            with path.open("rb") as f:
                for line in f:
                    match = filename.search(line)
                    if match is None:
                        if b'"external":' in line:
                            record = json.loads(line)
                            if "external" in record:
                                if (
                                    diagnostics is not None
                                    and record.get("program") is None
                                    and record.get("unsupported") is not None
                                    and "def" in record
                                ):
                                    external_failures.setdefault(
                                        (config, record["def"]), record
                                    )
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
    if diagnostics is not None:
        present = {(i, config) for i, config, _, _ in result}
        definitions = defaultdict(set)
        for (i, config, _, _), items in result.items():
            if len(items) > 1:
                definitions[i, "ambiguous definition"].add(config)
        for config in configs:
            for i in range(len(rows)):
                if (i, config) not in present:
                    definitions[i, "missing definition"].add(config)
        for (i, operation), definition_configs in definitions.items():
            diagnostics.append(
                dict(
                    row=i,
                    side=which,
                    stage="definition",
                    operation=operation,
                    configs=sorted(definition_configs),
                    count=len(definition_configs),
                )
            )
    if diagnostics is not None and external_failures:
        callers = defaultdict(set)
        for (i, config, _, _), facts in result.items():
            for fact in facts:
                for call in fact.get("calls", []):
                    target = call.get("id")
                    if target:
                        callers[target, config].add(i)
        for (config, def_id), record in external_failures.items():
            reason = unsupported_reason(record)
            for i in sorted(callers.get((def_id, config), ())):
                diagnostics.append(
                    dict(
                        row=i,
                        config=config,
                        side=which,
                        external=record["external"],
                        **reason,
                    )
                )
    return {key: items[0] for key, items in result.items() if len(items) == 1}


def unsupported_reason(fact):
    if fact.get("program") is not None:
        return None
    if "unsupported" not in fact:
        return dict(stage="legacy", operation="unsupported MIR")
    detail = fact["unsupported"]
    if detail is None:
        return None
    return dict(
        stage=detail.get("stage", "lowering"),
        operation=detail.get("operation", "unsupported MIR"),
        block=detail.get("block"),
        statement=detail.get("statement"),
    )


def measure(n, rows, seconds, complete=True, valid_builds=None, shared_cache=None):
    diagnostics = []
    left = read(n, "base", "before", rows, valid_builds, diagnostics)
    right = read(n, "head", "after", rows, valid_builds, diagnostics)
    diagnostics_by_row = defaultdict(list)
    for diagnostic in diagnostics:
        diagnostics_by_row[diagnostic["row"]].append(diagnostic)
    from composition import Context, definitions, obligations

    paired_keys = left.keys() & right.keys()
    by_row = defaultdict(list)
    for k in sorted(paired_keys):
        by_row[k[0]].append((k[1], left[k], right[k]))
    unmatched_by_row = defaultdict(list)
    for side, facts in (("before", left), ("after", right)):
        for key, fact in facts.items():
            if key not in paired_keys:
                unmatched_by_row[key[0]].append((side, key[1], fact))
    seen = {k[0] for k in left} | {k[0] for k in right}
    graphs = {}
    contexts = {}
    for i, row in enumerate(rows):
        row_diagnostics = list(diagnostics_by_row[i])
        pairs = by_row[i]
        flags = {
            "paired": bool(pairs),
            "only_partial": not pairs and i in seen,
            "unmapped": i not in seen,
            "bounded": False,
        }
        verdict = "unknown"
        evidence = []
        dependencies = []
        for cfg, a, b in pairs:
            for side, fact in (("before", a), ("after", b)):
                reason = unsupported_reason(fact)
                if reason:
                    row_diagnostics.append(dict(row=i, config=cfg, side=side, **reason))
            if a["body"] != b["body"]:
                continue
            if cfg not in graphs:
                graphs[cfg] = tuple(
                    definitions(lab / str(n) / cfg / side) for side in ("base", "head")
                )
            dependencies.append(dict(config=cfg, **obligations(a, b, *graphs[cfg])))
        for side, cfg, fact in unmatched_by_row[i]:
            reason = unsupported_reason(fact)
            if reason:
                row_diagnostics.append(dict(row=i, config=cfg, side=side, **reason))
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
                            Context(lab / str(n) / cfg / side, cache=shared_cache)
                            for side in ("base", "head")
                        ]
                    programs = [
                        dict(p, context=c) for p, c in zip(programs, contexts[cfg])
                    ]
                    flags["composed"] = True
                comparison = compare(*programs, seconds=seconds)
                if "bounded" in comparison:
                    flags["bounded"] = True
                if "context" in programs[0]:
                    comparison["proved_inputs"] = [len(c.proved) for c in contexts[cfg]]
                    comparison["reused"] = [c.reused for c in contexts[cfg]]
                    if shared_cache is not None:
                        comparison["cache_hits"] = [c.cache_hits for c in contexts[cfg]]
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
            diagnostics=row_diagnostics,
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
    parser.add_argument(
        "--shared-cache",
        action="store_true",
        help="reuse supported normal-return summaries across builds when driver metadata matches",
    )
    args = parser.parse_args()
    shared_cache = {} if args.shared_cache else None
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
                        if "external" in record and record.get("program") is not None:
                            paths.add(record["def"])
        imported["definitions_per_build_sum"] += len(paths)
        imported["builds_with_external_mir"] += bool(paths)
    totals = {}
    total = Counter()
    other_prs = Counter()
    first_failures = Counter()
    failure_operations = Counter()
    first_detail = True
    first_result = True
    with details_path.open("x") as details_file, args.out.open("x") as report_file:
        details_file.write("[")
        report_file.write(
            "{"
            + json.dumps(
                {
                    "matrix": completeness,
                    "imports": dict(imported),
                    "builds": len(accepted),
                }
            )[1:-1]
            + ',"results":['
        )
        for item in sample:
            n = int(item["url"].split("/")[-1])
            rows = [r for r in census if r["number"] == n]
            if any(r["repo"] not in item["url"] for r in rows) or len(rows) != sum(
                item["scalar"].values()
            ):
                raise ValueError(f"Census changed for {n}")
            results = list(
                measure(
                    n,
                    rows,
                    args.seconds,
                    str(n) not in incomplete_prs,
                    accepted,
                    shared_cache=shared_cache,
                )
            )
            totals[n] = summary(results)
            print(n, totals[n], flush=True)
            for result in results:
                if not first_detail:
                    details_file.write(",")
                details_file.write("\n" + json.dumps(result, separators=(",", ":")))
                first_detail = False
                total["total"] += 1
                total[result["status"]] += 1
                for metric in result["metrics"]:
                    total[metric] += 1
                if result["number"] != 7248:
                    other_prs["total"] += 1
                    other_prs[result["status"]] += 1
                    for metric in result["metrics"]:
                        other_prs[metric] += 1
                for diagnostic in result["diagnostics"]:
                    key = f"{diagnostic['side']}:{diagnostic['stage']}"
                    count = diagnostic.get("count", 1)
                    first_failures[key] += count
                    failure_operations[
                        diagnostic["side"], diagnostic["stage"], diagnostic["operation"]
                    ] += count
                if result["evidence"] or result["dependencies"] or result["diagnostics"]:
                    if not first_result:
                        report_file.write(",")
                    report_file.write("\n" + json.dumps(result, separators=(",", ":")))
                    first_result = False
        details_file.write("\n]\n")
        ranked_operations = [
            dict(side=side, stage=stage, operation=operation, count=count)
            for (side, stage, operation), count in sorted(
                failure_operations.items(), key=lambda item: (-item[1], item[0])
            )
        ]
        report_file.write(
            "],"
            + json.dumps(
                {
                    "total": dict(total),
                    "other_prs": dict(other_prs),
                    "prs": totals,
                    "first_failures": dict(first_failures),
                    "failure_operations": ranked_operations,
                }
            )[1:-1]
            + "}\n"
        )
    print(dict(total))


if __name__ == "__main__":
    main()
