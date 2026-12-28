# Review field test

Organizer material only. The inventory and model observations below reveal answers. Do not give this file, its linked results or repository history to a participant or their assistant during a blind review.

No human pilot has been completed. The prepared reports support a first field test without building an editing product. Earlier model reviews are observations about the materials.

## First session

Use the [study design and decision criteria](../../docs/design/evaluation.md#section-10-1). Prepare distinct cases for each reviewer and rotate assignments. Keep the actual diff and contemporaneous tests. Remove later fixes, identifying links to the solution, future discussions and answer-bearing filenames from both the reviewer and the agent workspace. Record any leakage.

Ask: “Would you merge this revision? Show what changes for one input, what you used to check it and what is still uncertain.” Save the answer before revealing the key. Distinguish a requested change from a defect. A PR that fixes a bug is not itself a defective PR.

## Organizer inventory

These historical runs predate the stricter identity and dependency checks. Confirm the pinned revisions and regenerate evidence before use. A stale tracked lockfile now prevents MIR review. A source report, native replay and MIR proof have different scopes.

| Case | System and correction | Primary evidence | Boundary |
| --- | --- | --- | --- |
| `apache/datafusion#28730` | Rust query planner; incorrect `COUNT(DISTINCT)`/`SUM` statistics after joins drop or repeat rows. Base `f72a45b370589a349a9c8345db68819f7aeb56b0`, head `30bea7d1d35ca950eac81a83a5eaeb74cb0c1ddf`. | `.tools/datafusion-28730-observed-v2.html`, `.tools/datafusion-28730-observed-v2.json`; native replay inputs are in `research/reviews/physical/results.json`. | The CircuitPR report is source-lifted and has open checks. Native planner results are separate evidence, not a MIR proof. |
| `embedded-graphics/embedded-graphics#832` | Rust graphics library; overflow in `ImageRaw` data-size calculation. Base `91f2fa1ac8712c24b6f01550ea507ada62a608d9`, head `e55a81f22efd3695aa6eeb0002cc953727087811`. | `.tools/embedded-graphics-832-mir-reviewed.html`, `.tools/embedded-graphics-832-mir-reviewed.json`, `.tools/embedded-graphics-832-mir-i686.html`, `.tools/embedded-graphics-832-mir-i686.json`, `.tools/embedded-graphics-832-native-i686.json`, and `.tools/embedded-graphics-832-roundtrip-reviewed/verify.json`. | The x86_64 helper comparison and standalone generated-helper roundtrip are proved; the i686 comparison remains open with `result types differ`. The changelog is uncovered. Native replay and generated roundtrip evidence are separate from the open interface comparison. |
| `stacks-sbtc/sbtc#2225` | Rust Bitcoin idpack decoder; checked addition for bitmap values. Base `f5095d26809edf99e4868e1503eae9cdb0748127`, head `d4d3c132e02763eeab2019a00bb9cd7084456dd6`. | `.tools/sbtc-2225-review.html` and `.tools/sbtc-2225-mir.json`. | The ordinary report is source-level. The materialized MIR node remains open with unsupported input type `&[u8]`; no native replay or MIR proof is claimed. |
| `aws/s2n-quic#3480` | Rust QUIC timestamp arithmetic; saturating duration conversion. Base `a8383ab9d27c7bf5e5612bc7bb4e6e0d9bf33b60`, head `e31517de006592cc523107e1a382fe732511bf7f`. | `.tools/s2n-quic-3480-review.html` and `.tools/s2n-quic-3480-mir-checked.json`. | The ordinary report is source-level. The shared `Timestamp::checked_add` MIR node remains opaque and open on external effects with `owner field must be a primitive scalar`. |
| `orlp/slotmap#172` | Rust slot map constructors; checked capacity addition. Base `eccedefc5e09746944678ddcb854d1d709abb444`, head `775bd6b2b0ee4a9894ff75e11b2d8b319d6573d7`. | `.tools/slotmap-172-review.html` and `.tools/slotmap-172-inspect.json`. | The ordinary report is source-level. The loader now recovers stale lockfiles. The separate inspection found no shared indexed constructor symbol; no MIR proof is claimed. |
| `ZettaScaleLabs/stabby#150` | Rust ABI layout calculation; checked size addition in `Layout::concat`. Base `8bfa5cbead9c63a8ed9293eed5e5151d72f53733`, head `f9f89acd90bf2fa50a62777fecc5589d833e6d6d`. | `.tools/stabby-150-review.html` and `.tools/stabby-150-mir-layout-final.json`. | Both materialized engines are `rustc-mir`. The selected node remains open because its conditional/generated owner and effects are unsupported. |
| `near/nearcore#16963` | Rust approval verification; checked addition of a block height. Base `13eba0a1ffa0f4b2b142c14cd7ddcab32072b935`, head `b99fe2c465229a90602f09c90d61364012bf068c`. | `.tools/nearcore-16963-mir-layout-final.json` and `.html` | Both engines are `rustc-mir`. The selected node remains open on `&CryptoHash` and external effects. |
| `python/cpython#164775` | C/Python interpreter; unbound `super()` lookups after specialization. Base `ac79f3d151703cd216fab9d283960adb489310cf`, head `5ee238ac0515a63f57bb9d04d76f0e305e99ef94`. | `.tools/cpython-164775-review.html`; the PR adds `Lib/test/test_super.py` coverage. | Source-level review only. No Rust schema or MIR claim. |
| `llvm/llvm-project#256657` | C++ vectorizer; freeze induction steps that may be poison. GitHub PR base `b2a99071d764f2f65aa5b4e0bac0e7fae0b8ba47`, head `4cf22bfccaf37211ba6f24a07bff85eb93a2991d`; the loader reports merge base `4062d54faf9dc528266f767af376dbe273c494f1`. | `.tools/llvm-256657-review.html`; the PR adds `induction-step-maybe-poison.ll` and related tests. | Source-level review only. No Rust schema or MIR claim. |

Additional source/action candidates are `dimforge/rapier#1007` (base `b82079ac41310a8af438af95b49b8fa551ce650f`, head `6ae357825d13f312971f47f98ed378a0340f5fe0`) with `.tools/rapier-1007-review.html`, and `dimforge/rapier#1014` (base `af33273434ac2655767ecba974f17043c4089563`, head `e92bfcafbf8225025694ce61b2304c1fc6fab2c4`) with `.tools/rapier-1014-review.html`. Their automatic reports show action differences but leave scalar models open. `rust-lang/rust#168260` and `embassy-rs/embassy#7900` remain in the rotating reserve cohort. Recheck support before assigning either case.

## Recording

For each assignment retain the revision, condition, available evidence, independent answer key, decision, justification, active time, preparation and build costs, waiting time, and any manual repair. Record failed preparation and contaminated cases explicitly. Ask about voluntary use after a real opportunity. See the [evaluation design](../../docs/design/evaluation.md#experiments) for the decision criteria.

## Autonomous model observations — not a human pilot

At 2026-12-28 04:15 UTC, two independent read-only model reviewers examined the ordinary diff and the CircuitPR report separately. They are observations about the prepared materials, not developer sessions and not entries in the human measures above.

- The ordinary-diff reviewer approved the upstream DataFusion change from primary source. It identified a skew outer-join/`LIMIT 500` case where the base preserves an input NDV of 100 while the limited result is 6, and an inner-join case where the old folded result is 100 instead of 10. It did not run the DataFusion tests locally; reported CI success is not independent local reproduction. It left a follow-up question about whether `Statistics::with_fetch` should demote exact column statistics when a limit caps an inexact row estimate.
- The CircuitPR-report reviewer also approved the upstream change with reservations. It explicitly retained the source-lifted `engine=source`, open checks, uncovered files and uncovered functions. It used the separate native replay only as behavioral evidence and did not claim a MIR proof.

These reviews do not establish review time, voluntary return, human approval or human manual repair. The human pilot remains pending.

## Prepare a fresh case

The `.tools/` paths above refer to local historical outputs. A clone does not contain those reports. Follow the [guide](../../docs/GUIDE.md#review-a-pull-request) to prepare a new report and compare both returned SHAs to the inventory before use. If either revision differs, treat it as a new case. The [DataFusion native fixture](physical/README.md) and [blind model materials](README.md#results-of-three-series) are available separately. Do not give a participant an unredacted organizer report.
