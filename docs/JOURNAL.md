# CircuitPR work journal

Newest checkpoint first. [Recovery instructions](../AGENTS.md) · [Project priorities](ROADMAP.md)

## 2026-12-28 19:52 UTC · Complete · Cross-module authoring trial

- Main from de8cac7. User chose standard MIT and requested history cleanup. Squashed the two license changes into a1e77aa using a checked lease. Anonymous GitHub API confirms MIT and identical LICENSE bytes. Compared three arms over five changes at the pinned serde_json revision. research/workflow/handoff stores requests, deltas, public checks and fault controls. All 15 restored trees matched. Each arm passed 5688 client checks. All had conflicting upstream tests under both flags. Schema caught a decision fault and missed manual label drift. Rerun from research/workflow/handoff/README.md. Scratch under .tools/handoff is local. README.md, research/workflow/README.md and docs/ROADMAP.md updated. Next verify the published result. No pending edits to the verifier. Human review pilot remains deferred.

## 2026-12-28 19:35 UTC · Complete · Public release and editing comparison

- Main from 80f928b. Published 80be0cf to origin/main, changed GitHub visibility and description and confirmed public metadata anonymously. README.md, docs/ROADMAP.md, inventory demo and research/workflow updated. Gitleaks found no leaks in 71 commits. Twenty-four isolated agent sessions submitted 60 changes to four small libraries. Every method retained manual code and selected the same reading of the ambiguous input. Strict MIR proved 9/12 after hand edits. Recheck with CARGO_NET_OFFLINE=true python3 -B research/workflow/editing/score.py and Z3 on PATH. Ignored .tools/edit-pilot/scores.json is local, archived submissions are tracked. Next decision is the deferred maintainer pilot in docs/ROADMAP.md.

## 2026-12-28 18:23 UTC · Complete · Callback counts

- Main from e94a940. Updated research/reviews/transfer and docs/ROADMAP.md. Ten heads, two counter runs each, 880/885 repeatable tests. All 12,449 complete activations matched. The graph requires 782 single calls and excludes zero of the 12 edits. All 12 conflict for their own activation. One edited packet occurs in other tests. Original controls reproduced, frozen observations re-collected, 16 checks and Ruff passed. From research/reviews/transfer run python3 -B counts.py ../../../.tools/counts ../../../.tools/transfer-live for ignored .tools/counts/counts.json. See dispatch.md to rebuild. Next carry branch conditions through wrappers. Reviewer pilot stays deferred.

## 2026-12-28 18:03 UTC · Complete · Automatic nested call binding

- Main from b3c8023. Ten heads and the stable observations in research/reviews/transfer. Updated research/reviews/transfer linker, replay, controls and dispatch.md, review indexes and docs/ROADMAP.md. Frozen input replay from research/reviews/transfer via python3 -B call_report.py ../../../.tools/transfer-live produced call-results.json. Observed compatible counts 98 → 3,301 → 4,711, including 1,410 possible callbacks. One cold timeout. Twelve deletion or duplication controls remain open. Compiled fixture, trace and projection checks, Ruff, driver build, strict payouts, 33 compiler and 13 native tests passed. Commit prepared locally for origin/main. Next check callback multiplicity against independent executions. Pending reviewer pilot remains deferred.

## 2026-12-28 17:24 UTC · Complete · Projected Rust branches and runtime controls

- Main from 90f246d. [Projection results](../research/reviews/transfer/projection.md), study index and roadmap updated. Matched silent closures, call summaries and streamed frontier reuse. Ten instrumented PRs, 885 tests twice. 218 stable complete test streams produced 12,449 local calls and 119 unique words. First control alignment contradicted 236 observations. All had a compatible alternative. Unrecognized macro sites initially caused control mismatches. Fixed MIR labels and nested scope separation. Of 4,711 nested invocations, only 98 have a full match, 4,609 control mismatches and four timeouts. Treat unresolved as open review work. One continuation token recovered all 23 planted destination edits on known cases.
- Control fixtures, prior report, 1,064 local comparisons, growth matrix and positive replay checked. Array/tuple snapshot comparison reproduced. From research/reviews/transfer run `python3 -B positives.py ../../../.tools/transfer-live --seconds 1` then `python3 -B evidence.py ../../../.tools/transfer ../../../.tools/transfer-live`. Rebuild instructions and stable observations tracked. Raw dumps and caches remain under ignored .tools. Next bind callbacks before reporting nested exclusions. Pending reviewer pilot stays on roadmap. Verify origin on publish.

## 2026-12-28 16:54 UTC · Active · Check projected branches

- Main from 90f246d. Review pilot deferred. Check exact alignment through silent MIR blocks, measure false exclusions with executable positives and growth on the same ten transfer heads. Next inspect .tools/transfer and research/reviews/transfer/monitor.py. Local only.

## 2026-12-28 16:29 UTC · Complete · Shared decisions and matched calls

