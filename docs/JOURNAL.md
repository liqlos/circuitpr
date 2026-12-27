# CircuitPR work journal

Newest checkpoint first. [Recovery instructions](../AGENTS.md) · [Project priorities](ROADMAP.md)

## 2026-12-27 14:42 UTC · Complete · Documentation and recovery

- On main from `a1a506e`. Changes in `32bd8bb` and `6536319` introduced the recovery workflow, revised the README and separated working instructions, design topics, archived v5 and research results. The final update adds a setup link and closes this task. No application code changed.
- Checked 50 Markdown files and preserved all 19 v6 example blocks and external references. A fresh reader identified the active task and the next compiler experiment from a GitHub clone of `6536319`. Another correctly explained AI review, manual work and the Rust-only prototype.
- No pending documentation work. On “continue”, start the [caller diagnostics experiment](ROADMAP.md#next-task--find-where-callers-become-unsupported). Run the [driver checks](../compiler/README.md#local-checks) first. Inspect `compiler/src/scalar.rs` for lost failure reasons before rebuilding the PR matrix. The [baseline](../research/compiler/composition.json) is tracked. Local compiler facts are not included in a clone.
