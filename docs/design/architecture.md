<a id="build"></a>

[Design proposal · v6](CircuitPR-v6.md) · [Working prototype](../GUIDE.md) · [Previous](review.md) · [Next](evaluation.md)

# 9. Implementation and operation

<a id="section-9-1"></a>

## 9.1. Architectural boundaries

The core and CLI use stable Rust, Edition 2024, and a Cargo workspace. Start with modules. Use a separate process where a special compiler version, external program, or execution isolation is needed. The interface uses TypeScript, React, and Vite, with orthogonal graph routing and persistent layout. Long-running operations also work without a browser.

| Component | Input → output |
|---|---|
| Model and interpreter | Typed schema and environment → computation, state, events |
| Rust extraction | Build context and actual files → execution model and source bindings |
| Matching and editing | Previous pair and changes → candidates, local patch, conflict |
| Generator | Schema → Rust ABI, data types, effect interfaces, orchestrator, bodies and adapters |
| Verification | Matched regions → obligation graph, formulas, proofs, boundaries and witnesses |
| CLI, server and UI | One report → local view, editing, CI artifact and interactive PR |

**Engine choice.** The first implementation uses SMT-LIB and an existing solver such as Z3 for bit-vector queries. Check the translation of operations on small exhaustive domains and independent boundary examples. Introduce specialized methods for state, loops and protocols when a specific obligation requires them. A custom solver is justified when profiling and comparison identify an obstacle that a different representation or existing engine cannot remove.

`cargo test --workspace` and `cargo clippy --workspace -- -D warnings` should work on a clean Rust machine without manually installing a system solver. Run full verification through a separate explicit task with pinned tool versions and reproducible installation. On machines without the required engine, show which claims remain open. The required CI integration task cannot pass by skipping verification. UI checks include `npm ci && npm run build` and browser user journeys.

<a id="section-9-2"></a>

## 9.2. Proposed command interface

For available commands, use the [developer guide](../GUIDE.md). The examples below describe a proposed CLI contract. Run them at the root of the project under review. Changes to existing files are initially available as a patch. Verification and viewing leave the project unchanged.

~~~sh
circuit inspect --entry payouts::run
circuit lift --entry payouts::run --out proposal.json
circuit compile --schema circuit.json --out generated/
circuit sync --base "$BASE" --from schema --preview
circuit sync --base "$BASE" --from code --preview
circuit sync --base "$BASE" --from both --preview --out "$PATCH"
circuit sync --apply "$PATCH"
circuit verify --entry payouts::run --budget 3m --report report.json
circuit verify --resume "$RUN_ID" --budget 40m --report continued.json
circuit export-kani --entry payouts::run --out verification/
circuit diff --base "$BASE" --head HEAD
circuit replay --report report.json --case "$CASE_ID"
circuit ui
~~~

These are separate operations. `BASE` identifies the common revision, `PATCH` the saved proposal, and `RUN_ID` and `CASE_ID` come from the report. `inspect` builds a temporary schema. `lift` saves a proposal, accepts multiple entry points and shows uncovered public paths. `compile` creates a new implementation. `sync` edits an existing one. The proposal contains exact changes and input versions. On `--apply`, show the proposed diff and apply the confirmed set from memory. Changed inputs require another review ([§4.2](editing.md#section-4-2)).

`diff` links verification of both pairs to the schema change. `verify` returns a report even when its budget expires. `--resume` allocates additional time to applicable tasks. `export-kani` writes harnesses, preconditions and supported loop contracts, listing omitted obligations ([§6](loops.md)). A successful export establishes file creation only.

**CI.** Output is informational by default. Highlight new differences, lost guarantees, blocking assumptions or uncovered code in the summary. Each item has an action and source location. Reruns update the same report. Known remaining questions are available through links and in affected blocks. When interactive views are unavailable, provide a text report with stable source links and a reproduction command.

The team may explicitly require particular claims. Success requires confirming each within the requested scope. Distinguish refutation, incompleteness and tool failure. Compare against baseline requirements and show weakened observations, changed assumptions, removed obligations and excluded configurations. A weakened set cannot satisfy the previous requirements.

<a id="section-9-3"></a>

## 9.3. Budget and reuse

First reproduce known differences and check changes to the model, observation points and bindings. Then allocate time among quick proofs, difference search, abstraction refinement and difficult obligations. Give higher priority to changed assumptions, irreversible effects, shared dependencies and tasks that resolve several questions. Reserve time for unexplored regions. Full branch coverage does not remove their priority.

Local, interactive and long-running checks use one task graph. Example budgets are 2 seconds, 30 seconds and 40 minutes. When time expires, the report may contain open tasks. Account for extraction costs and show preparation time separately. On interruption, retain completed results and remaining questions. On resumption, continue applicable tasks.

**The unit of reuse is a specific claim and its dependencies.** Its key includes the semantics of corresponding regions on both sides and their connections, conditions, observations, build configuration, library and environment models, and versions of translation rules and checkers. When a callee body changes, first reprove the contract actually used. If it remains the same and the caller relied only on that contract, the caller proof can be retained. When a body is inlined into a formula, the dependency is on the body itself.

The basis includes work on [caching in Boogie](https://doi.org/10.1007/978-3-319-21690-4_22) and [semantic impact analysis in SymDiff](https://arxiv.org/abs/1609.08734). Check the implementation by comparing warm and clean runs on identical completed queries. The examples found within a time budget may differ. Contradictory conclusions about the same claim require stopping publication of that result and retaining evidence for investigation.

Generate `Circuit.lock` automatically for reproducible environments. It contains tool versions, translation rules, profiles and selected dependency models. References to individual results and unfinished work belong in local `.circuit-cache/` or CI storage. Trusting a result submitted in a PR requires rechecking it or matching it to a verified CI result. Until then it is a hint.

<a id="section-9-4"></a>

## 9.4. Everyday team workflow

| Moment | Action and responsibility |
|---|---|
| Adoption | The author selects scope and checks proposed rules and bindings. Commit the model, accepted links, shared settings from [§2.1](language.md#section-2-1), environment versions and required build code. A rerun without edits changes no files |
| Local work | Write, build, test and debug Rust with ordinary tools, without a service or agent. Generated types and adapters are available as source with explicit Cargo dependencies. Avoid hidden generation on every build |
| Review | The author owns the proposed meaning of the change. The reviewer sees consequences and can respond in the usual PR. An optional suggestion may be declined with a reason. The obligation remains |
| New contributor | Ordinary project commands suffice after cloning. The latest schema is available on request. Version mismatches, missing tools and unsupported configurations appear alongside the relevant output |
| Disabling | In a separate copy, disable integration, remove the cache and make the next edit in ordinary Rust. Compare the build, tests, public types and observable behavior before that edit. Model text and team decisions remain readable in Git |

**Data.** Local analysis does not send code, comments or traces to an external model by default. Before connecting an agent, show which fragments will go to the selected provider. Isolate execution of foreign build scripts and PR replays from working data and external operations. In public reports use a minimal synthetic input with a rechecked difference. If one cannot be produced, keep data within its original access boundary and state what can be reproduced there.
