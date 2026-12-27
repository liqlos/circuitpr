"""Check --since last-review against independently recorded pairs of revisions."""
import argparse
import json
from pathlib import Path
import subprocess
import sys
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]


def measure(item, exe, cache, reuse):
    name = item["repo"].replace("/", "-") + "-" + str(item["number"])
    dst = cache / (name + ".json")
    duration = None
    if not reuse or not dst.exists():
        start = time.monotonic()
        run = subprocess.run([sys.executable, "-B", str(ROOT / "scripts/review_pr.py"),
                              item["url"], "--since", "last-review", "--bin", str(exe), "--json"],
                             capture_output=True, timeout=360)
        duration = round(time.monotonic() - start, 2)
        if run.returncode:
            print(run.stderr.decode(errors="replace")[-400:], file=sys.stderr)
            return {"url": item["url"], "failure": run.returncode}
        data = json.loads(run.stdout)
        dst.write_bytes(run.stdout)
    else:
        data = json.loads(dst.read_bytes())
    selected = [f for f in data["files"] if f["in_full_diff"]]
    exact_pair = (item["head"] == data["head"] and item["last_human"]["commit"] == data["since"])
    row = dict(url=item["url"], review=item["last_human"]["url"], matched=exact_pair,
               since=data["since"], head=data["head"], elapsed_seconds=duration)
    if not exact_pair:
        return row
    relevant = {f[side + "_path"] for side in ("before", "after") for f in selected}
    def count(side, points):
        return sum(data[side][p["section"]]["path"] in relevant for p in points)
    row.update(paths=len(data["files"]), overlap=len(selected),
               rust=sum(f["path"].endswith(".rs") for f in selected),
               mapped=sum(bool(f["sections"]) for f in selected),
               documentation=sum(f.get("text_change") == "documentation" for f in selected),
               same_syntax=sum(f.get("text_change") == "same_syntax" for f in selected),
               shifts=count("after", (s["after"] for s in data["shifts"])),
               removed=count("before", data["assertions"]["before"]),
               added=count("after", data["assertions"]["after"]))
    return row


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin", type=Path, default=ROOT/"target/release/circuit")
    parser.add_argument("--cache", type=Path, default=ROOT/".tools/pr-lab/workflow/revisit")
    parser.add_argument("--reuse", action="store_true")
    parser.add_argument("--diverged", action="store_true")
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    if args.out and args.out.exists():
        parser.error(f"Output already exists: {args.out}")
    args.cache.mkdir(parents=True, exist_ok=True)
    cases = json.loads((HERE/"last-review.json").read_text())["pairs"]
    if args.diverged:
        source = [p for p in cases if p.get("human_comparison", {}).get("relation") == "diverged"]
    else:
        source = [p for p in cases if p.get("human_comparison", {}).get("relation") == "ahead"
                  and p["human_comparison"]["rust_text_patch_in_official_overlap"]]
    rows = []
    for case in source:
        row = measure(case, args.bin.resolve(), args.cache, args.reuse)
        rows.append(row)
        print(case["repo"],case["number"],row.get("matched"),row.get("paths"),row.get("overlap"),
              row.get("shifts"),row.get("removed"),row.get("added"),flush=True)
    args.out.write_text(json.dumps(rows, ensure_ascii=False, indent=2) + "\n")
    if not all(r.get("matched") for r in rows):
        raise SystemExit("Some PRs were unavailable or had different revisions.")


if __name__ == "__main__":
    main()
