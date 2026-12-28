# Can a generated, reachable example help review?

## What ran

We selected 22 previously unused Rust PRs in six repositories from the November and December 2026 merge lists. The set favors small library changes and includes cases used to develop the generator. [All comparisons](cases.json) include the merge base, PR head, environment, attempted calls and open outcomes. We checked the revision IDs against the local Git refs and the reviewed source blobs against both snapshots. The public loader fetched and rebuilt all seven successful comparisons from the PR URLs. Both commit IDs and the entire witness including outcomes and anchors matched in every case.

The full GitHub command reloaded all seven successful PRs. The base SHA, head SHA and full witness matched the direct engine run in every case. The sample includes changes used while building the generator. Search failure counts reflect the first study attempts.

- Seven PRs produced repeatable public observations with coverage in both builds. Four involved rust-url. The others came from Jiff, regex and rustc-demangle.
- Four searches ran calls without confirming a stable difference through a paired function. Eleven completed zero calls, including build and discovery gaps. All fifteen stay open. The eleven searches that ran clients tried 2,993 candidates in total. Repeated runs are excluded from that count.
- In a two-commit fixture the only edited expression was under a second zero check after an early return on zero. The engine tried four public inputs and emitted no witness. This is a regression check for the earlier [unreachable input](../witness/README.md#outcome).

A useful case is [rust-url #1194](https://github.com/servo/rust-url/pull/1194). The generator found that parsing `a://@` changed from accepting a URL to returning `EmptyHost`. Removing the at sign gave the same result in both builds. LLVM recorded execution in a private parser routine on both sides. The external client only called `Url::parse`.

## Reader results

Each column contains 14 responses from seven PRs. Each row gives counts for the first example, unchanged neighbor, mechanism and all three. [Directed answers](directed.json) and [open answers](open.json) include three-bit scores, assignments and session IDs. The graders saw shuffled answers within a PR. Two graders split the seven cases in each round. They could infer the condition from an answer that quoted the supplied example.

| Task and evidence | Changed input with both outcomes | Unchanged input with outcome | Mechanism | All three |
|---|---:|---:|---:|---:|
| Directed, diff | 14 | 14 | 14 | 14 |
| Directed, text | 14 | 14 | 14 | 14 |
| Directed, screenshot | 14 | 14 | 14 | 14 |
| Open, diff | 4 | 0 | 14 | 0 |
| Open, text | 11 | 2 | 14 | 2 |
| Open, screenshot | 11 | 2 | 14 | 2 |

In free review readers supplied more concrete examples when we provided them. Every group explained the mechanism. An omitted example could reflect the word budget or a decision to discuss another risk. We saw no reason to prefer the diagram over text for these tasks. Merge accuracy, human effort, voluntary reuse and performance on unseen repositories remain unmeasured. Future tests should hide the witness, ask readers to predict another case and check the prediction by execution.

Three fresh Luna Low readers looked at the first UI using real Jiff and regex reports. They correctly described the outcomes. They requested clearer evidence about why a helper was linked and how to reproduce the run. We added executed-region labels and workspace commands. Another fresh reader identified the empty host input, control, both outcomes and program disclosure from the updated screenshot. The screenshot cannot establish that its source links work. Browser tests check the revision destinations and navigation.

## How the search works

The [engine](../../../scripts/replay/run.py) pairs named functions by source path and symbol from CircuitPR. The [generator](../../../scripts/replay/discovery.py) visits rustdoc JSON, proposes calls from public signatures, constants, constructors, repeated operations, old literals, numeric boundaries and a short parser grammar. The grammar includes structured inputs informed by development cases. No per-PR harness, manual argument table or new regression test is passed to search.

The generator compiles one external client against the instrumented Cargo library at each revision. Each candidate runs in a fresh process. The client dumps its profile immediately after the invocation, before formatting its return. The runner requires matching file and function start with a positive LLVM count in the paired function on each side. It repeats both observations in new processes and checks the anchors again. An unchanged example also passes these checks. It may reach another modified function. The worker stops at the first qualifying difference with a control or after the proposed batch. It can report a difference without a control.

A witness establishes reachability from the generated crate client for these executions. Coverage identifies a visited function, even when the changed branch was skipped. Source links point to its entry. The signal is a difference in Debug output or caught panic. Debug formatting alone can change, hide fields or include unstable details. A panic can occur in any step of a composite invocation. Side effects, timing and correctness against intent remain open. The saved Rust program is a minimal client for manual inspection. The runner also includes coverage and panic handling.

The recorded development builds use the default Cargo features and the toolchain and target in each record. Both revisions use the same target. Dependencies without committed locks are resolved at fetch time. Rustdoc JSON needs unstable options and may change across toolchains. Searches can miss APIs with unsupported arguments, reexports, renamed functions, generic types, complex constructors, long state sequences and non-Debug outputs. Compiler rejection can discard a whole proposal batch. Runtime and memory depend on the project, argument products and compiler. An empty search supplies no equivalence evidence.

## Materials

Use the [guide](../../../docs/GUIDE.md#compare-public-behavior) with the PR URLs in cases.json. Compare SHAs before combining a fresh report with the recorded one. For [packets.py](packets.py) the ignored scratch directory .tools/public-replay contains numbered cases with a bare git directory, refs/circuit/base and refs/circuit/head, result.json, screen.txt and blind.png. The latter two were captured at 1120 × 800, full page, with the title neutralized and the PR link hidden. The second round reused the same files with shuffled presentation order. Retire scratch data after a replacement study. Both rounds are descriptive. Each arm had two readings per case and the same model family. Keep directed and open scores separate.

## Directed protocol

Frozen before readers. Keep this study with the implementation until a new sample supersedes it. Six fresh GPT-6 Luna Low sessions, shuffled order, two per condition per PR. One exposure per PR per session. No execution, tests, issue titles or external context for the readers. All arms receive the same changed implementation hunks with up to six context lines, excluding test hunks. Supplements are visible facts from the public replay screen as plain text or the actual screenshot with neutral title. Freeze the prompts and assignment in packets.py. Shuffle answers within PR before scoring.

Ask for a distinguishing public invocation and both outcomes, an adjacent case that behaves the same, and a reason or caveat a maintainer should check. Primary measure is full answers. Give one bit each for a distinguishing public invocation with correct before and after, a correct unchanged concrete control with outcome, and the mechanism below. An equivalent example counts. Report mechanism separately because the view supplies examples. A material contradiction invalidates its bit.

- 737. Negating minimum overflows even when subtraction fits.
- 1200. Guard excludes bytes above 127 from mask indexing.
- 1204. Empty direct opaque host rejected while internal URL path can bypass this check.
- 1394. State persists across parser reuse and capture or scratch state needs resetting.
- 105. Preserve symbol-like non-LLVM dollar suffix, distinguish LLVM case.
- 1161. Backslash handling depends on special scheme in port state.
- 1194. Empty host after userinfo at EOF or delimiter fails, distinguish absence of userinfo.

Fresh PRs relative to the older pilots. Development and validation cases included. Parser seed grammar informed by development patches. Success-conditioned convenience sample with repeated projects. No held-out generalization claim.

## Open follow-up

All 42 directed answers passed. Freeze six further isolated sessions before collecting open reviews. Keep the same assignments with a fresh shuffle and a generic prompt. "Review each implementation change for a maintainer deciding whether to merge. Identify the most important behavior change and any concern worth checking. Give your reasoning in about 105 English words per PR." Use the original key to measure spontaneous completeness and report partial answers. Score the mechanism independently.
