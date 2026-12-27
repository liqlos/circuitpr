#!/usr/bin/env python3
"""Validate numeric partitions against native executions of two pinned PRs."""
import argparse
from collections import defaultdict
import hashlib
import importlib.util
import itertools
import json
import os
from pathlib import Path
import struct
import subprocess

ROOT = Path(__file__).resolve().parents[3]
HERE = Path(__file__).resolve().parent
CACHE = ROOT / ".tools/pr-lab/numeric"
QUERY = ROOT / "research/reviews/query"
ENGINE = ROOT / "research/reviews/engine"
DIGESTS = {
    "review.rs": "4b9ca1c80ef52e9b94f675768216b31d13e67836c78c6ff72bad87fc048010d3",
    "fixed.rs": "0bcf3d5e7610779389307844d9bfbef584294cddc10790d6475a687f7cdc518d",
}
spec = importlib.util.spec_from_file_location("query_source", QUERY / "run.py")
query_source = importlib.util.module_from_spec(spec)
spec.loader.exec_module(query_source)


def f32(x):
    return struct.unpack(">f", struct.pack(">f", x))[0]


def bits32(x):
    return struct.pack(">f", x).hex()


def bits64(x):
    return struct.pack(">d", x).hex()


def from64(s):
    return struct.unpack(">d", bytes.fromhex(s))[0]


def native(command, lines, env=None):
    result = subprocess.run(command, input="\n".join(lines) + "\n", text=True,
                            stdout=subprocess.PIPE, check=True, env=env)
    rows = result.stdout.splitlines()
    if len(rows) != len(lines):
        raise ValueError("Native output length differs from input length")
    return rows


def compile_driver(rustc, src, out, extra):
    env = dict(os.environ, **extra)
    subprocess.run([rustc, "--edition=2024", "-A", "dead_code", str(src), "-o", str(out)], env=env, check=True)


def partition(cases, key):
    """Check equivalence of the observable signature in every proposed class."""
    groups = defaultdict(list)
    for c in cases:
        groups[key(c)].append(c)
    conflicts = []
    for members in groups.values():
        first = members[0]
        other = next((c for c in members[1:] if c["signature"] != first["signature"]), None)
        if other is not None:
            conflicts.append((first, other))
    return groups, conflicts


def outcome_kind(s):
    return s.split(":")[0] if ":" not in s else ("literal-f64" if s.startswith("f64:") else "literal-i64")


def query_expected(value, precision, rows, nulls, distinct):
    if distinct or precision != "=" or value in ("nf", "ni"):
        return "decline"
    exact = lambda x: int(x) if x.isdigit() else None
    r, n = exact(rows), exact(nulls)
    if r == 0 or (r is not None and n == r):
        return "null-f64" if value.startswith("f:") else "null-i64"
    zero = (value.startswith("f:") and from64(value[2:]) == 0.0) or value == "0"
    if (r is None or n is None) and zero:
        return "decline"
    return ("f64:" + value[2:]) if value.startswith("f:") else "i64:" + value


def feasible(value, precision, rows, nulls):
    r = int(rows) if rows.isdigit() else None
    n = int(nulls) if nulls.isdigit() else None
    if r is not None and n is not None and n > r:
        return False
    nonzero = (value.startswith("f:") and from64(value[2:]) != 0) or value in ("1", "-1")
    return not (precision == "=" and nonzero and (r == 0 or (r is not None and r == n)))


def query_semantic(s):
    if s.startswith("f64:") and from64(s[4:]) == 0.0:
        return "f64:0000000000000000"
    return s


