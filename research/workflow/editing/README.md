# Did an executable rule help the next coding agent?

**We found no editing advantage in this small pilot.** For all four tasks, the agent responsible for the model took longer and produced the same sampled Rust behavior as both alternatives. A separate compiler check could still verify most hand edits against the model.

| Rust policy | Ordinary agent | Agent with written rules | Agent with CircuitPR |
|---|---:|---:|---:|
| Byte trigger | 48.4 s | 53.8 s | 122.8 s |
| Escape policy | 51.8 s | 60.9 s | 91.8 s |
| Row padding | 42.7 s | 59.4 s | 109.9 s |
| Whitespace | 42.4 s | 57.5 s | 102.9 s |
| Median per series | 45.6 s | 58.5 s | 106.4 s |
| Median for just the last two edits | 21.5 s | 26.2 s | 52.2 s |

These are sums of observed agent session times from task reveal through submission. Times include tests, CLI attempts, local commits and contention during parallel work. They exclude setup by the coordinator, waiting for a new agent and post-hoc grading. There were no human participants, token invoices or visual editor sessions. The proposed 20% human time saving remains unmeasured.

## Trial

We wrote four standalone, dependency-free functions inspired by the [Rust heads](../../reviews/transfer/call-results.json) for bat sanitization, serde_json escaping, image BMP padding and syn whitespace. We scaled width to u32 and passed Unicode classification as a separate input. Requirements after the starting point are synthetic. We deliberately picked small policies that fit the expression language. Real crate integration and long-lived state are outside this pilot.

We used 24 isolated coding-agent sessions with the same inherited Codex model setting. Each stage used the same request across arms. A first agent took three consecutive tasks in a fresh Git repository. A new agent took the last two using the files and local history. Each saw one request at a time. The driver inserted the same manual branch into each variant before task three. Agents could run tests, add regression checks and repair their work before submitting. Each had a requested three-minute budget per stage. Isolation relied on instructions and separate directories. Agents could access the same machine. We collected one series per task per method, with no random assignment of start times.

- **Code.** Change Rust normally. Tests and notes were allowed.
- **Text.** Also maintain a short RULES.md containing the current decisions.
- **Schema.** Also maintain circuit.json, use the CLI for changes and checks, retain the manual branch and disclose fallback. The prompt supplied the sync command and allowed generation in a temporary copy followed by manual integration. Each series began with Rust alone. Agents reported manual intervention on signature changes and early returns. Some reported a missing solver. We supplied Z3 separately when scoring all models.

The [driver](pilot.py) records the starting functions, four requests and the inserted fast paths. The five steps cover a boundary, a signature change, reconciliation with a hand edit, an exception after handoff and a partial reversal. The [submissions](submissions.jsonl) contain the graded library source without unit test modules, rule sheets, models and elapsed seconds. The snapshots omit working directories and chat logs. The grader ran after submission. Its criteria were not preregistered.

## What the checks found

[The independent scorer](score.py) compiled each submitted library and exercised all byte values and flag combinations. For u32 it sampled 0 through 65,536, the largest Unicode scalar and u32 maximum for whitespace, and the top 33 widths for padding. It separately generated Rust from every submitted model and ran the same checks. Each method retained the exact comment and branch on all 12 applicable edits. The text files existed on all 20 submissions. We did not grade their prose independently.

All three methods passed 18/20 checkpoints under the initial interpretation. In the last two whitespace tasks all three treated “only in permissive mode” as overriding “unicode_space is always sufficient”. With code point 8203, Unicode whitespace set and strict mode on, they returned false. Reversing the oracle for **only that one input** brought all three to 20/20. This is one ambiguous decision carried forward. The generated schema code made the same choice. There was no observed separation in sampled functionality.

| Strict code/model comparison with Z3 | Before hand edit | With hand edit |
|---|---:|---:|
| Source extraction | 7/8 proved | 0/12 proved |
| Rust compiler MIR | 6/8 proved | 9/12 proved |

All 12 source checks stopped at an early return. MIR handled all three Boolean policies. Row padding remained open on the overflow flag in all five MIR snapshots. An open result records a gap in the checker. Both code and model can implement the same mistaken reading of a request and still pass equivalence.

Removing the hand-written branch in a scratch copy made 11/12 source checks pass. In the last whitespace version the agent had moved the entire 8206 exception into that branch. Removing it changes the result for `blank(8206, false, false)`. The compiler check proved the intact version. This is why a simplified copy used for generation needs a final check against the code that will ship.

**Decision.** Pause work on schema-first editing for small local rules. If revisiting the idea, choose a rule that routinely breaks across modules and measure the cost of maintaining it against normal regression tests. On these tasks code alone already carried enough information through the handoff.

## Recheck

Use a trusted checkout. The scorer compiles and executes the submitted Rust and invokes Cargo offline. [Build the CLI](../../../docs/GUIDE.md#build-the-prototype), then run from the repository root with Python 3.10+, rustc, Cargo and Z3 available on PATH.

```sh
CARGO_NET_OFFLINE=true python3 -B research/workflow/editing/score.py
```

Read the per-step verdicts in `.tools/edit-pilot/scores.json`. The durations come from the original run. The scoring host used Z3 4.15.4 with the release CLI. Compiler diagnostics can vary between toolchains. A fresh experiment needs an unused workspace under `.tools/edit-pilot`. Run `python3 -B research/workflow/editing/pilot.py init` from the repository root. In each case directory use `python3 -B ../../../research/workflow/editing/pilot.py begin` and then `submit` in place of `begin` after each round. Edit only the work subdirectory. At the first stop, hand the directory to a fresh agent. At the second stop, retain the five numbered submissions and timing file until graded. The scratch clones and caches are disposable after archiving the results.
