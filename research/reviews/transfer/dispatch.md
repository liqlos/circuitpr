# Who can run inside this call?

Across the [same ten heads](call-results.json), the previous checker could follow 98 of 4,711 observed nested invocations. Compiler instances plus balanced replay account for 3,301. Another **1,410 depend on a possible callback**. A reviewer can inspect a candidate target there. Whether it must run, how often and with what effect remains open.

| PR | Previous | Instances and summaries | Including possible callbacks |
|---|---:|---:|---:|
| flate2 #603 | 0 | 3,082 | 3,082 |
| itertools #1158 | 3 | 3 | 3 |
| serde_json #1384 | 0 | 115 | 1,525 |
| syn #2098 | 2 | 4 | 4 |
| cc #2197 | 93 | 93 | 93 |
| image #3177 | 0 | 4 | 4 |

The other cc head, toml, ripgrep and bat supplied no complete nested observations. Repetitions matter here. There were only 114 distinct nested event sequences across the six heads. All 12,449 local calls stayed compatible. This measures retention of observed normal paths in the instrumented build. The same sample informed development, so transfer to unseen projects remains unmeasured.

## How the checker chooses a target

- In flate2, the compiler emits a concrete implementation behind a trait call. [The linker](bindings.py) maps emitted functions back to probe markers and MIR sites using debug spans and result slots. It adds nine direct links and 33 links through helper bodies across the builds. Helper control flow preserves normal continuations but hides data. Ambiguous sites can remain unresolved.
- In serde_json, formatting carries the address of a display method through an argument. The linker follows address stores and returns through local moves, aggregates and borrows to two possible consumption sites. An opaque consumer can invoke carried targets zero or more times before resuming. Its own return value stays unknown. Arbitrary vtables, escaping pointers and external code can still hide dispatch.
- The linker uses compiler output and the marker inventory before replay. Project-specific flags select builds. No handler table comes from the traces. [Balanced replay](packets.py) reuses results for identical complete subtrees with the same procedure and known scalar arguments. Silent procedures use the stack search. The largest image trace had 33,764,507 events. With a one-second budget per distinct sequence including packet construction, one image invocation timed out. Without the deadline all four completed. Compilation and loading the observations are outside this timer.

## Can an incorrect diagram still pass?

[Generated controls](challenge.py) keep the shortest complete example per observed caller and child pair. All 26 originals survived. The checker excluded 269 of 269 substitutions with another observed function from the same head and 13 of 13 displaced returns. **Nine deletions and three duplications survived** in serde_json and syn. Other paths may allow an edit. These mutations have no independent impossibility labels. The [compiled fixture](observations/dispatch.rs) separately checks two implementations with the same method name and a function pointer.

## Replay

Follow the [offline build](observations/README.md#reproduce) through link.sh to generate bound.ll and linked.thir. From research/reviews/transfer use the tracked observations with no scratch observed.json.gz override.

```sh
live="$PWD/../../../.tools/transfer-live"
bash observations/dispatch.sh "$live"
python3 -B test_binding.py "$live"
python3 -B positives.py "$live" --mode legacy --seconds 1 --out "$live/legacy.json"
python3 -B positives.py "$live" --mode instances --seconds 1
python3 -B positives.py "$live" --mode summarized
python3 -B positives.py "$live" --seconds 1 --out "$live/calls-1s.json"
python3 -B positives.py "$live" --out "$live/all-calls.json"
python3 -B challenge.py "$live"
python3 -B call_report.py "$live"
```

Compare call-evidence.json with the linked results. Durations and deadline outcomes depend on host load. The instances run alone reached 3,297 with four timeouts before introducing summaries. An open result means a compatible path exists in this research model. Keep its assumptions visible wherever the path is used.
