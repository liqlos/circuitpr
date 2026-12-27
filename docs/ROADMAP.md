# CircuitPR roadmap

The goal is to let developers design, change and review real software through an executable specification. They should be able to ask for a change, see its consequences, inspect the relevant Rust and edit either side. The [v6 proposal](design/CircuitPR-v6.md) describes the intended experience. The [guide](GUIDE.md) describes what runs today.

## Where the experiment stands

The CLI can extract models, generate patches, preserve manual blocks and check selected computations, transitions and traces. The [compiler experiment](../compiler/README.md) separately compares typed MIR across two revisions. It can import some dependency bodies and reuse a checked result for identical arguments within one build. A reusable symbolic proof across builds is still a research goal.

[Before composition](../research/compiler/compiler-measured.json) and [after composition](../research/compiler/composition.json) give the same six verdicts. All six come from Embassy #7248, which contributes 2,381 of 2,468 pairs. The other 15 PRs contribute 87 pairs, all open. This sample cannot estimate coverage across Rust projects.

| Stage in the latest run | Count | Interpretation |
| --- | ---: | --- |
| Successful builds | 110 | Both sides of the build matrix. Recursive import was added during the run, so repeat with one driver before attributing a change to it. |
| Matched on both sides | 1,527 | Another 39 matched on one side only and 902 had no match. |
| Matched pairs containing calls | 1,218 | Only two had an executable caller with a call on at least one side. One reached comparison. |
| Pairs with executable programs in at least one shared configuration | 12 | Five equal, one different, six unresolved. The full census has 2,462 unresolved pairs. |

The driver imported 894 definitions summed across 89 builds. No changed pair reused a callee result. In `wait_for_out_packet_memory`, the L552 bodies were empty and H563 required `wait::block_for_ns`. Ignoring the delay would erase observable behavior. Keep this as a negative control. For a positive difference, `byte_to_bcd2(10)` returned `(1, 16)` and `(1, 0)`. Whether that change was wanted is a review question.

## Next task — find where callers become unsupported

1. Run the [driver tests](../compiler/README.md#local-checks). Inspect [program, shape, place and call lowering](../compiler/src/scalar.rs) and the [driver export](../compiler/src/main.rs). Today a missing program often erases the reason lowering stopped. Record the first unsupported operation with its location and stage. Keep unsupported execution open.
2. Distinguish missing or ambiguous definitions, unresolved instances, type and const substitutions, lifetime-only arguments, input shapes, projections, return destinations, side effects and unavailable bodies. Track both sides by configuration in [the measurement script](../research/compiler/compiler_measure.py). Separate overlapping flags from a mutually exclusive first failure. Count how many calls actually reach a callee and reuse a result.
3. Exercise these distinctions on small compiled examples. Include two distinct instantiations of one generic helper, a nested cross-crate call, a changed helper and a missing body. Check that neither another instantiation nor another build can supply a stale answer.
4. [Rebuild the same matrix](../research/compiler/README.md) with one driver, in a new absolute `CIRCUIT_LAB` directory. Keep the original JSON. Compare coverage, time, space, verdicts and regressions for all 16 PRs and separately without #7248. Report incomplete builds. Confirm every previous witness or explain the change.

The deliverable is a ranked breakdown of lost callers and a reproducible example for the largest actionable class. Use it to choose the first semantic extension. Importing more definitions alone is a poor success metric.

## After the breakdown

1. **Represent real calls.** Start with the largest measured loss. Resolve concrete Rust instances in the caller environment. Keep distinct type and const substitutions separate. Model field reads, return destinations and writes through borrowed places. Test against native execution on trusted fixtures. Require a new end-to-end verdict or an explicit account of the remaining blocker.
2. **Reuse proofs.** Infer what the caller observes. Prove a helper summary under stated preconditions and discharge them at each call site. Include panic, writes and termination where relevant. Check dependency changes, build flags, target and toolchain before any cross-build reuse. Compare reuse on and off, including adversarial changes to nested helpers.
3. **Scale beyond enumeration.** Share equivalent expressions, compare symbolic results and use invariants for loops. Check small domains against exhaustive execution. For async and stateful code, connect trace steps to values, reachability, cancellation and destructors. Model external effects explicitly. Keep partial results and identify the next unresolved obligation when resources run out.
4. **Review architecture and modularity.** Trace one call from rustc through the Python experiment and the Rust CLI to the diagram. Identify duplicated semantics between typed and textual MIR. Decide which module owns instance identity, effects, proof evidence and source mapping. Migrate one path behind a tested boundary before reorganizing crates. Keep unstable compiler APIs out of the ordinary CLI build.
5. **Make the result useful in review and editing.** Show the behavioral change and a replayable example first. Link each block to the exact source revision on demand. Preserve and visibly mark manual code. Keep structured agent requests and optional manual inputs, with a preview and undo. Defer speech recognition. Test code alone versus diagram plus source navigation on blind, corrected PRs. Track true findings, false alarms, time and mistaken confidence in open results.

Use new PRs to challenge an abstraction after it works on the fixed cohort. Avoid per-project exceptions. Revisit priorities when the measurements change.
