"""Native regression replays on pinned Apache DataFusion workspaces."""
import argparse
import io
import json
import os
from pathlib import Path
import re
import subprocess as sp
import tarfile
import tempfile

ROOT = Path(__file__).resolve().parents[2]
CACHE = ROOT / ".tools/pr-lab/physical"
QUEUE = ("4be10593e87e04364389b01bcd756754f0af3640", "11673761a9e6e06e241e8cb36a6e78f442fb50a6")
JOIN = ("f72a45b370589a349a9c8345db68819f7aeb56b0", "30bea7d1d35ca950eac81a83a5eaeb74cb0c1ddf")
CHANNEL = "datafusion/physical-plan/src/coalesce_partitions.rs"

def source(sha):
    assert sha in QUEUE + JOIN
    root = CACHE / sha
    if (root / "Cargo.toml").is_file():
        return root
    CACHE.mkdir(parents=True, exist_ok=True)
    raw = sp.check_output(["gh", "api", "repos/apache/datafusion/tarball/" + sha])
    with tarfile.open(fileobj=io.BytesIO(raw), mode="r:gz") as archive, tempfile.TemporaryDirectory(dir=CACHE) as d:
        archive.extractall(d, filter="data")
        child, = Path(d).iterdir()
        if not child.name.endswith(sha[:7]):
            raise RuntimeError(f"Unexpected GitHub archive root {child.name}")
        child.rename(root)
    return root

def build_env(folder):
    home = CACHE / "build-home"
    home.mkdir(parents=True, exist_ok=True)
    sysroot = Path(sp.check_output(["rustc", "--print", "sysroot"], text=True).strip())
    return dict(PATH=f"{sysroot}/bin:/opt/homebrew/bin:{os.defpath}", HOME=str(home),
                TMPDIR=str(home), CARGO_HOME=str(home / ".cargo"),
                CARGO_BUILD_JOBS="3", CARGO_INCREMENTAL="0",
                CARGO_PROFILE_TEST_DEBUG="0", CARGO_PROFILE_DEV_DEBUG="0",
                CARGO_TARGET_DIR=str(folder / "target"))

def copy(sha, dest):
    import shutil
    return shutil.copytree(source(sha), dest, symlinks=True)

def queue_source():
    post = (source(QUEUE[1]) / CHANNEL).read_text()
    helper = post[post.index("    fn large_state_batch()"):].split("\n    }", 1)[0] + "\n    }\n"
    method = "test_coalesce_partitions_frees_spilled_batches"
    test = post[post.index("    #[tokio::test]\n    async fn " + method):].split("\n    }", 1)[0] + "\n    }\n"
    assert 'assert_eq!(in_memory, 0,' in test
    instrumented = test.replace("        assert_eq!(in_memory,", '        eprintln!("CIRCUIT measured={} live={in_memory}", produced.len());\n        assert_eq!(in_memory,')
    return method, helper, test, instrumented

def run_queue(sha):
    name, helper, test, instrumented = queue_source()
    folder = CACHE / ("queue-"+sha[:8])
    if not (folder / "Cargo.toml").is_file():
        copy(sha, folder)
    orig = (source(sha) / CHANNEL).read_text()
    if sha == QUEUE[0]:
        assert name not in orig and "fn large_state_batch()" not in orig
        assert orig.count("mod tests {\n") == 1
        code = orig.replace("mod tests {\n", "mod tests {\n    use arrow::datatypes::SchemaRef;\n"+helper+instrumented,1)
    else:
        assert orig.count(test) == 1
        code = orig.replace(test, instrumented)
    if (folder / CHANNEL).read_text() != code:
        (folder / CHANNEL).write_text(code)
    return test_command(folder, ["-p","datafusion-physical-plan","--lib", name, "--", "--nocapture"])

def test_command(folder, arguments):
    log = CACHE / (folder.name + ".log")
    with log.open("w") as f:
        result = sp.run(["cargo","test","--locked", *arguments], cwd=folder, env=build_env(folder), stdout=f, stderr=sp.STDOUT)
    data=log.read_text()
    if "test result:" not in data:
        raise RuntimeError(f"Build/test failed, see {log}\n{data[-1600:]}")
    return result.returncode, data

