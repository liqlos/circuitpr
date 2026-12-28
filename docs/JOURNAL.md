# CircuitPR work journal

Newest checkpoint first. [Recovery instructions](../AGENTS.md) · [Project priorities](ROADMAP.md)

## 2026-12-28 15:00 UTC · Active · Blind mutation test for generated diagrams

- Main from `4f3c026`. User requests real PR diagrams by LLM and blinded fault detection without project rules. Put human pilot on hold. Independent syn instrumenter and five isolated authors. Recovery in research/reviews/diagram-check. GH Git heads verified, clean and --arms passed 2419 tests each. Second pair running with named tests under .tools/diagram-check. All five originals received from static packets only. Next freeze checker, prepare faults without looking at sequences, then evaluate. No equivalence claims.

## 2026-12-28 14:59 UTC · Complete · Public replay and reviewer comprehension

- Main from `b795607`. Added public replay to scripts/replay, review_pr.py, CLI and Studio. Documented usage in GUIDE.md, updated README with a native rust-url screenshot. [Study and PR identities](../research/reviews/public-replay/README.md). UI reviewers requested commands and executed-source labels. Included both after comprehension checks.
- Seven of 22 repeatable differences, all seven rechecked with the full GH loader. The dead-branch Docker regression stayed open. Two rounds of six independent Luna Low sessions, 84 answers. No diagram advantage. Workspace tests, 17 Python checks including Docker, 21 browser tests and mobile layout passed. Local .tools/public-replay contains disposable builds and original packets. Next follow the human decision test on the roadmap. Run the Jiff command in GUIDE.md to reproduce. Human outcomes remain unknown.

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
