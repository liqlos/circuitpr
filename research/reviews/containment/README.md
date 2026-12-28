# Can a diagram permit more than the code?

Keep the protocol and proof artifacts until a replacement compiler study is available. This follows the [positive execution experiment](../diagram-check/README.md).

## Protocol fixed before comparing the diagrams to compiler graphs

1. Use the same five heads, source sites, suites and frozen graphs. Preserve the two old stress variants exactly. Report all ten attempts. Compare each proposal on its own to code. Independently compare each stress variant with the original diagram by two language inclusions. A mutation that adds no word is a negative control. An original diagram is a candidate, never an oracle for the program.
2. Observe the original fixed vocabularies of statement entries in serial execution. Dump unoptimized rustc MIR of the selected functions with observable marker calls. Validate source binding, IDs and instrumented test runs against archived positive traces. Cover only the named builds and configurations. Reject inventory gaps, new instrumentation paths outside the extracted machine, unsupported control transfers and inconsistent evidence. Treat ordinary function calls as potentially returning, branch outcomes as nondeterministic and invisible operations as silent. Consider serial, non-reentrant calls with normal returns. No claim about data, arbitrary callbacks, panics, durability or concurrency.
3. Explore the product of the candidate automaton and compiler-derived observers to a fixed point. A complete candidate word with no compatible abstract code path is evidence against the diagram under these assumptions. State any path bound or proof limit. Report which original models already fail. An absent counterexample stays open with respect to concrete feasibility. Provide diagnostic inputs, site numbers, source links and proof checks. No per-project branch knowledge or per-case transition rules in the verifier.
4. Retain unmodified diagrams, equivalent renamings, ordinary traces as reachability controls, all old omission, reorder, restriction and caption cases for perspective. Check broad variants against all monitored paths. Attribute a new issue only when its candidate path belongs to the mutant and falls outside the author model. Distinguish generic existing issues from newly introduced behaviors. Include a deliberate abstract path requiring impossible data, a real control outside a reduced test set and a loop to expose bounded search limits. Keep follow-ups separate.

## Results

**Nine edits added paths. All nine have a new counterexample.** The tenth edit preserved the path language. All ten passed the earlier test-based check. The same five LLM drafts and two mutations per draft were reused. These are targeted faults in selected functions, not an estimate of recall on new projects.