def join_cases():
    slt = (source(JOIN[1]) / "datafusion/sqllogictest/test_files/joins.slt").read_text()
    slt = slt[slt.index("# A key column has one distinct value"):]
    slt = slt[:slt.index("statement ok\nreset datafusion.optimizer.prefer_hash_join;")]
    cases = []
    for part in slt.split("\n\n"):
        lines = [line for line in part.strip().splitlines() if line and not line.startswith("#")]
        if not lines:
            continue
        body = "\n".join(lines[1:])
        if lines[0] == "statement ok":
            if "key_distinct_empty" in body or "physical_plan_only" in body:
                continue
            assert body.startswith(("CREATE EXTERNAL TABLE key_distinct_", "COPY (SELECT value AS id", "set datafusion.optimizer.prefer_hash_join = false;"))
            assert ("test_files/scratch/joins/key_distinct_" in body or body.startswith("set ")) and body.count(";") == 1
            cases.append({"sql":body})
        elif lines[0] in ("query I", "query II") and "key_distinct_empty" not in body:
            sql, answer = body.split("\n----\n")
            assert sql.startswith("SELECT ") and sql.count(";") == 1
            cases.append({"sql":sql, "expected":answer.strip().split()})
    assert len([x for x in cases if "expected" in x]) == 13
    return cases

def run_join(sha):
    data = join_cases()
    folder = CACHE / ("join-"+sha[:8])
    if not (folder / "Cargo.toml").is_file():
        copy(sha, folder)
    tests = folder / "datafusion/core/tests"
    for name,content in [("circuit_join.rs", Path(__file__).with_name("join.rs").read_text()), ("circuit-input.json", json.dumps(data))]:
        dest = tests / name
        if not dest.exists() or dest.read_text() != content:
            dest.write_text(content)
    return test_command(folder, ["-p","datafusion","--no-default-features","--features","sql,parquet","--test","circuit_join","--","--nocapture"])

def replay(rounds):
    result = {"queue": [], "joins":[]}
    for i,sha in enumerate(QUEUE):
        print("CoalescePartitionsExec", sha, flush=True)
        code, log = run_queue(sha)
        assert bool(code) == (i == 0)
        pairs = re.findall(r"CIRCUIT measured=(\d+) live=(\d+)", log)
        assert len(pairs) == 1
        for _ in range(1, rounds):
            code, log = run_queue(sha)
            assert bool(code) == (i == 0)
            pairs.extend(re.findall(r"CIRCUIT measured=(\d+) live=(\d+)", log))
        assert pairs == [("8", "4" if i==0 else "0")] * rounds, pairs
        result["queue"].append({"sha":sha, "produced":int(pairs[0][0]), "live":[int(p[1]) for p in pairs]})
    for index, sha in enumerate(JOIN):
        print("JOIN", sha, flush=True)
        code, log = run_join(sha)
        assert bool(code) == (index == 0)
        rows = [json.loads(line[8:]) for line in log.splitlines() if line.startswith("CIRCUIT ")]
        assert len(rows) == 13
        for i,row in enumerate(rows):
            plan=re.sub(r"(?:/)?"+re.escape(str(CACHE).lstrip("/"))+r"/build-home/[^/]+/", "", row["plan"])
            assert str(ROOT).lstrip("/") not in plan
            observation={"values":row["output"],"physical_plan":plan.rstrip()}
            if index==0:
                result["joins"].append({"sql":row["sql"],"expected":row["expected"], "before":observation})
            else:
                entry = result["joins"][i]
                assert entry["sql"]==row["sql"] and entry["expected"]==row["expected"]
                entry["after"] = observation
        hits=sum(row["output"] != row["expected"] for row in rows)
        print("Disagreements", hits, "/", len(rows), flush=True)
        assert hits == (12 if index==0 else 0)
    result["join_revisions"]=JOIN
    return result

if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rounds",type=int,default=5)
    parser.add_argument("--output",type=Path)
    args=parser.parse_args()
    if args.rounds<1:
        parser.error("--rounds must be positive")
    observations=replay(args.rounds)
    if args.output:
        with args.output.open("x") as file:
            json.dump(observations,file,ensure_ascii=False,indent=2)
            file.write("\n")
    print("Queue", observations["queue"])
