"""Run the verifier in a separate process per opaque packet, then reveal assignments."""

import argparse

import gzip
import json
from pathlib import Path
import subprocess
import sys
import tempfile

import pack

HERE = Path(__file__).resolve().parent


def replay(blind, manifest, suites):
    results = {}
    for packet in sorted(blind.glob("*.json")):
        data = json.loads(packet.read_text())
        case, _ = manifest[packet.stem]
        # The verifier receives just a packet on stdin, without assignment metadata.
        packet_data = dict(traces=suites[case]["hits"], model=data)
        result = subprocess.run(
            [sys.executable, "-B", HERE / "check.py", "/dev/stdin"],
            input=json.dumps(packet_data),
            text=True,
            capture_output=True,
            check=True,
        )
        results[packet.stem] = json.loads(result.stdout)
    return results


def score(manifest, outcomes, suites):
    by_case = {}
    for ident, (case, variant) in manifest.items():
        by_case.setdefault(case, {})[variant] = outcomes[ident]
    for case, estimates in by_case.items():
        model = json.loads((HERE / "models" / case / "model.json").read_text())
        vocab = set(map(int, model["actions"]))
        inventory = json.loads((HERE / "models" / case / "events.json").read_text())
        tests = suites[case]["hits"]
        seen = {i for path in tests.values() for i in path}
        baseline = estimates["original"]
        accepted = [k for k in baseline if baseline[k] is None]
        distinct = {tuple(x for x in tests[k] if x in vocab) for k in accepted}
        assert estimates["rename"] == baseline
        result = dict(
            total=suites[case]["tests"],
            stable=len(tests),
            probes=len(inventory),
            selected=len(vocab),
            observed=sorted(vocab & seen),
            projected=len(baseline),
            accepted=len(accepted),
            distinct_accepted=len(distinct),
            unresolved=suites[case]["unstable"],
        )
        result["variants"] = {}
        for role, check in estimates.items():
            assert check.keys() == baseline.keys()
            new = [k for k in accepted if check[k] is not None]
            lost = [k for k in baseline if baseline[k] is not None and check[k] is None]
            failed = [k for k in check if check[k] is not None]
            row = dict(rejected=len(failed), new=len(new), recovered=len(lost))
            options = failed if role == "original" else new
            if options:
                name = min(options, key=lambda k: (len(tests[k]), k))
                prefix = [i for i in tests[name] if i in vocab]
                point = check[name]
                at = point["index"]
                row["example"] = dict(test=name, **point, preceding=prefix[:at][-6:])
            result["variants"][role] = row
        yield case, result


def experiment(suites):
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        pack.save(root / "anonymous")
        key = json.loads((root / "key.json").read_text())
        observations = replay(root / "anonymous", key, suites)
    return dict(score(key, observations, suites))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--work", type=Path, help="Read fresh stable.json files and save the dataset"
    )
    args = parser.parse_args()
    archive = HERE / "paths.json.gz"
    if args.work:
        traces = {
            case: json.loads((args.work / case / "stable.json").read_text())
            for case in json.loads((HERE / "cases.json").read_text())
        }
        archive.write_bytes(gzip.compress(json.dumps(traces, sort_keys=True).encode(), mtime=0))
    else:
        traces = json.loads(gzip.decompress(archive.read_bytes()))
    results = experiment(traces)
    print("case", "hits", "accepted", "paths", "omit", "swap", "condition", "caption")
    for name, case in results.items():
        print(
            name,
            case["projected"],
            case["accepted"],
            case["distinct_accepted"],
            *(case["variants"][k]["new"] for k in ("omit", "swap", "condition", "caption")),
        )
    if args.work:
        (HERE / "results.json").write_text(json.dumps(results, indent=2) + "\n")
    elif results != json.loads((HERE / "results.json").read_text()):
        sys.exit("Results differ from the archived study")
