"""Extract the fixed review census without building or running upstream code.

The review command reads the two Git revisions and emits source lines for each
matched function. A zero analysis budget keeps enumeration independent of SMT
and trace time. Sources retain their original indentation and attributes.
"""

import argparse
from collections import defaultdict
import json
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]


def sections(report, side):
    result = defaultdict(list)
    for section in report[side]:
        result[(section["path"], section["flow"]["name"])].append(section)
    return result


def extract(item, report):
    before = sections(report, "before")
    after = sections(report, "after")
    files = {f["path"]: f for f in report["files"]}
    for check in report["checks"]:
        path, name = check["path"], check["function"]
        file = files[path]
        a = before[(file.get("before_path"), name)]
        b = after[(file.get("after_path"), name)]
        blockers = set(check.get("signature_blockers", []))
        if len(a) != 1 or len(b) != 1:
            blockers.add("ambiguous_source")
        for side in (a, b):
            if len(side) == 1 and side[0]["flow"].get("guards"):
                blockers.add("cfg")
        yield dict(
            repo=item["repo"],
            number=item["number"],
            path=path,
            function=name,
            before=a[0]["source"] if len(a) == 1 else "",
            after=b[0]["source"] if len(b) == 1 else "",
            blockers=sorted(blockers),
            before_start=a[0]["flow"]["start"] if len(a) == 1 else None,
            after_start=b[0]["flow"]["start"] if len(b) == 1 else None,
            before_path=file.get("before_path"),
            after_path=file.get("after_path"),
        )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin", type=Path, default=ROOT / "target/release/circuit")
    parser.add_argument("--pairs", type=Path, default=HERE.parent / "workflow/pairs.json")
    parser.add_argument("--cache", type=Path)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    rows = []
    for item in json.loads(args.pairs.read_text()):
        local = item["local"]
        cache = args.cache / (str(item["number"]) + ".json") if args.cache else None
        if cache and cache.exists():
            report = json.loads(cache.read_text())
        else:
            cmd = [
                str(args.bin.resolve()),
                "-C",
                str(ROOT / local["folder"]),
                "review",
                "--base",
                local["base"],
                "--head",
                local["head"],
                "--budget",
                "0",
                "--json",
            ]
            raw = subprocess.check_output(cmd)
            report = json.loads(raw)
            if cache:
                cache.parent.mkdir(parents=True, exist_ok=True)
                cache.write_bytes(raw)
        if report["base"] != local["base"] or report["head"] != local["head"]:
            raise ValueError("Cached revisions differ from the fixed sample")
        rows.extend(extract(item, report))
        print(item["repo"], item["number"], len(report["checks"]), flush=True)
    args.out.write_text(json.dumps(rows, ensure_ascii=False, indent=2) + "\n")
    print("Total", len(rows))


if __name__ == "__main__":
    main()
