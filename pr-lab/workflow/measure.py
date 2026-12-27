"""Measure the local review path on the fixed public sample. No PR code is run."""
import argparse
from collections import Counter
import json
import os
from pathlib import Path
from statistics import median
import subprocess as sp
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]

def analyse(item, binary, rounds, budget, folder):
    local = item["local"]
    repo = ROOT / local["folder"]
    assert not any((f.get(side) or {}).get("omitted") for f in item["files"] for side in ("before","after"))
    cmd = [str(binary),"-C",str(repo),"review","--base",local["base"],"--head",local["head"],
           "--budget",budget,"--json"]
    times = []
    for _ in range(rounds):
        t = time.monotonic()
        result = sp.run(cmd,env=os.environ.copy(),capture_output=True,timeout=240)
        times.append(round(1000 * (time.monotonic() - t)))
        if result.returncode:
            return {"url": item["url"], "failure":result.stderr.decode(errors="replace")[:450]}
        data = json.loads(result.stdout)
        assert data["base"] == local["base"] and data["head"] == local["head"]
    if folder:
        folder.mkdir(parents=True,exist_ok=True)
        (folder / (str(item["number"]) + ".json")).write_bytes(result.stdout)
    files = data["files"]
    by_type = Counter(ch["status"] for ch in data["checks"])
    rust = [f for f in files if f["path"].endswith(".rs")]
    gaps = [f for f in files if f["note"] or f["uncovered_before"] or f["uncovered_after"]]
    deltas = Counter(x["kind"] for x in data["shifts"])
    by_cause = Counter(c.get("blocker", c["reason"]) for c in data["checks"] if c["status"]=="open")
    signatures = Counter("+".join(sorted(c["signature_blockers"])) for c in data["checks"] if c.get("signature_blockers"))
    traces = [c["trace"] for c in data["checks"] if "trace" in c]
    fragments = [c["fragment"] for c in data["checks"] if "fragment" in c]
    return dict(url=item["url"],size=item["selection"]["target"],lines=item["selection"]["size_lines"],
                paths_github=item["changed_files"],paths_git=len(files),rust=len(rust),gaps=len(gaps),
                parsed_rust_with_sections=sum(bool(f["sections"]) for f in rust),
                before=len(data["before"]),after=len(data["after"]),local_comparisons=len(data["shifts"]),
                kinds=dict(deltas),scalar=dict(by_type),open_reasons=dict(by_cause),signature_sets=dict(signatures),
                traces=dict(Counter(t["status"] for t in traces)),
                trace_gaps=dict(Counter(t["reason"].split(" · строка")[0] for t in traces if t["status"]=="open")),
                reordered=sum(len(t.get("reordered", [])) for t in traces),
                fragments=dict(Counter(f["status"] for f in fragments)),
                conditional=dict(Counter(x["decision"]["status"] for x in data["shifts"] if x.get("decision"))),
                assertions={k:len(data["assertions"][k]) for k in ("before", "after")},
                text_change=dict(Counter(f["text_change"] for f in files if f.get("text_change"))),
                output_bytes=len(result.stdout),wall_ms=times,median_ms=median(times))

if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin",type=Path,default=ROOT / "target/release/circuit")
    parser.add_argument("--pairs",type=Path,default=HERE / "pairs.json")
    parser.add_argument("--out",type=Path)
    parser.add_argument("--cache",type=Path)
    parser.add_argument("--rounds",type=int,default=3)
    parser.add_argument("--budget",default="5s")
    args=parser.parse_args()
    assert args.rounds > 0
    rows=[]
    for item in json.loads(args.pairs.read_text()):
        row=analyse(item,args.bin.resolve(),args.rounds,args.budget,args.cache)
        rows.append(row)
        print(item["repo"],item["number"],{k:row.get(k) for k in ("median_ms","paths_git","gaps","before","after","local_comparisons","scalar","failure")},flush=True)
    if args.out:
        report={"command":"review --json","budget":args.budget,"rounds":args.rounds,"rows":rows}
        args.out.write_text(json.dumps(report,ensure_ascii=False,indent=2)+"\n")
    if any(r.get("failure") for r in rows):
        raise SystemExit(1)