| Frozen PR and site map | Relax a phase by adding the omission as an alternative | Allow any order, shortest local example |
|---|---|---|
| [clap #6575](../diagram-check/models/clap-6575/README.md) | Equivalent. The omitted repetition already allows zero iterations. | End after 2, before 4 or 5 |
| [regex #1394](../diagram-check/models/1394/README.md) | 2 3 4 5 6 7 **9** skips capture-name reset 8 | End after 2, before 3 |
| [rust-url #1194](../diagram-check/models/rust-url-1194/README.md) | 20 **27** omits recording the last at sign at 21 | End after 1, before 2 |
| [Ratatui #3060](../diagram-check/models/ratatui-3060/README.md) | 13 14 **16** returns bounds before calculating the last index at 15 | End after 1, before 2 |
| [pulldown-cmark #1194](../diagram-check/models/pulldown-cmark-1194/README.md) | 10 11 **16** returns success without any match arm at 12–15 | End after 1, before 2–9 |

A counterexample is a complete diagram execution, sometimes just a premature end. A reviewer can open the [frozen site inventory](../diagram-check/models/) for the matching file and lines. The [report](report.json) stores a shortest word per failing procedure, its local projection, the first incompatible event or end, possible alternatives, and the separate comparison with the author. The [hardware results](pdr.json) agree on all 40 code comparisons. The 17 failed inclusions comprise nine broadenings, four omissions and four swaps. The remaining 23 include all five drafts, phase renames, caption edits and stricter conditions. A restriction can pass this direction while rejecting actual executions. One swap across procedures escaped local ordering. The earlier [execution study](../diagram-check/README.md) catches all 15 restrictions, omissions and swaps.

## What transfers from processor verification

- [Manolios and Srinivasan](https://doi.org/10.1145/1367045.1367054) relate a pipelined machine to its ISA by refinement. The abstract motivates deciding what is visible across internal steps. Here a tick is a selected statement entry. Other blocks are silent. No cycle timing, progress or hardware equivalence claim transfers.
- [EQY's miter](https://yosyshq.readthedocs.io/projects/eqy/en/latest/xprop.html) motivates a shared input and a directional safety property. Prior tests checked sampled code words against the diagram. Now the error signal is **diagram can finish AND some function has no matching normal execution**. Keep every possible code alignment alive for that same event stream. A single failed choice is insufficient. A symbol removed from a phase stays in the declared alphabet, otherwise the monitor could silently skip it.
- [Bradley's IC3](https://theory.stanford.edu/~arbrad/papers/IC3.pdf) searches for an inductive invariant or a counterexample. We ran [ABC](https://people.eecs.berkeley.edu/~alanmi/abc/abc.htm) PDR on actual sequential circuits generated with Yosys. One latch per retained state, arbitrary event bus, epsilon closure before the next step. ABC checked invariants for 23 properties and reached the bad output for 17. No chosen unroll depth. The direct [product search](product.py) breadth-first explores sets of states until a shortest witness or exhaustion. Finite subsets can grow exponentially. PDR uses a different encoding but shares the grammar, input machines and observation assumptions. It checks direct inclusion only. Edit attribution additionally requires a word outside the original language.
- [Counterexample-guided refinement](https://cs.cmu.edu/~emc/papers/Papers%20In%20Refereed%20Journals/SAT-Based%20Counterexample-Guided%20Abstraction%20Refinement.pdf) motivates adding facts where abstraction loses a decision. Here an overly permissive code abstraction can hide a real disagreement. A word absent even from that abstraction is excluded under the stated scope. A word inside it still needs a feasibility check.

## Scope and follow-up

The [MIR importer](mir.py) reads a pinned human-readable compiler format for 14 bodies, 158 markers, 122 diagram events. The builds reproduced 2,419 passing tests including all 748 nonempty marker sequences. Branches are independent. Normal calls may return, other procedures' events are projected away, and normal returns permit another invocation. This enlarges the set of code paths. Serial completed executions only. Reentrancy, unwinding, concurrent interleavings, alias effects, builds outside the selected configurations and differences introduced by instrumentation remain outside the claim. Exclusion concerns the marked code under these assumptions. No missing test or elapsed timeout establishes impossibility. No proof of reverse inclusion, captions, business intent or a defect in the upstream PR follows.

**Exploratory result after inspecting clap.** The original expression allows collecting and consuming independent counts. The [source](https://github.com/clap-rs/clap/blob/034ed9f513f34044bb8bac3f310fccbdb232166b/clap_builder/src/parser/parser.rs#L1398-L1407) creates a fresh vector. The checker found `2 5 6 9 11` automatically. No push at 8 occurred, so the consuming iterator cannot supply the element needed for 11. The original and the redundant mutation share this error. The text may convey the intended dependency to a human. Its executable expression loses it.

[Refinement](refine.py) recognizes an isolated standard vector, push, ownership transfer, iterator next and discriminant by local MIR use chains. It tracks unknown, zero, one or at least two elements. Consuming from at least two leaves one or at least two. The recognizer matched one of 14 bodies. The [derived block IDs](vectors.json) are output from MIR for portable replay. No project name, marker ID or branch table selects the idiom. This post-hoc summary assumes the matched library methods have standard semantics and a single local owner. Its textual matching is experimental. The count control tests empty, single and repeated consumption. It has no independent held-out Rust validation and is excluded from the 40 hardware checks. All archived hits still pass.

Next, freeze this summary before trying unseen code. Use compiler identities and ownership information, check shared predicates against the same symbolic arguments and compose direct calls with their return sites. Prioritize obligations on which an actual diagram decision depends. An unsupported summary must leave the comparison open. Do not spend time rewriting a diagram solely because one test did not exercise a path.

## Reproduce

From this directory with Python 3.11+ and assertions enabled. The [seven controls](test_product.py) include an unobserved real sequence per suite, a shortest difference at 81 events, an intentionally incompatible pair of guards, ambiguous matching and a required return boundary.

```sh
python3 -B experiment.py
python3 -B refine.py
python3 -B -m unittest test_product
```

For a fresh hardware comparison from the repository root, use Docker. Logs and the last generated miter stay under ignored scratch storage. Tool output changes can yield an open result and fail the comparison.

```sh
docker build -t circuitpr-abc research/reviews/containment
mkdir -p .tools/inclusion/abc
docker run --rm --network none --cap-drop=ALL --security-opt=no-new-privileges \
  -v "$PWD/research/reviews:/review:ro" -v "$PWD/.tools/inclusion/abc:/proof" \
  -w /review/containment circuitpr-abc python3 -B hardware.py /proof
```

To rebuild from upstream, first review and run the [prior offline suite setup](../diagram-check/README.md) through its rebuild step in a disposable environment. Reuse its source and dependency caches. This executes upstream code. The compiler wrapper enables unstable MIR dump flags for workspace code. Duplicate marked crate builds must yield identical observations. The previous study's toolchain and host architecture matter.

```sh
python3 -B rebuild.py ../../../.tools/diagram-check/new ../../../.tools/inclusion/new circuitpr-replay
python3 -B refine.py ../../../.tools/inclusion/new
```