def query_cases(adapter, rustc):
    adapter.write_text((QUERY / "harness.rs").read_text().split("fn main() {", 1)[0])
    bins = []
    for name in ("review", "fixed"):
        method = CACHE / (name + "-method.rs")
        method.write_text(query_source.method(query_source.source(name)))
        binary = CACHE / ("query-" + name)
        compile_driver(rustc, HERE / "query.rs", binary, {
            "CIRCUIT_QUERY_ADAPTER": str(adapter), "CIRCUIT_METHOD": str(method),
        })
        bins.append(binary)
    values = ["f:" + bits64(v) for v in (0.0, -0.0, 1.0, -1.0, 3.0, -3.0, 2.0**-1074, -2.0**-1074)]
    values += ["0", "1", "-1", "nf", "ni"]
    counts = ["?", "~3", "0", "1", "2", "3", "8"]
    inputs = [x for x in itertools.product(values, ("=", "~", "?"), counts, counts, (False, True))
              if feasible(*x[:4])]
    lines = ["\t".join([*x[:4], str(int(x[4]))]) for x in inputs]
    old, new = (native([str(b)], lines) for b in bins)
    cases = []
    for x, a, b in zip(inputs, old, new):
        value, precision, rows, nulls, distinct = x
        expected = query_expected(*x)
        if b != expected:
            raise AssertionError(f"Fixed query differs from contract: {x} {b} != {expected}")
        count_state = ("empty" if rows == "0" or (rows.isdigit() and rows == nulls)
                       else "present" if rows.isdigit() and nulls.isdigit() else "unknown")
        if value.startswith("f:"):
            v = from64(value[2:])
            category = "float-zero" if v == 0.0 else "float-nonzero"
            signed = ("negative-zero" if value == "f:" + bits64(-0.0) else category)
        else:
            category = ("null" if value.startswith("n") else "int-zero" if value == "0" else "int-nonzero")
            signed = category
        signature = (a != expected, b != expected, outcome_kind(a), outcome_kind(b),
                     query_semantic(a) != query_semantic(expected))
        if distinct or precision != "=" or value in ("nf", "ni"):
            decision_key = ("decline",)
        else:
            ty = "f64" if value.startswith("f:") else "i64"
            decision_key = (ty, count_state, signed if count_state == "unknown" else category)
        cases.append({"input": {"sum": value, "precision": precision, "rows": rows, "nulls": nulls, "distinct": distinct},
                      "review": a, "fixed": b, "expected": expected, "signature": signature,
                      "coarse": (category, precision, count_state, distinct),
                      "refined": (signed, precision, count_state, distinct),
                      "decision": decision_key})
    return cases


def ulp32(x):
    bits = int(bits32(abs(f32(x))), 16)
    if bits >= 0x7f7fffff:
        return float("inf")
    next_value = struct.unpack(">f", (bits + 1).to_bytes(4, "big"))[0]
    return next_value - abs(f32(x))


def guarded_contact_key(case):
    x = case["input"]
    velocity, dist, restitution, impulse = (
        struct.unpack(">f", bytes.fromhex(x[k]))[0] for k in
        ("velocity", "dist", "restitution", "impulse")
    )
    bounced = restitution > 0 if impulse == 0 else restitution >= 1
    # Near rounding boundaries, retain the concrete input instead of assuming
    # that adding a positive distance changes an f32 result.
    magnitude = max(abs(velocity), abs(f32(f32(1 + restitution) * velocity)))
    if bounced and dist > 0 and f32(dist * 8) <= 2 * ulp32(magnitude):
        return ("concrete", *(x[k] for k in ("velocity", "dist", "restitution", "impulse")))
    return ("class", bounced, dist > 0)


def rapier_cases(rustc):
    for name, digest in DIGESTS.items():
        if hashlib.sha256((ENGINE / name).read_bytes()).hexdigest() != digest:
            raise ValueError("Unexpected Rapier wrapper digest: " + name)
    binary = CACHE / "rapier"
    compile_driver(rustc, HERE / "rapier.rs", binary, {
        "CIRCUIT_RAPIER_REVIEW": str(ENGINE / "review.rs"),
        "CIRCUIT_RAPIER_FIXED": str(ENGINE / "fixed.rs"),
    })
    velocities = [-8, -4, -1, -0.0, 0, 0.125, 1, 4, 8]
    distances = [-0.25, -0.0, 0, 0.125, 0.25, 0.5, 1]
    restitutions = [0, 0.25, 0.5, struct.unpack(">f", bytes.fromhex("3f7fffff"))[0], 1]
    impulses = [-0.0, 0, 0.5, 1]
    inputs = list(itertools.product(velocities, distances, restitutions, impulses))
    # Independent stress inputs exercise rounding and subnormal boundaries.
    extra = list(itertools.product([-16777216.0, -0.0, 0.0, 16777216.0],
        [struct.unpack(">f", bytes.fromhex("00000001"))[0], 0.00000011920928955078125, 0.125],
        [0.0, 0.5, 1.0], [0.0, 1.0]))
    lines = ["\t".join(bits32(v) for v in x) for x in inputs + extra]
    outputs = native([str(binary)], lines)
    cases = []
    for x, line in zip(inputs + extra, outputs):
        velocity, dist, restitution, impulse = map(f32, x)
        old, new = line.split("\t")
        bounced = restitution > 0 if impulse == 0 else restitution >= 1
        dot = f32(f32(velocity * 1.0) + 0.0)
        expected = f32(f32(f32(1.0 + (restitution if bounced else 0.0)) * dot) + f32(max(dist, 0.0) * 8.0))
        expected_bits = bits32(expected)
        def number(bits):
            return struct.unpack(">f", bytes.fromhex(bits))[0]
        if number(new) != expected:
            raise AssertionError(f"Fixed Rapier differs from contract: {x} {new} != {expected_bits}")
        signature = (number(old) != number(new), old != new, number(new) != expected, new != expected_bits)
        base = (bounced, dist > 0)
        cases.append({"input": dict(zip(("velocity", "dist", "restitution", "impulse"), map(bits32, x))),
                      "review": old, "fixed": new, "expected": expected_bits, "signature": signature,
                      "coarse": base, "refined": (*base, *(bits32(v) for v in x)),
                      "stress": len(cases) >= len(inputs)})
    return cases


