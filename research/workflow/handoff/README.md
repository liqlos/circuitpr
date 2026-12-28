# Can one policy survive a cross-module change in serde_json?

**The executable policy took about twice as long to maintain. All three approaches passed the same public API checks.** A fresh agent editing ordinary Rust discovered the changed rule and preserved the hand-written branch. We saw no incremental advantage from requiring a schema here.

We started with the full [serde_json checkout](https://github.com/serde-rs/json/tree/ae4a7dec347c15889cac39e77b7ec2976561a706) from [PR #1384](https://github.com/serde-rs/json/pull/1384). The new feature requests are hypothetical. They were designed to make the same change reach streaming serialization, direct conversion to Value, in-memory serialization and object keys. The base is the recorded upstream head. The new requirements belong to this study.

## The difficult edit

A telemetry service opted into labels for NaN and infinity. Later a second caller opted into infinity keys independently. Between those changes and the next handoff we inserted an early return for positive f32 infinity in the in-memory serializer. A fresh agent shortened the labels. Then the customer asked for a partial rollback.

The final behavior for positive infinity with both features enabled must be **"Infinity" as a value and "+Inf" as a key**. Negative infinity stays "-Inf". NaN goes back to null for values but can still be a "NaN" key when both flags are on. The hand-written path has to track the value rule. The four feature combinations, two float widths and alternative precision representation make a simple string replacement insufficient.

## Observations

| Workflow | Five edits | Last two with a fresh agent | Files changed vs upstream | External checks passed | Existing integration tests failing with both flags |
|---|---:|---:|---:|---:|---:|
| Normal Rust | 164 s | 54 s | 6 | 5,688/5,688 | 3 |
| Rust and a rules document | 171 s | 63 s | 8 | 5,688/5,688 | 3 |
| Rust and CircuitPR | 337 s | 113 s | 15 | 5,688/5,688 | 2 |

All three kept the fast path and comment at stages three through five. Each implementation centralized decisions in a shared helper. The schema arm generated a separate Rust policy, copied it into the shipping crate and connected it with Rust adapters. Its 15 files include both copies, model, manifest, lockfile, instructions and tests. The sibling crate models classification. The adapters supply flags and labels. A change to a spelling still requires understanding the adapters. Even after excluding setup and the first request, the remaining stages took 196 seconds with the model, 103 seconds with code and 121 seconds with notes.

**The clean client score hides a problem.** Each final version passed 90 tests in the existing `test` target with raw_value and the new features off. With both options on, two tests still required nonfinite keys to fail. The two simpler versions also retained a test requiring null values when tags were enabled. The schema author had already guarded part of the existing suite. Its run passed 87, skipped one by compilation and failed two. The other arms passed 87 and failed three. The failures represent old expectations still running under a new configuration. None of the three submissions was ready to merge. We scored the frozen submissions without repairs.

The new feature tests passed with both flags on in every arm. All three final crates also compiled with alloc, raw_value, arbitrary_precision and both new flags with default features off. We did not run the entire upstream suite or a separate minimum-version toolchain.

## Where verification stopped

CircuitPR verified nine helper obligations across five snapshots via compiler MIR. The generated module matched the bytes copied into the production crate at each step. We then injected two mistakes into disposable copies of the final schema submission. Both used the two feature flags together and the external client enabled arbitrary_precision.

| Deliberate change | Strict MIR result | Failures in 158 client comparisons | Author's Rust tests |
|---|---|---:|---|
| Reject NaN in the generated key classifier and its production copy | Key decision refuted | 16 | Failed |
| Restore the old "+Inf" spelling in the manual f32 value path | Both helpers proved | 3 | Failed |

The second fault reached `to_value`, the JSON macro and a nested value. The wire serializer still gave the correct answer. Proving a helper says nothing about whether another branch bypasses it or which string a caller attaches to its result. **For this task the regression tests alone detected both mistakes.** Two selected faults give no estimate of general detection rates.

## Protocol and limitations

Six isolated coding sessions used the same inherited model setting. One session per arm handled steps 1–3. A fresh session received the repository and Git history for steps 4–5. Each arm had the same [requests](trial.py) revealed one at a time, offline dependencies, a five-minute target per step and permission to refactor and test. The ordinary agent could keep notes. The text agent also maintained RULES.md. The schema agent maintained an executable policy and used the CLI for generation and checking. Sessions ran concurrently in separate directories under instructions to avoid siblings. The participants were agents. No human effort, token cost or editor interaction was measured.

The clock ran from each request reveal to the local submission commit. Setup of the trial runner, time between sessions and independent grading are excluded. Shared CPU and Cargo locks affect timings. Each workflow had one series, with the same requirements and different agents. The 15 snapshots share history. The comparisons repeat related checks and many finite controls. They are not independent trials.

The [external client](oracle.rs) was developed separately during the run. It exercises public entry points, two map-writing styles, finite controls, parsing and Number construction. We fixed an import and used unmodified upstream to calibrate a finite f32 case. In the default representation, 0.1f32 becomes 0.10000000149011612 in the value tree and 0.1 on the wire. We isolated build targets by snapshot after stale outputs in a shared target. All scores here use the corrected runs. Four builds at step one and eight at each later step include raw_value and toggle arbitrary_precision. Each executes 158 comparisons. This is a compatibility sample, with no general proof about every formatter or output channel.

**Decision.** Keep ordinary Rust, centralized helpers and API tests as the default for this type of change. A more valuable next check would identify exactly which public entry points bypass an otherwise verified rule. Measure it against regression tests that cover those same paths before adding more authoring features.

## Replay

The [15 stage deltas](submissions.jsonl) include original elapsed seconds. The patches apply sequentially to the pinned upstream commit without Git context lines. The upstream portions retain [serde_json’s MIT terms](UPSTREAM-MIT). The experiment has no upstream endorsement.

Use an isolated, trusted environment with the [release CLI](../../../docs/GUIDE.md), Cargo, rustfmt, Python 3.10+ and Z3. These commands compile third-party Rust and execute tests. From the CircuitPR root, provide the pinned checkout at `.tools/transfer/1384` and an offline Cargo cache with the upstream dependencies. Use a fresh `.tools/handoff` for each replay. A populated cache can be prepared using Cargo fetch on the upstream crate and the dependency versions in [grade.py](grade.py).

```sh
export CARGO_HOME="$PWD/.tools/transfer-live/cache"
export CARGO_NET_OFFLINE=true
study=research/workflow/handoff
python3 -B "$study/trial.py" replay
python3 -B "$study/grade.py" code 0 1 2 3 4 5
python3 -B "$study/grade.py" text 1 2 3 4 5
python3 -B "$study/grade.py" schema 1 2 3 4 5
python3 -B "$study/probes.py"
```

Each outcomes/ARM/STAGE/result.json records comparisons and mismatches per build. An open build needs investigation. Stage zero is the upstream calibration. For the suite check run `cargo test --offline --test test --features raw_value` in each final crate, then repeat with `--features raw_value,float_keys,float_tags` and inspect individual failures. The mutation checks require fresh scratch directories. The archived trees were recovered and compared with all 15 submitted Git trees. Scratch builds, grading logs and trial histories can be archived after verifying the deltas.
