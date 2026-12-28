# Can one diagram path contradict an earlier decision?

**Yes. Five candidate traces in changed functions conflict with Rust when the checker remembers earlier facts.** Three require a condition to change without a write. Two require the caller to take a branch inconsistent with the recorded return. A sixth example in unchanged code consumes an empty vector. These are extra paths in generated control-flow models. No upstream bug or reviewer success rate is inferred.

[Nested calls](dispatch.md) follows trait implementations, hidden helpers and callback arguments across the same ten heads.

## What a reviewer can check

- [ripgrep, line 545](https://github.com/BurntSushi/ripgrep/blob/f545727f5b82b3417a66d5a7b630138dc40e0bc6/crates/printer/src/util.rs#L545-L571) takes the multi-line route. Line 571 then requires the same immutable Boolean to be false on the candidate route. The second test must take the other edge. This was a held-out change.
- [serde_json, line 1355](https://github.com/serde-rs/json/blob/ae4a7dec347c15889cac39e77b7ec2976561a706/src/de.rs#L1355-L1364) rejects the comma guard and then enters the error arm as if the same flag were true. [cc, line 331](https://github.com/rust-lang/cc-rs/blob/775d2c6d473cd6cd43fae76320ccc79345c8287d/src/flags.rs#L315-L335) contradicts a previous check of the same feature setting inside one iteration.
- [syn, line 322](https://github.com/dtolnay/syn/blob/1396c25ca93e9258f71d0d3622248a514097c51d/src/path.rs#L321-L327) calls a lookahead helper. The recorded child returns true. The candidate continues into type parsing. Turning off return-value transfer opens this path. The [cc helper](https://github.com/rust-lang/cc-rs/blob/775d2c6d473cd6cd43fae76320ccc79345c8287d/src/flags.rs#L268-L273) returns Some but [its caller](https://github.com/rust-lang/cc-rs/blob/775d2c6d473cd6cd43fae76320ccc79345c8287d/src/flags.rs#L315-L319) takes the None exit.
- [syn expression parsing](https://github.com/dtolnay/syn/blob/1396c25ca93e9258f71d0d3622248a514097c51d/src/expr.rs#L2347-L2389) creates a vector, bypasses every push and enters the body of a successful pop. The changed PR concerns another part of the parser. This observation counts only in context.

## Selection and results

### Protocol before inspecting new bodies

Use December 2026 merged GitHub Rust heads selected on buildability and implementation changes involving loops, multiple operations or helpers. Include compiler-visible code beyond the edited lines but label it separately. Retain failures. Freeze the prior Vec recognizer before inspection. No repository-specific semantic annotations. Compare control only with repeated Boolean decisions, call-site-matched returns and the existing owning iterator summary, separately and together. Distinguish unreachable event orders from missing input evidence. Check reachable examples and report unsupported constructs. Use generated adversarial paths alongside unedited code. An abstract exclusion is conditional on the observed alphabet and normal serial calls. No statement of PR correctness.

ripgrep merged on November 22 and extends the originally planned December window. Seven [initial PRs](heads.json) informed development. After freezing the monitor at `99c6829`, we compiled [three more heads](unseen.json) from toml, ripgrep and bat. Later edits invalidated stale temporary links on writes, added scalar argument transfer, controls and replay checks. The headline counts were unchanged. The original owning-iterator summary in [the first study](../containment/refine.py) stayed frozen throughout. The small follow-up sample is exploratory. Some PRs are small even when the surrounding function is complex.

| PR merged Nov 22 – Dec 27 | Touched bodies | Candidate paths | Bodies with guard conflicts | Exercised direct sites | Return conflicts |
|---|---:|---:|---:|---:|---:|
| [rust-lang/flate2-rs #603](https://github.com/rust-lang/flate2-rs/pull/603) | 4 | 20 | 0 | 3 | 0 |
| [rust-itertools/itertools #1158](https://github.com/rust-itertools/itertools/pull/1158) | 6 | 6 | 0 | 1 | 0 |
| [serde-rs/json #1384](https://github.com/serde-rs/json/pull/1384) | 13 | 99 | 1 | 2 | 0 |
| [dtolnay/syn #2098](https://github.com/dtolnay/syn/pull/2098) | 4 | 33 | 0 | 6 | 1 |
| [rust-lang/cc-rs #2197](https://github.com/rust-lang/cc-rs/pull/2197) | 6 | 45 | 1 | 2 | 1 |
| [rust-lang/cc-rs #2207](https://github.com/rust-lang/cc-rs/pull/2207) | 4 | 24 | 0 | 2 | 0 |
| [image-rs/image #3177](https://github.com/image-rs/image/pull/3177) | 1 | 9 | 0 | 0 | 0 |
| [toml-rs/toml #1274](https://github.com/toml-rs/toml/pull/1274) | 1 | 7 | 0 | 0 | 0 |
| [BurntSushi/ripgrep #3626](https://github.com/BurntSushi/ripgrep/pull/3626) | 3 | 12 | 1 | 4 | 0 |
| [sharkdp/bat #4214](https://github.com/sharkdp/bat/pull/4214) | 1 | 11 | 0 | 3 | 0 |
| Total | 43 | 266 | 3 | 23 | 2 |

A touched body has at least one normal MIR instruction whose span starts on an added Rust line in the PR file patches. These are pinned PR heads, not before/after deltas. Only built library configurations count. Comments, test changes, excluded targets and source spans outside this match may not contribute. The same cc workspace occurs twice. The [report](report.json) separates untouched context, keeps the first witness per body per domain and records caller and child blocks for tag conflicts. Numeric IDs are local to a compiler build. The source span identifies the rejected decision. The rest of a contradiction may involve unedited lines.

**How candidates were generated.** [Shortest normal routes](monitor.py) from entry through each selected outgoing branch, direct call or vector operation to a normal return, plus one route per return. Deduplicate identical block sequences, discard contradictions already visible with propagation but without learned branch choices, child facts or vectors. This is a deterministic sample. Other prefixes, longer loops and projected source alternatives may be feasible. The [study](study.py) repeats the check with guards alone, counts alone and both. Counts are per body with a witness, not a fraction of detected faults. No LLM-authored diagrams were scored in this experiment.

**Calls.** The [importer](ingest.py) joins a Rust THIR direct definition at a call span to an unambiguous MIR body via its end position and name. It resolves 49 local sites in touched bodies. The paired test includes sites with either endpoint touched, including callers in surrounding code. It requires a complete control candidate for each side, no extra linked calls in the pair and no direct self-call. It keeps a representative child path per observed result. The 23 exercised sites are not a coverage fraction of those 49. All 23 had an alternate continuation for the same helper. All 23 deliberately redirected returns failed the stack check. Those edits violate the return protocol by construction. The two tag conflicts above follow ordinary edges and disappear with value transfer disabled. Matched paths are open controls, not recorded executions.

**Vectors.** The original fixed-shape recognizer matched zero of 43 touched and zero of 10,349 surrounding bodies. There were only ten textual Vec call sites in touched bodies. The general count tracker ruled out zero additional touched paths and found the syn pop among surrounding bodies. It tracks a fresh local vector with new or with_capacity, moves, push, pop, clear, len and is_empty, and owning iteration. Each candidate has its own integer count. Unsupported uses discard information. A count can eliminate a path without knowing element identities. Receiver fields, aliases across calls, arbitrary iterator adaptors and equality of two collections remain open. No positive held-out result for Vec in a changed function.

## What the checker accepts as evidence

[Replay](stack.py) takes a finite word of procedure and basic-block pairs. Each local normal edge must exist. Each linked call starts a fresh frame, retains its continuation and resumes precisely that caller on return. Known primitive arguments in simple positions can enter the new frame. An observed Boolean or supported standard enum tag can flow back. The candidate supplies the callee path. An independent callee branch remains unknown without evidence. The stack supports nesting without a depth setting. The generator measures one linked call at a time. Unlinked calls stay opaque. No argument substitution for arbitrary places, reference side effects, dynamic dispatch, unwind, parallel schedules or async resumption.

The [monitor](monitor.py) propagates explicit local copies, repeated decisions through unaliased temporaries, some comparisons, Boolean negation and standard discriminants. Storage lifetime changes and assignments forget stale facts. Unknown expressions allow both outcomes. This is a trace filter over normal unoptimized MIR. It assumes standard library identities, compiler formatting, unaliased supported locals and ordinary control transfers. Text parsing, aliases, span collisions and incomplete call resolution are sources of error. Use each exclusion as a candidate for source inspection. Open means this monitor found no contradiction. A candidate BB word can fail while a different alignment of a coarser human diagram succeeds. Proving exclusion for such a diagram still needs the [all-alignments check](../containment/README.md) with these facts in the search state.

## Controls and limits

- The [fixture](controls.rs) prints ten event sequences from two inputs and zero through four pushes. [Controls](test_trace.py) recover a matching normal walk independently of the monitor. All ten stayed open. Flip one repeated condition, invert either caller decision, add a consumption, or change the first callee's branch together with its caller. All 50 variants failed, each reopening with its corresponding domain disabled. Ten crossed continuations failed separately. These are controlled edits in a standalone executable.
- [Calibration](calibration.py) replays the earlier clap case on its own instrumented MIR. Thirteen distinct projected per-invocation sequences from 2,320 executions remained open on a shortest alignment. An extra iterator item on the no-push path was rejected again. Repeated words have identical replay outcomes. This calibration case motivated the original rule.
- Selected upstream runs passed 833 tests with four ignored across the builds. These are compiler environment checks. The real upstream PR runs do not provide block-by-block positive labels. The first syn library test build required all features. Its integration suite passed with those enabled. serde_json had zero library tests and ran the integration target instead. The image was built without default codecs. No held-out precision or recall follows from these counts.

## Reproduce

Keep the scripts and compact report until a replacement study is available. Upstream checkouts, cache, compiler dumps, generated paths and logs live in ignored `.tools/transfer` and can be archived after validation. Use Python 3.11+, Docker on Linux ARM64, Git, gh and the [pilot image](../../../scripts/replay/Dockerfile). Review dependencies before executing third-party builds. Fetches use the network and builds run offline. Rust 1.100.1 was used. Cargo resolution and unstable MIR and THIR text can drift. A new report must be compared with the archive. Use a fresh scratch directory.

From this folder run the controls independently of GitHub.

```sh
docker build -t circuitpr-local-replay - < ../../../scripts/replay/Dockerfile
work="$(pwd)/../../../.tools/transfer-replay"
bash controls.sh "$work"
python3 -B test_trace.py "$work"
```

For the matrix pick a separate fresh directory.

```sh
work="$(pwd)/../../../.tools/transfer-upstream"
python3 -B fetch.py "$work"
bash build.sh "$work" $(python3 -B -c 'from ingest import revisions; print(*revisions())')
python3 -B ingest.py "$work"
python3 -B study.py "$work"
```

The final command compares with report.json and saves full measurements in the scratch folder. For the old vector control, supply the clap builder MIR generated by the [earlier rebuild](../containment/README.md) to `python3 -B calibration.py "$work" /absolute/path/to/dump.mir`. To check an individual diagram trace, use `study.read` on the imported case and pass the body index and exact nested sequence to `stack.replay`. A mismatch contains the expected continuation or conflicting switch value.