def public(c):
    result = {k: c[k] for k in ("input", "review", "fixed", "expected")}
    x = c["input"]
    if "sum" in x:
        value = x["sum"]
        result["display"] = {
            "sum": repr(from64(value[2:])) if value.startswith("f:") else value,
            "rows": x["rows"], "nulls": x["nulls"], "distinct": x["distinct"],
            "precision": x["precision"],
        }
    else:
        result["display"] = {k: struct.unpack(">f", bytes.fromhex(v))[0] for k, v in x.items()}
    return result


def report(name, cases, keys):
    result = {"domain": name, "native_cases": len(cases), "partitions": {}}
    for label, key in keys.items():
        groups, bad = partition(cases, key)
        result["partitions"][label] = {
            "classes": len(groups), "mixed_classes": len(bad),
            "witnesses": [[public(a), public(b)] for a, b in bad[:3]],
        }
    result["review_mismatches"] = sum(c["signature"][0] for c in cases)
    result["fixed_mismatches"] = sum(c["signature"][1] if name == "DataFusion SUM" else c["signature"][2]
                                    for c in cases)
    result["samples"] = [public(c) for c in cases if c["signature"][0]][:4]
    result["controls"] = [public(c) for c in cases if not c["signature"][0]][:2]
    return result


def select(cases, fields):
    return public(next(c for c in cases if all(c["input"].get(k) == v for k, v in fields.items())))


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path, help="write a new JSON file")
    args = parser.parse_args()
    CACHE.mkdir(parents=True, exist_ok=True)
    sysroot = subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip()
    rustc = str(Path(sysroot) / "bin" / ("rustc.exe" if os.name == "nt" else "rustc"))
    query = query_cases(CACHE / "query-adapter.rs", rustc)
    rapier = rapier_cases(rustc)
    qr = report("DataFusion SUM", query, {"numeric-zero": lambda c: c["coarse"],
                                          "signed-zero": lambda c: c["refined"],
                                          "decision-and-sign": lambda c: c["decision"]})
    normal = [c for c in rapier if not c["stress"]]
    rr = report("Rapier normal grid", normal, {"bounce-and-distance": lambda c: c["coarse"]})
    rs = report("Rapier including rounding stress", rapier, {
        "bounce-and-distance": lambda c: c["coarse"], "rounding-guard": guarded_contact_key,
        "exact-input": lambda c: c["refined"]})
    if (qr["partitions"]["numeric-zero"]["mixed_classes"] == 0
            or qr["partitions"]["signed-zero"]["mixed_classes"]
            or qr["partitions"]["decision-and-sign"]["mixed_classes"]):
        raise AssertionError("Query class validation changed")
    if (rr["partitions"]["bounce-and-distance"]["mixed_classes"]
            or not rs["partitions"]["bounce-and-distance"]["mixed_classes"]
            or rs["partitions"]["rounding-guard"]["mixed_classes"]):
        raise AssertionError("Rapier class validation changed")
    qr["illustration"] = [
        select(query, {"sum": "f:" + bits64(x), "precision": "=", "rows": "?", "nulls": "?", "distinct": False})
        for x in (0.0, -0.0)
    ]
    rr["illustration"] = [
        select(rapier, dict(zip(("velocity", "dist", "restitution", "impulse"),
                               map(bits32, (-4, 0.125, 0.5, 0))))),
        select(rapier, dict(zip(("velocity", "dist", "restitution", "impulse"),
                               map(bits32, (-4, 0, 0.5, 0))))),
    ]
    rs["illustration"] = [
        select(rapier, dict(zip(("velocity", "dist", "restitution", "impulse"),
                               map(bits32, (-16777216, 2.0**-149, 0.5, 0))))),
        select(rapier, dict(zip(("velocity", "dist", "restitution", "impulse"),
                               map(bits32, (-4, 0.125, 0.5, 0))))),
    ]
    data = {"scope": "Finite grids only. Float inputs and outputs use IEEE bit strings. Display values are illustrative.",
            "sources": ["https://github.com/apache/datafusion/pull/28780#discussion_r5062296089",
                        "https://github.com/dimforge/rapier/pull/114#discussion_r578411687"],
            "domains": [qr, rr, rs]}
    output = json.dumps(data, ensure_ascii=False, indent=2) + "\n"
    if args.output:
        with args.output.open("x") as f:
            f.write(output)
    else:
        print(output, end="")


if __name__ == "__main__":
    main()
