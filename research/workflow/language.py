"""Evaluate independent text-to-edit requests, live with MLX or from recorded replies."""
import argparse
import json
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
from mlx_intent import infer, load_local, local_model


def native_examples(cmd, project, plan, examples):
    subprocess.run(cmd+["sync","--apply",str(plan),"--yes"], check=True, capture_output=True, timeout=30)
    contract = project/"circuit.json"
    schema = json.loads(contract.read_text())
    node = examples[0]["node"]
    assert all(e["node"] == node for e in examples)
    names = [p["id"] for p in next(n for n in schema["nodes"] if n["id"] == node)["outputs"]]
    # Supply the inputs to the native runner, with no expected answers in its schema.
    schema.setdefault("scenarios",[]).append(dict(node=node,name="Independent",rows=[e["inputs"] for e in examples]))
    contract.write_text(json.dumps(schema,ensure_ascii=False))
    result = subprocess.run(cmd+["verify","--mir","--native","--strict","--json"],
                            timeout=120,capture_output=True,text=True)
    if not result.stdout:
        return {"error":result.stderr[-400:]}
    report = json.loads(result.stdout)
    checks = {c["node"]:c for c in report["checks"]}
    observed = [x for x in (checks[node].get("native") or {}).get("observations",[])
                if x["origin"].startswith("Independent · ")]
    matches = []
    for i,e in enumerate(examples):
        if i >= len(observed) or observed[i]["inputs"] != e["inputs"]:
            matches.append(False)
            continue
        actual = observed[i]["actual"]
        results = dict(zip(names,actual.get("values", [])))
        matches.append(actual["status"]=="returned" and observed[i]["differs"] is False
                       and all(results.get(k)==v for k,v in e["outputs"].items()))
    return dict(exit=result.returncode, checks={id:c["status"] for id,c in checks.items()},
                matches=matches, observed=observed,
                reasons=[c.get("native_error") or c["reason"] for c in checks.values()
                         if c.get("native_error") or c["status"]!="proved"])


def attempt(exe, model, tokenizer, case, folder, reply, native):
    project = folder/"project"
    if case["kind"] == "create":
        project.mkdir()
    else:
        shutil.copytree(ROOT/"examples/payouts",project,ignore=shutil.ignore_patterns("target",".circuit-cache"))
    plan = folder/"plan.json"
    cmd = [str(exe), "-C", str(project)]
    request = json.loads(subprocess.check_output(cmd + ["inspect", "--agent"]))
    proposal = infer(model, tokenizer, dict(request, text=case["text"])) if reply is None else reply
    row = {"text": case["text"], "reply": {k: v for k, v in proposal.items() if k != "revision"}}
    if proposal.get("question"):
        return dict(row, outcome="clarified" if case["kind"] == "question" else "asked")
    def check(*extra):
        result = subprocess.run(cmd + ["sync", "--changes", "-", "--json", *extra],
                                text=True, capture_output=True, input=json.dumps(proposal), timeout=90)
        if result.returncode not in (0, 3):
            raise ValueError(result.stderr[-350:])
        return json.loads(result.stdout)
    try:
        plain = check()
    except ValueError as exc:
        return dict(row, outcome="error", error=str(exc))
    row["ready_without_examples"] = plain["ready"]
    if case["kind"] == "question":
        return dict(row, outcome="unsolicited")
    examples = folder / "expect.json"
    examples.write_text(json.dumps(case["expect"]))
    try:
        with_examples = check("--expect",str(examples),"--out",str(plan))
    except ValueError as exc:
        return dict(row, outcome="interface", error=str(exc))
    samples = with_examples["examples"]
    row["matched"] = [x["matched"] for x in samples]
    row["outcome"] = "matched" if (len(samples) == len(case["expect"]) and all(row["matched"])
                                    and with_examples["ready"]) else "blocked"
    if with_examples["conflicts"]:
        row["conflicts"] = with_examples["conflicts"]
    if native and row["outcome"]=="matched":
        row["native"]=native_examples(cmd,project,plan,case["expect"])
    return row


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin",type=Path,default=ROOT/"target/release/circuit")
    parser.add_argument("--out",type=Path,required=True)
    parser.add_argument("--native",action="store_true",help="Compile and run accepted examples in disposable copies")
    parser.add_argument("--replies",type=Path,help="JSON list, in the same order as requests.json")
    args = parser.parse_args()
    if args.out and args.out.exists():
        parser.error(f"Output already exists: {args.out}")
    rows = []
    cases = json.loads((HERE/"requests.json").read_text())
    if args.replies:
        model = tokenizer = None
        replies = json.loads(args.replies.read_text())
        if len(replies) != len(cases) or not all(isinstance(row,dict) for row in replies):
            raise SystemExit("Expected a reply for each request.")
    else:
        model, tokenizer = load_local()
        replies = [None]*len(cases)
    for index, case in enumerate(cases, 1):
        start = time.monotonic()
        with TemporaryDirectory() as tmp:
            try:
                row = attempt(args.bin.resolve(),model,tokenizer,case,Path(tmp),replies[index-1],args.native)
            except Exception as exc:
                row = dict(text=case["text"], outcome="error",error=str(exc)[:400])
        row["seconds"] = round(time.monotonic()-start, 2)
        print(index, row["outcome"], row.get("ready_without_examples"),row.get("matched"), row["seconds"], flush=True)
        rows.append(row)
    report = {"model":args.replies.name if args.replies else local_model().name,"rows":rows}
    args.out.write_text(json.dumps(report,ensure_ascii=False,indent=2)+"\n")
