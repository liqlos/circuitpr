"""Lower both machines to a synchronous error monitor for Yosys and ABC PDR.

This back end shares the grammar and MIR input with the direct verifier. It
does not consult the subset traversal, the archived observations or its scores.
"""

import json
from pathlib import Path
import subprocess
import sys

from experiment import CASES, ROOT, Diagram, load_models


def either(signals):
    return " | ".join(sorted(set(signals))) or "1'b0"


def circuit(model, machines):
    spec = Diagram(model)
    width = max(spec.alphabet).bit_length()
    lines = [
        f"module top(input clk, input [{width - 1}:0] event_id, output bad);",
        "reg live = 0;",
        "always @(posedge clk) live <= 1;",
    ]

    def emit(tag, initial, goal, edges):
        # Only a target of a visible edge or an initial node needs a latch.
        sources = {initial}
        # A deleted step stays on the observation bus. In an NFA, reading
        # an in-scope symbol without a transition kills all paths.
        letters = set(spec.alphabet) if tag == "diagram" else set()
        for row in edges.values():
            for k, ends in row.items():
                if k is not None:
                    letters.add(k)
                    sources.update(ends)
        drive = {node: [] for node in sources}
        keep = []
        valid = f"{tag}_active"
        lines.append(
            f"wire {valid} = "
            + either(f"(event_id == {width}'d{t})" for t in letters)
            + ";"
        )
        for q in sorted(sources):
            name = f"{tag}_{q}"
            lines.append(f"reg {name} = 0;")
            on = f"({name} | ~live)" if q == initial else name
            states = {q}
            work = [q]
            while work:
                src = work.pop()
                for char, targets in edges[src].items():
                    if char is None:
                        work.extend(targets - states)
                        states.update(targets)
                    else:
                        for dest in targets:
                            drive[dest].append(
                                f"({on} & (event_id == {width}'d{char}))"
                            )
            if goal in states:
                keep.append(on)
            drive[q].append(f"({on} & ~{valid})")
        for q, drivers in drive.items():
            lines.append(f"always @(posedge clk) {tag}_{q} <= {either(drivers)};")
        lines.append(f"wire {tag}_done = {either(keep)};")
        return tag + "_done"

    finish = emit("diagram", 0, 1, spec.edges)
    permitted = []
    for j, body in enumerate(machines):
        # Another serial call starts from bb0 on each normal return.
        cfg = {}
        boundary = 1 + max(map(int, body["nodes"]))
        for key, (label, targets, returns) in body["nodes"].items():
            cfg[int(key)] = {label if label in spec.alphabet else None: set(targets)}
            if returns:
                cfg[int(key)][None].add(boundary)
        cfg[boundary] = {None: {0}}
        permitted.append(emit("rust" + str(j), boundary, boundary, cfg))
    lines.append(f"assign bad = {finish} & ~(" + " & ".join(permitted) + ");")
    lines.append("endmodule")
    return "\n".join(lines) + "\n"


def prove(work, name, source):
    (work / "miter.v").write_text(source)
    # With one rising clock all sequential bits advance together. AIGER treats
    # each transition as a tick. Initial values are normalized to all zero.
    commands = [
        "read_verilog miter.v",
        "hierarchy -check -top top",
        "proc",
        "flatten",
        "opt",
        "techmap",
        "opt",
        "aigmap",
        "write_aiger -zinit -symbols out.aig",
    ]
    syn = subprocess.run(
        ["yosys", "-q", "-p", "; ".join(commands)],
        cwd=work,
        check=True,
        capture_output=True,
        text=True,
    )
    abc = subprocess.run(
        ["berkeley-abc", "-c", "read_aiger out.aig; pdr -F 0; print_status"],
        cwd=work,
        check=True,
        capture_output=True,
        text=True,
    )
    log = syn.stderr + abc.stdout + abc.stderr
    (work / (name + ".log")).write_text(log)
    if "Property proved" in log and "was successful" in log:
        return "safe"
    if "asserted in frame" in log:
        return "violated"
    return "open"


if __name__ == "__main__":
    out = Path(sys.argv[1]).resolve()
    out.mkdir(parents=True, exist_ok=True)
    summary = {}
    for case in CASES:
        bodies = json.loads((ROOT / "machines" / (case + ".json")).read_text())[
            "bodies"
        ]
        row = summary[case] = {}
        for role, model in load_models(case).items():
            encoding = circuit(model, bodies)
            row[role] = prove(out, case + "-" + role, encoding)
            print(case, role, row[role], flush=True)
    (out / "status.json").write_text(json.dumps(summary, indent=2) + "\n")

    expected = json.loads((ROOT / "report.json").read_text())
    for case, row in summary.items():
        for role, verdict in row.items():
            ref = expected[case]["checks"][role]
            if verdict != ("violated" if ref["witnesses"] else "safe"):
                sys.exit(f"Unconfirmed result {case} {role}: {verdict}")
