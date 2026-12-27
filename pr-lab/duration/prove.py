"""Check the exact constructor against the independent normalized representation."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile

import run

TOOL = Path(os.environ.get("CIRCUIT_BIN",run.ROOT / "target/debug/circuit")).resolve()
WRAPPER = """
pub fn observe(secs: i64, nanos: u32) -> (bool, i64, i32) {
    match Duration::new(secs, nanos) {
        Some(value) => (true, value.secs, value.nanos),
        None => (false, 0, 0),
    }
}
"""
LOW, HIGH = -(2**63 - 1), 2**63 - 1

def contract():
    # Derive bounds from the documented millisecond range, independently of the constructor.
    low_s, low_ms = divmod(LOW, 1000)
    high_s, high_ms = divmod(HIGH, 1000)
    def i(x):
        return {"i64": str(x)}
    def u(x):
        return {"u32": x}
    def op(code,*args):
        return {"op":code,"args":list(args)}
    def rule(name,code,*args):
        return {"id":name,**op(code,*args)}
    def ports(**fields):
        return [{"id":k,"type":v} for k,v in fields.items()]
    rules = [
        rule("normalized","lt","nanos",u(10**9)),
        rule("lower","or",op("gt","secs",i(low_s)),op("and",op("eq","secs",i(low_s)),op("ge","nanos",u(low_ms*10**6)))),
        rule("upper","or",op("lt","secs",i(high_s)),op("and",op("eq","secs",i(high_s)),op("le","nanos",u(high_ms*10**6)))),
        rule("present","and","normalized",op("and","lower","upper")),
        rule("seconds","if","present","secs",i(0)),
        rule("fraction","if","present",op("cast:i32","nanos"),{"i32":0}),
    ]
    outputs = ports(present="bool",seconds="i64",fraction="i32")
    node = dict(id="observe",kind="pure",label="Длительность",inputs=ports(secs="i64",nanos="u32"),
                outputs=outputs,bindings=rules,results=[{"ref":p["id"]} for p in outputs],
                implementation={"mode":"bound","file":"src/lib.rs","symbol":"observe"})
    scenarios = [{"name":"Соседние значения","node":"observe","rows":[
        {"secs":i(0),"nanos":u(x)} for x in [999999999,1000000000,1000000001]]}]
    return dict(format=6,entry="observe",nodes=[node],required=["observe"],scenarios=scenarios)

def check(name, path, html):
    module, _ = run.module(name, run.source(name,run.REVISIONS[name],False))
    original = module.split("\n",1)[1].split("pub fn run(")[0]
    (path/"src").mkdir()
    (path/"src/lib.rs").write_text(original + WRAPPER)
    (path/"Cargo.toml").write_text('[package]\nname="chrono_observer"\nversion="0.1.0"\nedition="2024"\n[workspace]\n')
    (path/"circuit.json").write_text(json.dumps(contract(),ensure_ascii=False,indent=2)+"\n")
    subprocess.run(["cargo","generate-lockfile","--offline"],cwd=path,check=True)
    cmd = [TOOL,"-C",path,"verify","--mir","--release","--native","--json","--budget","20s"]
    if html:
        cmd += ["--html",html]
    report = json.loads(subprocess.check_output(cmd))
    c = report["checks"][0]
    print(name,c["status"],c["reason"],c.get("native_error","")[:250])
    expected = "proved" if name=="fixed" else "refuted"
    if c["status"]!=expected:
        raise RuntimeError(f"Expected {expected} for {name}")
    p = c["proof"]
    assert c["method"] == "rustc-mir", c["method"]
    print("proof queries", p["queries"], "verification ms", c["elapsed_ms"])
    assert p["safety"]["left"] == p["safety"]["right"] == "proved"
    observations = c["native"]["observations"]
    assert all(row["differs"] is not None for row in observations)
    if expected=="refuted":
        assert c["example"]["differs"] and observations[0]["differs"]
        assert p["witness"]["nanos"]["u32"] == 10**9
        print("native", observations[0]["inputs"], observations[0]["actual"])
        assert p["intervals_complete"]
        assert len(p["regions"]) == 1, p["regions"]
        r = p["regions"][0]
        assert (int(r["secs"]["start"]),int(r["secs"]["end"]))==(LOW//1000,HIGH//1000-1),r
        assert (int(r["nanos"]["start"]),int(r["nanos"]["end"]))==(10**9,10**9),r
        print("all differences",r)
    else:
        assert not any(x["differs"] for x in observations)

if __name__ == "__main__":
    p=argparse.ArgumentParser()
    p.add_argument("--html-dir",type=Path)
    args=p.parse_args()
    run.CACHE.mkdir(exist_ok=True,parents=True)
    if args.html_dir:
        args.html_dir.mkdir(parents=True,exist_ok=True)
    for rev in run.REVISIONS:
        with tempfile.TemporaryDirectory(dir=run.CACHE) as tmp:
            check(rev,Path(tmp),args.html_dir/f"chrono-{rev}.html" if args.html_dir else None)
