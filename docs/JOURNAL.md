# CircuitPR work journal

Newest checkpoint first. [Recovery instructions](../AGENTS.md) · [Project priorities](ROADMAP.md)

## 2026-12-27 16:18 UTC · Complete · Documentation audit and replay verification

- On main from 439ec53. Completed the existing documentation audit, archive-reader relocation and reproduction examples. Changed paths: `README.md`, `docs/**`, `research/compiler/**`, `research/ripgrep/README.md`, `research/workflow/**` and new `research/design/`; tracked baselines are preserved. Changes are committed locally; no push was made.
- Verified `python3 -B -m unittest discover -s research/compiler -v` (3 tests), `python3 -B -m unittest discover -s compiler -v` (5 tests), `cargo test --test native -- --include-ignored` (7 tests), and strict payouts in `.tools/audit-payouts-current.json` (all proved, none uncovered). A fresh `.tools/composed` replay in `.tools/audit-current.json` matches `research/compiler/composition.json`: 110 complete builds, imports, totals, PR summaries and results agree (5 equal, 1 different, 2462 unknown).
- Verified the native payout over every `u32` input (one difference), formula and benchmark scripts with `.tools/design-venv/bin/python`, and 235 local links/anchors in 21 changed Markdown files. Workflow output-directory safeguards pass; recorded Luna replay preserves all 10 outcomes. Fresh revisit replay matches all 18 cases, while four historical `shifts` counters differ; the tracked report was not changed.
- No pending documentation work. Next task is the [caller diagnostics experiment](ROADMAP.md#next-task--find-where-callers-become-unsupported). Resume with `compiler/README.md#local-checks`, then inspect `compiler/src/scalar.rs` before rebuilding the PR matrix.

## 2026-12-27 14:42 UTC · Complete · Documentation and recovery

- On main from `a1a506e`. Changes in `32bd8bb` and `6536319` introduced the recovery workflow, revised the README and separated working instructions, design topics, archived v5 and research results. The final update adds a setup link and closes this task. No application code changed.
- Checked 50 Markdown files and preserved all 19 v6 example blocks and external references. A fresh reader identified the active task and the next compiler experiment from a GitHub clone of `6536319`. Another correctly explained AI review, manual work and the Rust-only prototype.
- No pending documentation work. On “continue”, start the [caller diagnostics experiment](ROADMAP.md#next-task--find-where-callers-become-unsupported). Run the [driver checks](../compiler/README.md#local-checks) first. Inspect `compiler/src/scalar.rs` for lost failure reasons before rebuilding the PR matrix. The [baseline](../research/compiler/composition.json) is tracked. Local compiler facts are not included in a clone.