- Main from `d7a316d`. [Experiment](../research/reviews/transfer/README.md), index and roadmap updated. Ten pinned Rust PR heads across nine repositories. In 266 proposed paths through 43 touched bodies, three guard conflicts. Separate nested tests found two tag conflicts and rejected 23 deliberately wrong resumptions. Frozen vector summary matched zero. General counts excluded one empty pop in unchanged syn context. No changed Vec witness. Coverage of arbitrary projected diagram paths remains open.
- THIR owner and call joins, matched frames, temporary invalidation and scalar binding verified. Fixed omitted last formal and JSON tuple comparison. The pre-extension and final reports agreed. 833 upstream test passes, 10 observed fixture controls, 60 rejected edits and 13 prior clap projections. Checked additional integration targets for empty serde library tests and syn feature requirement. Full replay compared with tracked report. From research/reviews/transfer rerun `python3 -B study.py ../../../.tools/transfer`. Ignored compiler inputs stay local. Next use projection-aware alignment and real positive trace controls alongside the deferred reviewer pilot. Verify remote after push.

## 2026-12-28 15:52 UTC · Complete · Extra paths in diagrams

- Main from `84f8e8c`. Protocol in `06a9100`. [Study and replay](../research/reviews/containment/README.md) plus review index and roadmap. Rebuilt marked suites, 2,419 passes and 748 matching hit sequences. Fixed duplicate workspace dumps by requiring equal graphs and resumed from .tools/inclusion/verified. Product and ABC agreed on 40 comparisons after correcting the observation alphabet. Nine genuine broadenings refuted, one redundant edit. Exploratory vector refinement found a path in the original clap diagram. Seven controls passed. Compiler 33 and native 13 checks passed.
- Run `python3 -B experiment.py` and `python3 -B refine.py` from research/reviews/containment. Raw MIR and ABC logs stay local under ignored .tools/inclusion. Next freeze the summary for unseen cases and check shared guards and direct calls alongside the pending reviewer pilot. Verify remote after publication.

## 2026-12-28 15:25 UTC · Complete · Blind diagram mutation study

- Main from `4f3c026`. Five independent model authors, one generic Rust probe implementer and four isolated caption reviewers. The [study](../research/reviews/diagram-check/README.md) takes priority over the pending human pilot. Kept first drafts, seeded variants, actual paths, diagrams, repeatable builds and negatives. Two Rust and three Python checks passed. Stable named libtest output fixed live attribution. A fresh checkout of each head reproduced 2,419 passes and all 748 nonempty traces. All 15 operational restrictions were contradicted. Captions and ten weakened versions escaped trace checks. Long-term conclusions remain open.
- Run `python3 -B evaluate.py` from research/reviews/diagram-check. Ignored .tools/diagram-check holds temporary outputs, logs and prompts. The roadmap records the remaining observable-property and reviewer tests. Documentation, research files, probe and links complete locally, verify Git after push.

## 2026-12-28 14:04 UTC · Complete · Automatic witness pilot

- Main from `dade2b9`. [Evidence and research](../research/reviews/witness/README.md). Six of eleven selected patches yielded local numeric pairs. Six Rust primitive replays passed, six independent Luna readers returned 36 answers. One example failed caller reachability. No demonstrated diagram advantage.
- Packets in ignored `.tools/witness`. Recheck with `python3 -B ../../research/reviews/witness/replay.py *.files` there. Next lift candidates through real callers and compare stable public outcomes before showing examples. Human validation remains open.

## 2026-12-28 13:47 UTC · Complete · Three-way Luna Low review pilot

- Main from `d42a967`, previously pending commits pushed and verified. [Pilot](../research/reviews/luna-dec28/README.md) and review index updated. Verified both revisions of eleven Rust files. Two C++ imports yielded no functions. Fifteen independent sessions returned 72 answers. Corrected a grader index and excluded the flawed directed Tokio key before decoding. No observed visual advantage.
- Inspect `research/reviews/luna-dec28/answers.json` for individual results. Raw packets remain local in `.tools/luna-dec28`. Next test a replayable example on an unfamiliar change with a maintainer per the roadmap. Human benefit remains unknown.

## 2026-12-28 13:30 UTC · Complete · Evidence audit, cleanup and product direction

- Local main from `86c18e9`. Commits `280eb2b`, `15a484f` and `993345b` cover compiler identity, native replay, restricted domains, trusted builds and report scope. The documentation revision retires v5, consolidates the journal and moves the reviewer decision ahead of additional engine coverage. No push.
- Passed 261 Rust tests with the driver, 55 Python tests, 20 browser tests, formatting, Clippy and local Markdown links. A shadowed `min` now stays open with and without the driver. Replayed all 110 frozen builds with `--shared-cache` in `.tools/audit-scope-final.json`. Per-PR totals match the prior archive. No fresh upstream rebuild is claimed. The earlier attempt stopped with ENOSPC before any slot completed. Removed disposable builds, test clones and obsolete notes. Archived facts remain local.
- **Next on “continue”.** Prepare the [first review session](../research/reviews/pilot.md#first-session) from a clean checkout. Verify the exact revisions and a distinguishing input before presenting the case. Compare the normal AI-assisted workflow and equivalent text as specified in the [roadmap](ROADMAP.md). No participant results or outreach are assumed.

## 2026-12-28 05:46 UTC · Previous local work

- Main through `86c18e9` includes compiler composition and public PR materialization, source comparisons, native replays and the generated helper roundtrip. Detailed historical checkpoints are in `git show 86c18e9:docs/JOURNAL.md`. Review [experiment limits](../research/compiler/README.md#composition-results-and-limits) and the [pilot](../research/reviews/pilot.md) before relying on old results.
- H563 delay effects, unsupported owners and inputs, and DataFusion effects remain open. The [roadmap](ROADMAP.md#acceptance-and-next-priorities) tracks unresolved product work. There is no completed human pilot.
