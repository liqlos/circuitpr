"""Internal entrypoint for the two disposable Docker phases."""

import argparse
import json
from pathlib import Path
import sys
import os

from build import Library, prepare, run, packages

SIDES = ("base", "head")


def paired(review):
    def key(section):
        return section["path"], section["flow"]["name"]

    for a in review["before"]:
        for b in review["after"]:
            if key(a) == key(b) and (a["changed"] or b["changed"]):
                yield a, b


def search(review, package, target):
    from discovery import plans
    from execution import compare

    notes = [
        "Development build, default features. Outputs use Rust Debug or an observed panic.",
        "Source links point to executed regions in modified functions. They do not prove causality.",
    ]
    for side in SIDES:
        if not (Path("/") / side / "Cargo.lock").is_file():
            notes.append(
                f"{side.title()} dependencies resolved during replay. No committed Cargo.lock."
            )
    report = dict(
        base=review.get("since") or review["base"],
        head=review["head"],
        toolchain=run(["rustc", "-V"]).strip(),
        target=target,
        package=package or "Workspace",
        notes=notes,
        tried=0,
    )
    paths = list(paired(review))
    projects = [packages(Path.cwd() / side) for side in SIDES]
    matched = {}
    for pair in paths:
        owners = []
        for side, item, project in zip(SIDES, pair, projects):
            file = Path.cwd() / side / item["path"]
            options = [p for p in project if file.is_relative_to(project[p])]
            if options:
                owners.append(max(options, key=lambda p: len(project[p].parts)))
        if len(owners) == 2 and owners[0] == owners[1] and (not package or package == owners[0]):
            matched.setdefault(owners[0], []).append(pair)
    if not matched:
        report["reason"] = "No paired changed function in a common Cargo library."
        return report
    for name, pairs in matched.items():
        report["package"] = name
        try:
            libs = [Library(side, name) for side in SIDES]
            if libs[0].name != libs[1].name:
                notes.append(f"{name}: library name changed.")
                continue
            if libs[0].features != libs[1].features:
                notes.append(f"{name}: enabled features differ between revisions.")
            proposals = plans(libs[0], pairs)
            witness = compare(libs, proposals, pairs, report)
            if witness:
                report["witness"] = witness
                return report
        except RuntimeError as e:
            notes.append(f"{name}: {e}")
    report["reason"] = (
        "No stable difference reached a paired function in this search."
        if report["tried"]
        else "No common callable client completed. See build and search details."
    )
    return report


if __name__ == "__main__":
    # Keep both source trees on the Docker image toolchain even with a directory override.
    os.environ["RUSTUP_TOOLCHAIN"] = run(["rustup", "show", "active-toolchain"]).split()[0]
    parser = argparse.ArgumentParser()
    parser.add_argument("action", choices=["fetch", "search"])
    parser.add_argument("--package")
    args = parser.parse_args()
    target = run(["rustc", "--print", "host-tuple"]).strip()
    if args.action == "fetch":
        for side in SIDES:
            prepare(side, target)
    else:
        result = search(json.loads(Path("/review.json").read_text()), args.package, target)
        json.dump(result, sys.stdout)
