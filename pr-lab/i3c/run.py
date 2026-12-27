import hashlib
import itertools
import json
import pathlib
import subprocess

ROOT = pathlib.Path(__file__).resolve().parents[2]
HERE = pathlib.Path(__file__).resolve().parent
CACHE = ROOT / ".tools/pr-lab/i3c"
VERSIONS = {
    "parent": ("d2207f836d6dccfc09bb6f82c3e4c5945d5183a6", "28ef776cf1bd9b4ee76da7230d4286c97a8cb7121e586eaa1b91926a9c99d280"),
    "reviewed": ("7d565ac67545f4533268dc629f99c56045a7a905", "9403a3687cd1d14f2a6d0cbcfd7c019bfe439d58583a140002e2f8a334562c46"),
    "final": ("6a0f843cd625fccb3f887d3dfb78dd8be0d2770a", "e99bf5a83004755e9604a59cc28adb110c6838b9b94c87f5d71891b1ce2fe22e"),
}

def source(version):
    sha, digest = VERSIONS[version]
    path = CACHE / (sha + ".rs")
    if not path.is_file():
        data = subprocess.check_output(["gh", "api", "repos/embassy-rs/embassy/contents/embassy-mcxa/src/i3c/target.rs?ref=" + sha, "-H", "Accept: application/vnd.github.raw+json"])
        assert hashlib.sha256(data).hexdigest() == digest
        CACHE.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
    data = path.read_bytes()
    assert hashlib.sha256(data).hexdigest() == digest
    return data.decode()

def build(version):
    src = source(version)
    start = src.index("struct TxDmaGuard")
    end = src.index("fn check_status(", start) if version != "parent" else src.index("impl<'d> I3c", start)
    guard = src[start:end]
    if version == "parent":
        start = src.index("    fn check_status(&self)")
        check = src[start:src.index("    fn clear_status", start)]
        check = check.replace("fn check_status(&self)", "fn check_status(info: &'static Info)").replace("self.info", "info")
        assert "self." not in check
    else:
        start = src.index("fn check_status(info:")
        check = src[start:src.index("impl<'d> I3c", start)]
    final = source("final")
    start = final.index("    fn flush_tx_fifo(&self)")
    preflush = final[start:final.index("    fn set_configuration", start)]
    predicate = "info.regs().sstatus().read().errwarn() || bbq_state.stop_seq.load(Ordering::Acquire) != stop_seq_pre"
    assert predicate in src
    if version == "parent":
        finish = """drop(guard);
        match check_status(info) {
            Ok(()) | Err(IOError::Terminated) => Ok(()),
            Err(e) => Err(e),
        }"""
    else:
        start = src.index("let result = match check_status(info)")
        end = src.index("\n    }", start)
        finish = src[start:end].strip()
    template = (HERE / "harness.rs").read_text()
    for key, value in {"GUARD": guard, "CHECK": check, "WAIT": predicate, "FINISH": finish, "PREFLUSH": preflush}.items():
        template = template.replace("@@" + key + "@@", value)
    out = CACHE / (version + "-harness.rs")
    out.write_text(template)
    binary = CACHE / (version + "-harness")
    subprocess.run(["rustc", "--edition=2021", "-Awarnings", str(out), "-o", str(binary)], check=True)
    return binary

def execute(binary, cases):
    inp = "".join(f"{warn} {fifo} {seq} {pre} {force}\n" for warn, fifo, seq, pre, force in cases)
    p = subprocess.run([str(binary)], input=inp, text=True, capture_output=True, check=True)
    rows = []
    for line in p.stdout.splitlines():
        ready, ok, fifo, flushes, stops, normal = line.split("\t")
        rows.append((ready == "true", ok == "true", int(fifo), int(flushes), int(stops), normal == "true"))
    assert len(rows) == len(cases)
    return rows

def schedules(rx_present):
    # A nine-byte response, FIFO capacity eight. One byte must be clocked
    # before the last DMA write can complete. IRQ delivery may be delayed.
    deps = {
        "idle_check": set(),
        "write_start": {"idle_check"},
        "snapshot": {"write_start"},
        "write_stop": {"snapshot"},
        "write_irq": {"write_stop"},
        "request_ibi": {"snapshot"},
        "ibi_on_wire": {"request_ibi", "write_stop"},
        "read_start": {"ibi_on_wire"},
        "clock_one": {"read_start"},
        "dma_done": {"clock_one"},
        "wait": {"dma_done"},
        "clock_rest": {"dma_done"},
        "read_stop": {"clock_rest"},
        "read_irq": {"read_stop"},
    }
    def visit(path, seen):
        if len(seen) == len(deps):
            yield path
            return
        for event, required in deps.items():
            if event not in seen and required <= seen:
                yield from visit(path + [event], seen | {event})
    yield from visit([], set())

