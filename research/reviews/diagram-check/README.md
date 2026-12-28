# Can we detect mistakes in generated behavior diagrams?

## Results

**15 of 15 seeded path errors, 0 of 5 false action captions.** The checker found a specific upstream test for each deliberately missing step, order reversal and tightened branch. Both the five first drafts and five phase-renaming controls accepted every observed path in their declared scope. This is a statement about path inclusion on tests. The strongest evidence against using that result as a correctness badge is that the same checker also accepted an unordered bag of actions in every case.

These five PRs have complex surrounding behavior. We deliberately scoped the experiment to the functions listed in [cases.json](cases.json), including the caller for three changes. A field value can change while the observed order stays identical. The implementation cannot tell those apart. A token records entry into a statement, including an attempted side effect. A visit alone leaves the values, durability of a write, concurrency and intent open.

| PR and generated diagram | Suite passed | Hit scope | Distinct visible paths | Dropped step | Reversed order | Stricter condition |
|---|---:|---:|---:|---:|---:|---:|
| [clap #6575](models/clap-6575/README.md) · argument precedence | 912 | 549 | 102 | 13 | 28 | 193 |
| [regex #1394](models/1394/README.md) · parser reuse | 30 | 20 | 20 | 20 | 20 | 1 |
| [rust-url #1194](models/rust-url-1194/README.md) · authority parsing | 77 | 53 | 21 | 16 | 45 | 16 |
| [Ratatui #3060](models/ratatui-3060/README.md) · list padding | 67 | 54 | 18 | 35 | 35 | 24 |
| [pulldown-cmark #1194](models/pulldown-cmark-1194/README.md) · table recognition | 1,333 | 72 | 54 | 70 | 62 | 8 |
| **Total** | **2,419** | **748** | **215** | **154** | **190** | **242** |

Last three columns count newly rejected tests for one fault per cell. The same test can reject several variants. These are 15 seeded faults. The 586 combined mismatches share tests and control paths. They cannot serve as independent estimates of detection probability. Likewise an open result on a clean model gives no general false alarm rate. The set includes small patches in complicated code, selected for observable control flow, one changed production file per case and accessible Rust suites. It offers little evidence about modeling an entire system.

### What the checker actually caught

[Regex #1394](https://github.com/rust-lang/regex/pull/1394) allows reusing parser state. The model author wrote `23 (24 25?)?` after leaving the loop. Step 23 attempts to finish the group. If that succeeds, step 24 checks the nesting limit. Only a successful check reaches step 25. I removed the optional exit after 24. A single upstream test refutes this change.

```mermaid
flowchart LR
  g["23 Finish group"] --> n["24 Check nesting limit"]
  n -->|success| ok["25 Construct result"]
  n -->|error| leave["Leave via ?"]
  leave -->|next invocation| again["10 Reset parser"]
```

The [upstream test](https://github.com/rust-lang/regex/blob/af91fe136bc59cc5eec826980b467a43ff143e0c/regex-syntax/src/ast/parse.rs#L2656) tries a repetition at nesting limit zero. In the failing trace the last observed step is 24, followed by 10 on the next invocation. The mutated diagram still expects 25. The error exit in this illustration is the source explanation for a gap, with no separate error-value probe. The trace checker gives the event IDs, test and line numbers automatically.

Other examples include a missing matcher removal in clap, swapped calls for the final bounds and padding search in Ratatui, failure to remember the first at sign in rust-url and missing alignment storage in pulldown-cmark. [All seeded claims](faults.json) · [First divergence, expected alternatives and test names](results.json).

The original [clap model](models/clap-6575/README.md#remove) first collects reverse overrides. Its phase permits zero or more removals afterwards. We removed that deletion loop in the diagram. Thirteen tests disagreed, including `arg_matches::ids_ignore_overridden`. The checker observed entry to `matcher.remove` on line 1406 where the model expected the new argument to start. The program and all its tests stayed unchanged.

Statement identity matters here. If an author changes only the words at the direct removal site to claim the matcher stays untouched, all paths remain the same. The independent readers could see the removal call in the source. The trace alone cannot decide which IDs actually remained in the matcher.

### Why broad diagrams escape

A positive test can contradict a required action that failed to happen. It cannot contradict a diagram that also permits extra paths. As a [stress test](stress.py), we allowed each original phase to also skip a required action, then removed all order constraints in separate models. All ten passed the same positive paths. Combined with the five label faults, the unmodified path verifier exposed **15 of 30** deliberate errors across the main round and this follow-up. Operational restrictions, prose and additional paths have different observability, so keep their rates separate.

The static [caption readers](readers.json) flagged the five wrong descriptions twice each and flagged zero of the five original labels in two readings each. Each decision concerned a preselected source site. Both readers in each pair used the same model family and prompt. A maintainer can confirm these small contradictions by reading the linked operation. A general semantic guarantee for business rules, implicit effects or arbitrary phrases would require additional evidence.

### What abstraction cost us

We projected *both* the event streams and automata onto smaller vocabularies after the blind experiment. Silent edges preserve alternatives. The same faults were used in all views. [Projection results](projection.json) · [Rules](project.py).

| Visible events | Operational faults with a counterexample |
|---|---:|
| Full vocabulary chosen by each author | 15/15 |
| Direct calls, simple writes and explicit returns by a lexical heuristic | 11/15 |
| Statements starting on added lines from a zero-context Git diff | 4/15 |

The heuristic can include pure calls and miss multiline constructs. On rust-url the diagram selected 17 of 50 possible sites. Restricting it further to edited lines left two sites and one test, losing all three witnesses. These outcomes favor retaining implementation anchors behind collapsible phases. The review view can stay short while the checker sees the sequence inside the folded block.

### Sampling

These are five pinned post-change snapshots. [clap #6575](https://github.com/clap-rs/clap/pull/6575), [Ratatui #3060](https://github.com/ratatui/ratatui/pull/3060) and [pulldown-cmark #1194](https://github.com/pulldown-cmark/pulldown-cmark/pull/1194) were brought in for this experiment. [Regex #1394](https://github.com/rust-lang/regex/pull/1394) and [rust-url #1194](https://github.com/servo/rust-url/pull/1194) had appeared in the [public replay study](../public-replay/README.md). They were familiar to the lead. Every author worked in a fresh session. None received the earlier execution reports. We used unqualified function names for selection. That also selected two parse entry points with the same name, one of which stayed uncovered.

### Evidence boundary

The static inventory contains 158 statement sites. The authors selected 122. Two selected sites stayed unobserved, the regex public comment-parsing wrapper and the URL empty-host return at site 9. The other 36 inventory sites were outside the authors' diagrams. Unmapped code belongs in a coverage warning. A new model must keep the original observation alphabet to participate in this comparison.

We gave five separate LLM sessions the current source slice, title, implementation hunks and a static list of site IDs. We kept the first output for each with no execution-guided corrections. The checker and inputs were fixed in the study history before the faults were applied. The lead knew the source and designed examples of plausible errors by hand. This deliberately favors restrictions with clear source anchors. The anonymous scoring process receives no key or test expectations beyond diagram and execution. A maintainer chose the implementation scope and upstream suite per case. The checker and statement instrumentation stayed common. The per-PR algorithms, decisions and effect names in the model were written by the authors. Fault sites are case-specific experimental data. The verifier has no repository branches. Existing upstream tests are the only input source. The wording in the original diagram can overstate what the checker observes. Full language inclusion and exact output values remain open.

The first attempt to read live mixed output attributed different event streams to the same tests on successive runs. We discarded both and used named libtest capture sections. All 2,419 test names matched between clean, instrumented and repeated instrumented builds. Each captured path matched on both instrumented runs. Of these tests, 1,671 were outside the selected observations. The checker matches a complete serial test, which can include multiple invocations. It records no new call boundary by itself. The probe may change lifetimes and scheduling. It does not expand deferred code, and action identifiers are local to one file and revision.

## How it fits into CircuitPR

The lead used CircuitPR's existing Rust review to select modified production functions. For three review boundaries we included a nearby caller before requesting diagrams. Each case has a source inventory and alphabet. The diagram authors independently chose named phases and labels. [draw.py](draw.py) renders the same expressions used by the verifier. The graphs above are available as GitHub Mermaid panels for every case. This research runner sits outside the normal review command. It takes upstream tests and a diagram as inputs. Project onboarding and diagram authorship still require orchestration.

The [probe](probe/README.md) inserts markers at selected syntax sites. The [collector](collect.py) rejects ambiguous test output and quarantines disagreeing repetitions. The checker compiles concatenation, repetition and alternatives to an automaton with silent transitions. At each recorded step all currently possible states advance together. An empty set gives the first contradiction. The end of a test is checked too. A mismatch is evidence about the model versus an observed execution. A disputed source mapping or intrusive probe can explain the mismatch. [Explanation tool](explain.py) prints the smallest available test, a local prefix, the actual and expected actions, source locations and a Cargo filter. The number of tests fits different project sizes without enumerating every hypothetical execution.

**One direct consequence for the product.** Preserve the selected observation vocabulary when an agent revises a diagram. If a model edit drops the very source anchor that would contradict it, filtering the trace by the new diagram can hide the discrepancy. The command rejects a changed vocabulary. Additional events or new software versions require an explicit mapping review. Let an author expand a phase and check an individual label. Prefer expressing important postconditions as executable observations in a future test.

## Reproduce the findings

The clean checkout, dependency fetch and full replay were repeated for all five pinned heads. All 748 nonempty test paths and test counts matched the archive. Run these commands under `research/reviews/diagram-check` using Python 3.11 or later. The [recorded paths](paths.json.gz) are enough for this stage. The original graphs and source anchors live under [models](models). Run the [checker](check.py) against an alternative JSON model with the same observation boundary using `--model` instead of `--variant`.

```sh
python3 -B -m unittest -q
python3 -B evaluate.py
python3 -B explain.py 1394 --variant condition
python3 -B explain.py clap-6575 --variant omit
python3 -B project.py
python3 -B stress.py
```

To collect new paths, inspect the revisions and build dependencies first. Use Git, Rust, Cargo and Docker on a disposable machine. The [rebuild script](rebuild.py) fetches pinned source with Git, validates the inventory before compiling, fetches dependencies in a container and uses offline serial test runs with debug symbols disabled. Rust 1.100.1 on Linux ARM64 was used here. Upstream dependency resolution can drift for unpinned workspaces. Writable build caches stay under the scratch run. Dependency downloads run with network access. Test runs have networking disabled. A first fresh checkout encountered a rustup override while offline. The reproducer now selects the image's installed toolchain.

```sh
docker build -t circuitpr-replay - < ../../../scripts/replay/Dockerfile
python3 -B rebuild.py ../../../.tools/diagram-check/new --trust-builds
python3 -B evaluate.py --work ../../../.tools/diagram-check/new
```

Use a new scratch directory. The final command deliberately refreshes paths.json.gz and results.json. Check Git before adopting those measurements. [Probe details and limitations](probe/README.md). [Prompt](author.md). [Review priorities](../../../docs/ROADMAP.md). Archive earlier score files in Git when replacing the study.

## Protocol fixed before mutation scoring

Keep this pilot for comparison with the next independent representation. The protocol predates the first diagram.

Five Rust PR heads covering argument precedence, variable-height list navigation, a table delimiter state machine, URL authority handling and stateful regular expression parsing. Use existing upstream tests. Keep test inputs and all resulting traces hidden from diagram generators. A missing build, empty trace or uncovered action stays open. Use a single project-independent event language and checker. No PR-specific assertions in the checker or input generator. The base revision provides diff context. This experiment tests a diagram against the head.

Record statement **entry** with source offsets in functions touched by the PR. Instrumented code must pass the same selected upstream tests as the original. A test execution gives one ordered trace for the selected region. Test selection uses the existing Cargo harness and upstream suite names. A diagram author gets code, a patch and the static event key. It can select events, combine them into named phases and propose the order and alternatives in the format below. Each proposed phase means execution visited its source sites. The checker verifies visible order and occurrence. It cannot infer arbitrary English predicates, whether a call succeeded or a write persisted.

## Blinding and scoring

Use [the author contract](author.md). Authors see the selected head functions and implementation diff with numeric source IDs. They may inspect the static inventory. They get no execution data, project-specific harness or mutation key. Include every author attempt. Restrict traces to the vocabulary declared by the author and freeze that boundary for the variants. A meaningful variant omitting a step must keep the step observable. No tester may choose paths based on which ones trigger the mutations.

For each diagram retain the original and a presentation-only control that renames a phase. Deliberately damage three operational claims by dropping a relevant action, reversing two actions, and changing a branch or loop condition (e.g. make a conditional action mandatory). Add a fourth fault by lying only in natural language. Design mutations from source and the generated diagrams without consulting trace values. Record targets before execution. Shuffle opaque packets. The checker receives a fixed observation alphabet, an executable diagram and the recorded test paths. Keep the assignment key outside. Credits require a concrete test path accepted by the original and rejected by the variant. Report pre-existing problems separately. A missing trigger stays open. Blind negative controls must retain their outcomes. A caption alone has no executable consequence. Keep these errors in the overall denominator.

Build both clean and instrumented PR heads using the same upstream suites. Compare pass counts and recheck stable traces of distinguishing tests. The original base is context, no equivalence claim spans revisions. Tests may execute internal APIs. No proof of public reachability is inferred from a unit test. Keep Rust build inputs and raw captures under ignored .tools/diagram-check.

## Follow-up protocol

The first results warranted two separate checks. Do not add them to the frozen scores.

1. The trace language cannot read natural language. Give four independent Luna Low readers source, an exact source anchor and a single caption. Each sees one caption per project in [two mixed packets](audit.py), replicated twice. Keep surrounding execution data and the other wording hidden. Require a correct contradicts verdict with a supporting source operation to flag a seeded caption. Record unsupported verdicts and false alarms on original labels. This is a static opinion.
2. Test overpermissiveness using an unordered diagram that preserves the alphabet and one that adds a feasible-looking alternative. Keep each original path available. Report failure to refute an overbroad diagram separately. Positive executions alone cannot disprove pure language enlargement.
