# CircuitPR v5 — Development through an executable schema

**Technical specification · Rust · Bidirectional editing and correspondence checking**

This historical design describes a development workflow in which an executable schema and Rust implementation can both be edited. A developer can generate code from a schema, optimize it manually, and continue through the schema. Existing projects can be imported from code. A verifier checks correspondence for the stated build and observations. Humans decide whether the behavior is appropriate.

The central acceptance criterion is a repeatable edit–verify cycle after real changes. A first generation, import, or diagram alone does not establish it. See [v6](../design/CircuitPR-v6.md) for the subsequent design and [the repository README](../../README.md) for the implemented prototype.

[Example](#example) · [Language](#language) · [Import](#lift) · [Synchronization](#sync) · [Proof](#proof) · [Loops](#loops) · [Effects](#effects) · [Review](#review) · [Implementation](#build) · [Acceptance](#acceptance) · [Experiments](#lab)

## What changes in v5

| Difficulty | Hypothesis to test |
|---|---|
| Human rules and program structure differ | Match regions by computation and effects, allowing many-to-many mappings |
| Regeneration loses manual optimizations | Patch the existing implementation locally and retain checkable hints |
| An unproved component blocks a system result | Separate observations and regions, prove independent parts, and expose remaining obligations |
| A correct abstraction may miss the actual external action | Check the chain from displayed rule to observable event |

The target includes multi-file Rust, manual optimization, state, dynamic dispatch, loops, recursion, asynchronous operations, queues, transactions, concurrency, and external services. Experiments must retain the target scenario and account for unresolved regions. Claims of proof apply to explicit models, builds, observations, and assumptions. Research motivates methods, while their combination remains a hypothesis until tested.

<a id="example"></a>

## 1. End-to-end example — changing a payout

A payout engine computes a fee and net payment, applies quotas, records a decision, and sends an instruction to a provider. A lost response may trigger a retry. Actions are audited.

All amounts below are minor currency units. The upper range includes the threshold and the fee never exceeds the amount.

| Input | Tariff | Fee | Net |
|---|---:|---|---|
| `amount < 5_000_000` | 15,000 | `min(amount, 15_000)` | `amount - fee` |
| `amount >= 5_000_000` | 10,000 | `min(amount, 10_000)` | `amount - fee` |

~~~rust
pub fn quote(amount: u32) -> (u32, u32) {
    let fee = if amount < 15_000 {
        amount
    } else if amount < 5_000_000 {
        15_000
    } else {
        10_000
    };
    (fee, amount - fee)
}
~~~

The implementation combines tariff selection and fee capping. A schema block does not need a separate Rust function.

1. Import the rule, match both outputs, and check the entire `u32` domain including zero and the maximum. A new project can start from the table.
2. Move the threshold into the lower range. The schema changes `>=` to `>`. This implementation needs `<` to become `<=`.
3. Before applying the patch, show the single differing input and both results. Verify the claim that only one input differs.
4. Refactor the tariff into a helper or process requests in pairs. Preserve rule IDs if correspondence is established and update code links.
5. Change the lower tariff to 16,000. If the first branch still uses 15,000, checked subtraction can panic for amounts 15,000–15,999. A candidate schema must expose this behavior.
6. Change confirmation to use one payout key while preserving in-flight operations from the previous version.

At a quota of 4,990,000, requests of 5,000,000 and 20,000 illustrate downstream impact. Before the threshold change the first consumes the entire quota. Afterwards it consumes 4,985,000, leaving 5,000 for the second request. The second decision changes even though its local fee rule does not.

<a id="language"></a>

## 2. Schema language

`circuit.json` holds editable, stable identifiers for types, rules, connections, state machines, effects, contracts, and entry points. Modules follow ownership boundaries and reference a single definition. Preserve manual names, grouping, and layout.

The system view shows components, state ownership, buses, services, and protocols. The rule view shows decisions, formulas, transitions, errors, retries, and effect ordering. The precise view shows typed operations, widths, rounding, input domains, outcomes, and implementation links. All views derive from the same model. Free text explains behavior and has no independent execution semantics.

~~~json
{
  "format": 5,
  "entry": "quote",
  "nodes": [
    {
      "id": "quote",
      "kind": "pure",
      "inputs": [{"id": "amount", "type": "u32", "unit": "minor"}],
      "bindings": [
        {"id": "upper", "op": "ge", "args": ["amount", {"u32": 5000000}]},
        {"id": "tariff", "op": "if", "args": ["upper", {"u32": 10000}, {"u32": 15000}]},
        {"id": "fee", "op": "min", "args": ["amount", "tariff"]},
        {"id": "net", "op": "sub_exact", "args": ["amount", "fee"]}
      ],
      "results": [{"ref": "fee"}, {"ref": "net"}]
    }
  ]
}
~~~

References resolve by ID. Result types are inferred and checked. `sub_exact` requires proof that `fee <= amount` at each reachable computation. Adding this as an unsupported input assumption would invalidate the check.

### Required semantics

| Construct | Explicit semantics and checks |
|---|---|
| Data | Width, sign, units, variants, records, collections, observable aliases, conversions and lifetimes |
| Expressions | Evaluation order, lazy branches, overflow, division, rounding, NaN, signed zero, saturation, wrapping, errors and panic |
| Decision table | Priority or disjoint rows, no-match behavior, overlap, gaps and unreachable rows |
| Composition | Typed ports, argument and result wiring, errors, call multiplicity and state |
| State | Initialization, ownership, transitions, invariants, crash persistence, sharing and migration |
| Collections and recursion | Ordering, filtering, grouping, accumulator, bounds, interruption, repetition and termination |
| Effects | Recipient, actual data, response, failure, cancellation, commit, retries and atomicity |

A conditional evaluates its selected branch only. Early return preserves effects already performed. Cycles require explicit feedback semantics. New operators need execution and analysis rules, a visual representation, and a distinguishing example. Where semantics are incomplete, retain the precise source computation in an expandable binding and analyze its inputs, outputs, and influence.

Validate the displayed rule against its model, including actual browser signs, arrows, row order, and code navigation. A rendering-only `>=` to `>` mutation must fail UI validation even if the formula comparison succeeds.

### Protocols

A transition specifies source state, event, guard, reads, updates, and outgoing actions. Distinguish atomic local writes from subsequent external effects. A payout records the decision, data, key, job, and pending state together. Before sending, persist the attempt and unknown-response state. Retry only under an adequate deduplication guarantee; otherwise reconcile without a new charge. Confirm matching data atomically and record an audit event. Duplicate confirmations do not create another event. Overlapping transitions require priority, an atomic guard, or explicitly permitted alternatives. Missing cases remain visible.

### Protocol transition example

| State and input | Guard | Durable update | Action |
|---|---|---|---|
| New, decision accepted | ID unused | Atomically store decision, payload, key, job and pending state | Make job available after commit |
| Pending, job claimed | Ownership confirmed | Store attempt and unknown-response state | Send stored payload with payout key |
| Unknown, timeout | Deduplication window covers delivery | Return to pending with unchanged key and payload | Retry through the same sender |
| Unknown, timeout | No retry guarantee | Mark reconciliation required | Query status without a new charge |
| Pending, unknown or reconciliation, confirmation | ID, key and payload match | Atomically record confirmation, close job and create audit record | Publish a stable event ID |
| Complete, duplicate confirmation | Same confirmation | No change | No new event |

Adding late responses requires checking overlap with retries already being sent. Specify priority, an atomic guard, or allowed alternatives. Contradictory responses remain open until defined.

<a id="lift"></a>

## 3. Importing existing projects

Separate execution recovery from finding a useful presentation. [CoCompiler](https://arxiv.org/pdf/2510.00210#page=9) reported sensitivity to renaming and declaration order and found that users considered generated diagrams harder than handwritten ones. The proposed approach builds actual execution first, then searches for verified, editable explanations.

1. Capture the build configuration, resolved types, calls, trait implementations, macros, active `cfg`, generated code, source positions, panic settings and target.
2. Extract typed control and data flow, memory operations, interruptions, calls and observable events. Evaluate [Charon](https://arxiv.org/abs/2410.18042) against direct MIR access. Use `syn` for source-level diagnostics.
3. Trace dependencies backwards from results, state changes, transactions and external interactions. Allow many-to-many mappings between rules and source regions.
4. Normalize only under justified conditions. Preserve reverse source links and verify the final candidate against the original execution model.
5. Prefer the accepted schema, then reversible patterns, expression synthesis, trace alignment and agent proposals. Use distinguishing inputs to compare candidates.
6. Account for every reachable computation and effect. Prove omitted branches unreachable or irrelevant, including panic and nontermination, or leave them open.

[LLMLift](https://arxiv.org/pdf/2406.03003#page=5) reported invented DSL functions. Give agents the actual typed operator catalog and valid references, and reject unknown operators with diagnostics.

### Different structures

[CSEC](https://cse.iitk.ac.in/users/isaha/Publications/Conferences/CDC13.pdf#page=4) used call-graph isomorphism and statically bounded loop expansion in its studied setting. Its reported timing applies to that setting. In [CSEC §V](https://cse.iitk.ac.in/users/isaha/Publications/Conferences/CDC13.pdf#page=7), component checks could admit a lower bound above the upper bound. Check whether such an input is reachable from the caller. Show a path from the entry if it is, or use a proved invariant if it is not. An assumption added solely to remove a counterexample does not close the claim. Use graph matches as a fast path. Otherwise compare regions with shared inputs and outputs, align processed data for loops and batches, and align causal events and commit points for asynchronous work.

<a id="sync"></a>

## 4. Preserving both sides after edits

Use a confirmed common Git version and current changes. Without a confirmed baseline, show initial mappings and unresolved differences. File timestamps cannot determine authority.

| Event | Behavior |
|---|---|
| New schema | Generate ABI, orchestrator and implementation; allow replacement and rechecking |
| Imported code | Keep code unchanged and propose a schema |
| Schema changed | Patch current code to implement the new meaning |
| Code changed | Check the old schema, update links if equivalent, otherwise propose a rule change for a decision |
| Both changed | Check the new pair, preserve compatible edits and surface local conflicts |
| Dependency or environment changed | Recheck affected claims even if source is unchanged |

For example, changing a threshold from `>= 5_000_000` to `> 5_000_000` in the schema and `>= 6_000_000` in code agrees at 5,000,000 but differs at 5,000,001. Compare both intentions.

### Local patches

Store stable mappings from rule and port IDs to source regions and roles. Resolve line numbers anew. Preserve lineage through splits and merges, and recheck mappings after renames. A mapping is a search hint.

Compute the semantic change, find the smallest write area and its larger verification dependency region, then try expression, block, or function edits. Check the candidate pair, unaffected contracts, manual optimizations and structural requirements. Explain any expansion of the write area. Before applying, confirm source fragments still match. Recompute on concurrent edits and avoid applying half a pair. Check unchanged bytes outside the write area. Performance constraints need separate observations.

[Retentive Lenses](https://arxiv.org/abs/2001.02031) addresses retention in bidirectional transformations. The small [Graph → Contract → Code experiment](https://arxiv.org/html/2612.01657v1) reported reference test outcomes in four of four local-patch cases and two of four regeneration cases. Rust results remain to be measured. Consider [triple graph grammars](https://arxiv.org/abs/2011.03357) if explicit links and three-way comparison fail on a reproducible class of conflicts.

### Patch procedure

1. Compute semantic changes by stable IDs. Distinguish presentation, implementation, interface and required constraints.
2. Find dependent regions and the smallest write set. Try replacing an expression, then a block or an extracted function. Trace macro-generated code to its origin.
3. Check the candidate on a working copy against the new schema and unaffected contracts. Explain any enlarged write set by its dependency.
4. Present the patch and behavior difference. Check source bytes before applying. Recompute after concurrent edits and never leave half of the pair updated.

Check bytes outside the write set for retention. For performance-sensitive changes, check allocations, calls and agreed measurements separately from return values. An equal result alone does not establish a performance contract.

### Repeat-edit laws and hints

A read/save round trip changes nothing. Schema → patch → import retains requested changes and a second sync is empty. Code → schema → sync retains a satisfying manual implementation. Splits and merges preserve mapping history. Independent edits survive together, and interrupted conflicts preserve both original sides.

[Crellvm](https://sf.snu.ac.kr/publications/crellvm.pdf) motivates producing checkable hints with generated code. Supply candidate correspondences, boundaries and invariants; verify each against actual Rust. Compare absent, correct and deliberately stale hints. A stale hint can cost time but must never produce a false proof. Try alternative implementation decompositions without discarding required behavior.

<a id="proof"></a>

## 5. What CircuitPR proves

The generator does not define schema meaning. Translate schema operations and the selected compiled implementation independently. A generator that changes `>=` to `>` must be detectable even if generated and checked source are identical. State the trust boundary, including translation, solver, external contracts and correspondence to real I/O. Native replay strengthens confidence in translation but does not establish it for every input. [Vélus](https://xavierleroy.org/publi/velus-pldi17.pdf) motivates a long-term verified translation core.

A claim specifies entry, build `B`, input and initial-state domain `D`, environment `E`, observations `O`, and relation. Exact correspondence requires equal sets of observable behaviors. Refinement requires implementation behaviors to be included in the schema's allowed behaviors. Structural constraints and changes between versions are separate claims. Include errors, state, effects, panic, cancellation, blocking and divergence where relevant. Progress needs explicit fairness and availability assumptions. A panic-to-error migration must specify the allowed outcome and effect prefix. Rust undefined behavior requires separate safety justification.

### Composition

Check nonempty domains and compatible assumptions. Prove callers establish callee preconditions. Preserve correlations between a result and all its consumers, and check argument wiring, error propagation, effects, ownership and ordering. For example, changing `net(amount, fee)` to `net(fee, fee)` breaks the payout despite correct components. Mutual recursion requires a common invariant with a base and valid induction rule. Account for all reachable outputs and effects. If a neighbor remains open, try proving an observation independent of it, comparing a larger region, or proving a sufficient contract.

[PROOF](https://arxiv.org/html/2609.06383v1) measures restoration using previously passing tests and notes coverage limitations. A queue or RPC link needs an explicit basis for its result. Record test evidence as test evidence.

### Caller reachability and correlations

A local component may accept values its caller never supplies. Prove its precondition at the call site or show a reachable path to a violating input. A component result consumed twice must denote the same value in both uses. Cyclic contracts require a base case and a valid induction rule, not circular promises. Compare a larger region if a sufficient local contract cannot be proved.

### Counterexamples and scope

For deterministic computations, search for an admissible input and related initial states where outcomes, values or observable state differ. Check translation completeness, definedness, reachability and termination separately. For nondeterministic inclusion, a history must have no matching allowed history under the same environment.

`UNSAT` closes only the stated obligation when the translation or abstraction justifies it. `SAT` requires a concrete input or history and reachability checking. Refine spurious abstract witnesses. `UNKNOWN`, tool failure and timeout retain the unresolved claim and cause. Minimize witnesses while preserving the cause. Replay external effects in isolation.

Rust checks must respect integer widths and [Cargo overflow settings](https://doc.rust-lang.org/cargo/reference/profiles.html#overflow-checks). Test `u32::MAX + 1` on dynamic inputs in builds with different overflow settings, and check that unselected branches are not evaluated. Ownership can simplify pure computations, as in [Aeneas](https://arxiv.org/abs/2206.07185), while [interior mutability](https://doc.rust-lang.org/reference/interior-mutability.html) permits changes through shared references. Model actual actions and aliases for `Cell`, `Mutex` and atomics. Low-level code needs memory, ABI, ownership and error contracts. Investigate [Gillian-Rust and Creusot](https://arxiv.org/abs/2403.15122) for unsafe fragments. Test changes in cfg, macros, trait selection, Drop and Future cancellation.

<a id="loops"></a>

## 6. Loops and large domains

[KestRel](https://arxiv.org/pdf/2404.08106#page=19) encountered skipped iterations, chunking and invariant synthesis difficulties. Align processed data and remaining obligations rather than iteration numbers. A pairwise loop must account for odd tails. Filtering needs consumed counts and accepted IDs; sorting needs multiplicity and equal-priority order; recursion needs pending continuations.

| Transformation | State to relate | Mutation to detect |
|---|---|---|
| While to fold | Consumed prefix, accumulator, remaining sequence | Increment index by two |
| Elementwise to pairs | Block contents, accumulator and unprocessed tail | Skip the odd final element |
| Filtering | Consumed count and accepted IDs | Skip an iteration with an effect or panic |
| Two passes to one | Logical intermediate sequence and effect timing | Move a write past an early return |
| Sort or deduplicate | Instance multiplicity, equal-priority order and window | Swap two equal-priority requests |
| Recursion to explicit stack | Pending continuations and partial results | Lose a continuation on error |

Propose a relation `R` from data flow and traces. Prove initialization, transition coverage, preservation, matching outputs and effects, and progress. Exact correspondence requires both directions. One-sided steps need a decreasing measure or another progress argument. Test boundaries and early exits.

Unsigned saturating addition is associative; replacing an inner operation with wrapping addition can break equivalence. Signed saturation is not generally associative. A counterexample to induction may be unreachable. Two counters starting at zero, one adding two and the other adding two on even values and one on odd values, need the invariant that their common value is even. [Kani loop contracts](https://model-checking.github.io/kani/reference/experimental/loop-contracts.html) are a candidate for checking supported invariants and measures.

If the whole domain cannot be proved, partition it into proved regions, refuted regions and an open remainder. Check coverage, disjointness and nonemptiness. For unknown external results, preserve correlations and test independence of the observation. A single witness refutes equality but does not characterize an interval.

Concolic search inverts conditions while retaining preceding constraints. Search within already visited paths for differing observations too. For sums of `x & 15`, wrapping `u8` and `u16` accumulators can follow identical branches yet return 14 and 270 on eighteen values of 15. Path signatures help schedule tests and do not prove equivalence. [PASDA](https://arxiv.org/abs/2311.08071) illustrates limitations of heuristic classification. Report coverage, signatures, exhaustive lengths and runs separately.

<a id="effects"></a>

## 7. State, external effects and concurrency

[ReFlex](https://arxiv.org/html/2612.17672) found discrepancies beyond the intended-message boundary in OpenRaft. Trace a payout from decision through outbox, worker, serialization, actual request, response and local commit. Record operation and attempt IDs, data, causal predecessors and irreversible points. Treat time, randomness, storage and service replies as explicit environment inputs. Include partial sends, cancellation, crashes and indirect paths.

A logical action journal must correspond to actual state changes and messages through independently extracted I/O observations. Its entries must form an allowed state-machine history, preserving causality, in-flight work, failures and multiplicity. This establishes code-to-schema refinement. Reverse inclusion and progress require separate proofs. Reordering effects requires proof that both orders remain enabled and preserve observations and continuations. A clock read and tariff read can differ across midnight.

### Double-charge experiment

Two workers each read a completion flag (`R`), conditionally call the provider (`G`), and conditionally write the flag (`W`). Decisions use each worker's own read. The provider atomically executes the first request for each key.

| Observation across 20 order-preserving schedules | Per-attempt key | Shared payout key |
|---|---:|---:|
| Two physical requests | 18 | 18 |
| Two charges | 18 | 0 |
| One charge | 2 | 20 |

A shared key prevents double charging in this model. It does not ensure one HTTP request. Counts are not probabilities. For the schedule `R1 R2 G1 G2 W1 W2`, both workers send before either records completion. The model assumes atomic provider deduplication, persistent keys and no failures. Check lost responses, restart, duplicate delivery, cancellation, actual serialized keys, provider retention and mismatched payloads. For migration preserve old keys, reconcile uncertain outcomes and prevent old workers from sending after reconciliation. For arbitrary attempts prove an invariant over operation ID and provider state. Establish independence across IDs or model shared quotas. Shared-memory verification must account for memory ordering; [RustMC](https://arxiv.org/abs/2502.06293) is a candidate. [Trace validation against TLA+](https://arxiv.org/abs/2404.16075) can check recorded histories while identifying inferred steps.

<a id="review"></a>

## 8. Editor and pull request review

Show components and links that explain the change, preserve layout, and expose additions, removals, splits, merges, moved rules and changed assumptions. Collapsed groups retain counts and types of hidden changes and open questions.

A schema diff can describe code behavior changes when both pairs have exact correspondence on common domains and observations. Under refinement, implementations may select different allowed providers while the schema remains unchanged. Compare implementations directly in that case.

In development, allow manual editing and agent proposals. Preview the schema, affected code, behavior examples and outstanding obligations before writing. Both paths use the same verification. In PR review, show what changed, where it is implemented, what was checked, and downstream impact. Selecting an element opens matched source fragments, including distributed calls and macros. Use `j/k` navigation and `Space` expansion. A replay shows both execution tracks, states, branch reasons and the first observable difference. Keep unmatched elements accessible.

Report claims individually. `PROVED` means the stated claim holds across its domain under recorded assumptions. `REFUTED` requires a justified witness. `OPEN` records the remainder and next obligation. `ERROR` indicates tool failure and `STALE` loss of applicability. Store scope, build, observations, assumptions, source links, method and evidence. A node can have a proved formula and an open provider contract simultaneously. For example, the request amount can be proved for all `u32` inputs while the one-request claim is refuted by the schedule above. A no-double-charge claim remains open without a provider retention guarantee. The bounded 20-schedule result is a separate claim with its own assumptions.

<a id="build"></a>

## 9. Implementation and operation

Use a Rust 2024 Cargo workspace for the core and CLI. Begin with modules, separating processes when compiler versions, external tools or execution isolation require it. The UI design uses TypeScript, React and Vite with orthogonal graph routing and saved layout. Long operations also work without a browser.

| Component | Input and output |
|---|---|
| Model and interpreter | Typed schema and environment → values, state and events |
| Rust extraction | Build context and source → execution model and source links |
| Matching and edits | Previous pair and changes → candidates, patch or conflict |
| Generator | Schema → Rust ABI, types, effect interfaces, orchestrator and adapters |
| Verification | Matched regions → obligations, formulas, proofs, bounds and witnesses |
| CLI, server and UI | Shared report → local review, editing and CI artifacts |

Start bit-vector queries with SMT-LIB and Z3. Test translations on small exhaustive domains and independent boundary cases. Add specialized methods for concrete missing state, loop and protocol obligations. Consider a custom solver only after profiling and comparison establish a need.

The target CLI separates lift, compile, sync, verify, diff, replay and UI. The original target interface included these examples.

~~~sh
circuit lift --entry payouts::run --out proposal.json
circuit compile --schema circuit.json --out generated/
circuit sync --base "$BASE" --from schema --preview
circuit sync --base "$BASE" --from code --preview
circuit sync --base "$BASE" --from both --preview
circuit sync --base "$BASE" --from both --apply
circuit verify --entry payouts::run --budget 3m --report report.json
circuit diff --base "$BASE" --head HEAD
circuit replay --report report.json --case "$CASE_ID"
circuit ui
~~~

These commands describe the historical target. Check the current README and CLI help for implemented options. Preview patches before applying them to unchanged inputs. CI explicitly selects required claims; distinguish refutation, incompleteness and tool errors. Changes to requirements, assumptions or observations must be visible in review.

### Budgets and reuse

Reproduce known differences first, then prioritize changed assumptions, irreversible effects, shared dependencies and tasks that close several obligations. Reserve time for unexplored regions. Interactive and long runs share a task graph. Show extraction time separately, retain completed results and resume applicable work.

Reuse a specific claim with its dependencies. Its applicability includes both sides' semantics, wiring, conditions, observations, build configuration, library and environment models, and translator versions. Recheck a changed callee's contract before retaining a caller proof that depends only on that contract. If the caller inlined the body, it depends on the body. [Boogie caching](https://doi.org/10.1007/978-3-319-21690-4_22) and [semantic impact analysis in SymDiff](https://arxiv.org/abs/1609.08734) motivate this approach. Compare warm and clean runs on completed claims. Conflicting results for the same claim require investigation. CI must recheck PR results or obtain them from trusted storage. Isolate builds and effect replay from production systems.

<a id="acceptance"></a>

## 10. Development and acceptance

Start with both the payout calculation and the harder retry protocol. Freeze independent project revisions, build commands, configurations and a held-out set of changes before tuning.

| Stage | End-to-end result | Reason to reconsider |
|---|---|---|
| 1. Executable schema | Generate and step through calculation and protocol; detect wrong comparison and actual key | Explanation needs hidden semantics |
| 2. Import and reverse edits | Import independently written Rust, edit, optimize manually and edit again | Rename breaks import or regeneration loses optimization |
| 3. Composition | Detect wrong wiring, retain proof after inlining, reproduce the second request's changed decision | Result depends on function names or loses dependencies |
| 4. Loops and state | Prove elementwise versus batched processing for arbitrary valid lengths; detect tail and ordering errors | Alignment only works one step at a time |
| 5. Protocol and effects | Check retries, restart, concurrent sends and actual serialization | Logging boundary hides a violation |
| 6. Repeated development | Replay changes and measure human effort against alternatives | Maintenance costs exceed benefits or reviewers miss important changes |

| Mutation | Expected result |
|---|---|
| Generator changes a comparison sign | Schema semantics disagree with code |
| UI changes the sign only | Display validation fails even if formulas match |
| Compatible arguments are swapped | Composition counterexample |
| Code switches between allowed providers | Direct implementation comparison exposes the selection |
| Dependency constant, build profile or Drop changes | Affected claim is rechecked |
| False precondition excludes all inputs | Empty domain or unmet caller obligation |
| Induction fails only on an unreachable state | Strengthen the invariant or retain an open question |
| Accumulator width changes within an already visited path | Search inside the path finds a difference |
| Equal-priority requests change order | Recipient IDs and execution order differ |
| Key changes after intent is logged | Actual request reveals a potential second charge |
| Solver stops | Unresolved claim retains the reason |

Each stage needs positive and negative cases. Keep general claims open when only weaker tests pass. Seed mutations in generators, UI, wiring, provider selection, dependencies, Drop, preconditions, invariants, accumulator widths, equal-priority ordering and serialized keys. Stop or replace the solver to test truthful open results.

Compare identical revisions, budgets, environments and input access. Separate development examples from held-out changes. Repeat generative runs and report variability. Include failed builds and failed formulations in denominators. Measure import stability, retained optimizations, unintended edits, proof coverage, witnesses, time and memory. For human studies compare Git diff, textual summaries and schema views on different comparable tasks. Include creation, editing and review. Measure correctness, false positives, missed defects, time and maintenance effort. [Change decomposition research](https://arxiv.org/abs/1805.10978) found fewer false reports among 28 participants without an observed increase in defects found. A shorter diff alone is insufficient.

Acceptance requires all six stages, repeatable editing of both sides on an independent project, and expected mutation results. An open required claim remains incomplete. Investigate false proofs and recheck dependent claims. Claim superiority only from comparisons.

<a id="lab"></a>

## Appendix — Checking the example

Three experiments informed v5. They checked expected results for a future implementation. They did not validate Rust import, generation, queue integration, review speed or complete CircuitPR proofs.

1. **Native Rust.** The original and `<= 5_000_000` versions were compiled with rustc 1.100.1, edition 2024, optimization and overflow checks. Both tuples were compared against their respective table formulas for all 4,294,967,296 `u32` values. They differed only at 5,000,000. The quota example changed the second decision.
2. **Formulas.** Manually written bit-vector formulas were checked with Z3 4.15.4. An unsatisfiable counterexample query establishes only the given formula. A single step does not prove an array traversal.
3. **Worker schedules.** All ways to choose three positions for the first worker among six steps were enumerated. The model assumes atomic provider deduplication, persistent keys and no failures.

### Bit-vector checks

~~~python
import z3 as z

x, a, b, c = z.BitVecs("x a b c", 32)
T = 5_000_000
low, high = z.BitVecVal(15_000, 32), z.BitVecVal(10_000, 32)

def cap(t):
    return z.If(z.ULE(x, t), x, t)

def add(p, q):
    return z.If(z.ULT(p + q, p), z.BitVecVal(2**32 - 1, 32), p + q)

def check(claim, expected=z.unsat):
    solver = z.Solver()
    solver.add(z.Not(claim))
    assert solver.check() == expected

old = cap(z.If(z.UGE(x, T), high, low))
new = cap(z.If(z.UGT(x, T), high, low))
fused = z.If(z.ULT(x, low), x, z.If(z.ULE(x, T), low, high))
check((old != new) == (x == T))
check(z.And(z.ULE(new, x), new == fused, x - new == x - fused))
check(z.Implies(x == T, x - new == new - new), z.sat)
check(add(add(a, b), c) == add(a, add(b, c)))
check(add(add(a, b), c) == add(a, b + c), z.sat)
step = z.If((b & 1) == 0, b + 2, b + 1)
check(z.Implies(a == b, a + 2 == step), z.sat)
check(z.Implies(z.And(a == b, (a & 1) == 0),
                z.And(a + 2 == step, ((a + 2) & 1) == 0)))
~~~

### Worker schedules

~~~python
from collections import Counter
from itertools import combinations

def run(first, shared):
    done = False
    enabled = [False, False]
    pc = [0, 0]
    requests = []
    for pos in range(6):
        w = 0 if pos in first else 1
        if pc[w] == 0:
            enabled[w] = not done
        elif pc[w] == 1 and enabled[w]:
            requests.append("payment" if shared else ("payment", w))
        elif pc[w] == 2 and enabled[w]:
            done = True
        pc[w] += 1
    return len(requests), len(set(requests))

def counts(shared):
    return Counter(run(s, shared) for s in combinations(range(6), 3))

assert counts(False) == {(2, 2): 18, (1, 1): 2}
assert counts(True) == {(2, 1): 18, (1, 1): 2}
~~~