def observe(events, rx_present):
    seq = 0
    pre = None
    fifo = 0
    for event in events:
        if event == "snapshot":
            pre = seq
            fifo = 8
        elif event in ("write_irq", "read_irq") and rx_present:
            seq = (seq + 1) % 256
        elif event == "clock_one":
            fifo -= 1
        elif event == "dma_done":
            fifo += 1
        elif event == "clock_rest":
            fifo = 0
        elif event == "wait":
            return seq, pre, fifo
    raise AssertionError()

def main():
    bins = {v: build(v) for v in VERSIONS}
    scenarios = []
    for rx in (False, True):
        for trace in schedules(rx):
            seq, pre, fifo = observe(trace, rx)
            scenarios.append((rx, trace, seq, pre, fifo))
    cases = [("ok", fifo, seq, pre, 0) for _, _, seq, pre, fifo in scenarios]
    actual = execute(bins["final"], cases)
    forced = execute(bins["final"], [(w, f, s, p, 1) for w, f, s, p, _ in cases])
    early = []
    for scenario, result, always in zip(scenarios, actual, forced):
        rx, trace, seq, pre, fifo = scenario
        if result[0] and fifo and trace.index("wait") < trace.index("read_stop"):
            early.append((trace, rx, fifo, result, always))
    early.sort(key=lambda x: (len(x[0]), x[0].index("wait"), x[0]))
    witness = early[0] if early else None
    assert witness is not None
    assert witness[3][2] == witness[2] and witness[4][2] == 0
    tests = list(itertools.product(("ok", "term", "fatal", "both"), (0, 3), (0, 1), (0,), (0, 1, 2)))
    observed = {v: execute(b, tests) for v, b in bins.items()}
    rows = []
    for i, (status, fifo, seq, pre, force) in enumerate(tests):
        if seq == pre and status == "ok" and force == 0:
            continue
        rows.append({"status": status, "fifo_before": fifo, "seq": seq, "snapshot": pre,
                     "mode": ("normal", "force_drop", "cancel_before_dma_complete")[force],
                     **{v: list(observed[v][i]) for v in bins}})
    trace, rx, fifo, result, always = witness
    preflush = execute(bins["final"], [("ok", 3, 1, 0, 3)])[0]
    no_preflush = execute(bins["reviewed"], [("ok", 3, 1, 0, 0)])[0]
    mixed = execute(bins["final"], [(s, 3, 1, 0, 0) for s in ("both", "term_invalid", "term_overread")])
    wrap = execute(bins["final"], [("ok", 0, 0, 255, 0), ("ok", 0, 0, 0, 0)])
    report = {
        "scope": "Exact Rust guard, status classifier and wait predicate with fake registers; event schedules are an abstract model, not hardware traces.",
        "columns": {"version_result": ["wait_ready", "result_ok", "fifo_after", "flush_count", "dma_stops", "normal_mode"]},
        "rows": rows,
        "schedule_summary": {"total": len(scenarios), "conditional_early_wait_with_queued_bytes": len(early)},
        "stale_fifo_at_entry": {"reviewed_no_preflush": no_preflush, "final_with_preflush": preflush,
                                "scope": "Injected stale bytes before arming new DMA; final preflush method only."},
        "mixed_status_injected": dict(zip(("term_underrun", "term_invalid_start", "term_overread"), mixed)),
        "counter_wrap_injected": {"255_to_0": wrap[0], "0_to_0": wrap[1]},
        "conditional_witness": {"events": trace, "rx_present": rx, "fifo_at_wait": fifo,
                                "final": result, "hypothetical_always_flush": always,
                                "hardware_reachability": "unverified"},
    }
    (HERE / "results.json").write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n")
    print(json.dumps(report["schedule_summary"]), json.dumps(report["conditional_witness"]))

if __name__ == "__main__":
    main()
