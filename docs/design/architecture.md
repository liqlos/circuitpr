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
| Generator | Model → Rust types, interfaces, orchestration and adapters |
| Verification | Matched regions → obligation graph, formulas, proofs, boundaries and witnesses |
| CLI, server and UI | One report → local view, editing, CI artifact and interactive PR |

**Engine choice.** An existing solver such as Z3 can handle bit-vector queries. Check the translation of operations on small exhaustive domains and independent boundary examples. Introduce specialized methods for state, loops and protocols when a specific obligation requires them. A custom solver is justified when profiling and comparison identify an obstacle that a different representation or existing engine cannot remove.

`cargo test --workspace` and `cargo clippy --workspace -- -D warnings` should work on a clean Rust machine without manually installing a system solver. Full verification may need additional tools; report claims left open when they are unavailable. A CI job explicitly requiring verification cannot pass by skipping it.

<a id="section-9-2"></a>

## 9.2. Command interface

Use the [developer guide](../GUIDE.md) for available commands and their limits. The design needs ways to inspect a build, propose a model or patch, compare revisions and view verification results. These operations need not map one to one to CLI commands. Inspection and previews leave the working tree unchanged; applying a proposal should preserve existing edits and show the actual changes.

**CI.** Output is informational by default. Highlight new differences, lost guarantees, blocking assumptions or uncovered code in the summary. Each item has an action and source location. Reruns update the same report. Known remaining questions are available through links and in affected blocks. When interactive views are unavailable, provide a text report with stable source links and a reproduction command.

The team may explicitly require particular claims. Success requires confirming each within the requested scope. Distinguish refutation, incompleteness and tool failure. Compare against baseline requirements and show weakened observations, changed assumptions, removed obligations and excluded configurations. A weakened set cannot satisfy the previous requirements.

<a id="section-9-3"></a>

## 9.3. Budget and reuse

A possible strategy is to reproduce known differences and check changed assumptions, observations and bindings before spending time on difficult obligations. Shared dependencies and irreversible effects can help prioritize work. Full branch coverage does not establish that unexplored regions are safe.

Interactive and long-running checks can share results when the claim and its dependencies are unchanged. Report preparation time and unfinished work when a budget expires. The appropriate scheduling and resumption strategy depends on measured costs.

**The unit of reuse is a specific claim and its dependencies.** Relevant dependencies include the corresponding regions, conditions, observations, build and environment models, and checker versions. If a caller relies only on a callee contract, re-establishing that contract may allow the caller result to be retained. An inlined computation depends on the body.

The basis includes work on [caching in Boogie](https://doi.org/10.1007/978-3-319-21690-4_22) and [semantic impact analysis in SymDiff](https://arxiv.org/abs/1609.08734). Compare warm and clean runs on identical completed queries before relying on reuse. A result supplied by a PR is a hint until checked or matched to a trusted verification result.

<a id="section-9-4"></a>

## 9.4. Everyday team workflow

| Moment | Action and responsibility |
|---|---|
| Adoption | The author selects scope and checks proposed rules and bindings. If adopting the model, commit it with accepted links, shared settings and required build code. A rerun without edits changes no files |
| Local work | Write, build, test and debug Rust with ordinary tools, without a service or agent. Generated types and adapters are available as source with explicit Cargo dependencies. Avoid hidden generation on every build |
| Review | The author owns the proposed meaning of the change. The reviewer sees consequences and can respond in the usual PR. An optional suggestion may be declined with a reason. The obligation remains |
| New contributor | Ordinary project commands suffice after cloning. The latest schema is available on request. Version mismatches, missing tools and unsupported configurations appear alongside the relevant output |
| Disabling | In a separate copy, disable integration, remove the cache and make the next edit in ordinary Rust. Compare the build, tests, public types and observable behavior before that edit. Model text and team decisions remain readable in Git |

**Data.** Local analysis does not send code, comments or traces to an external model by default. Before connecting an agent, show which fragments will go to the selected provider. Isolate execution of foreign build scripts and PR replays from working data and external operations. In public reports use a minimal synthetic input with a rechecked difference. If one cannot be produced, keep data within its original access boundary and state what can be reproduced there.
