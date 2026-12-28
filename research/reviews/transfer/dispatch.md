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

## How many times must the child run?

[Compiler bounds](multiplicity.py) count the next **instrumented** children of one parent, including calls through silent helpers. Stop at the first marked child so its own children do not inflate the count. A normal return contributes zero. Alternative paths take the smallest minimum and largest maximum. A helper and its continuation add their counts. Iteration starts with no returning path. When a larger maximum contains its own earlier derivation, that cycle can add calls without bound. A loop that cannot return contributes no completion.

On the ten heads, eight of 37 linked pairs required exactly one child on every modeled normal return. Seven of those pairs were exercised across 782 parent activations (766 in serde_json, 13 in cc and three in itertools). The remaining pair had no runtime check. These bounds concern the linked graph. It forgets branch correlations, permits repeated calls at opaque boundaries and can miss external dispatch. Missing links stay unresolved. A count within the interval alone cannot establish feasibility.

**The graph rules out 0 of the 12 surviving edits.** Two runs of a separate [Rust counter](observations/counts.rs) flag **12 of 12 for their original tests**. These nine deletions and three duplications include conditional helpers. Only the first row below crosses the opaque pointer boundary.

| Observed parent → child | Graph | Counter | Edited count | Edits |
|---|---|---:|---|---:|
| serde_json 68 → 58 | 0 or more | 1 | 0 or 2 | 2 |
| serde_json 104 or 106 → 66 | 0–1 | 1 | 0 | 2 |
| serde_json 89 or 94 → 100 or 104 | 0–1 | 1 | 0 | 4 |
| syn 67 → 6 | 0 or more | 2 | 1 or 3 | 2 |
| syn 4 → 67 | 0 or more | 1 | 0 or 2 | 2 |

The counter build uses the same entry inventory, with statement output removed. Each thread stacks direct child histograms. Match by head, suite, named test, parent and zero-based activation ordinal. Duplicate identities or differing reruns leave the test unknown. Ordinals assume stable execution order. Both builds share probe placement and can miss the same function. They ran the same selected tests twice, with 880 of 885 stable count maps. Five flate2 tests disagreed and were outside the complete frozen sample.

[Comparison](counts.py) matched all 12,449 complete original activations including all 4,711 nested ones. Zero conflicts, missing activations or observations outside inferred bounds. Counts test multiplicity only. Moving a child between sites with the same parent and count can escape detection.

Three proposed counts occurred in other tests of the same pair. In syn the entire edited parent trace from `const_block_arguments` with the child removed appears in `parse_parenthesized_path_arguments_with_disambiguator` and `print_incomplete_qpath`. Conversely, requiring a count to have occurred in another named test would flag 173 genuine parent/child count observations, including zeros. Keep replay discrepancies attached to their test. A global exclusion needs an independent argument about the input or branch.

### Reproduce counts

Start with the instrumented files, offline cache and compiler outputs from the [observation build](observations/README.md#reproduce). Run in Bash from research/reviews/transfer with a fresh directory next to transfer-live.

```sh
live="$PWD/../../../.tools/transfer-live"
heads="$PWD/../../../.tools/transfer"
trial="$PWD/../../../.tools/counts"
mkdir -p "$trial"
cp -R "$live/cache" "$trial/cache"
keys=$(python3 -B -c 'from ingest import revisions; print(*revisions())')
python3 -B observations/counts.py "$live" "$heads" "$trial" $keys
bash observations/build.sh "$trial" $keys
bash observations/extra.sh "$trial" 2207:get_commands 1274:testsuite
python3 -B counts.py "$trial" "$live"
python3 -B -m unittest test_multiplicity
```

The resulting counts.json contains the intervals, control origins and alternative executions. Test selection follows the pinned build. The counter and graph use no project names. Keep scratch binaries and logs only until the comparison has been verified.
