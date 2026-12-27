# CircuitPR v6 — development through executable specifications

**Design proposal for Rust · acceptance criteria**

This document describes the target system. See the [developer guide](../GUIDE.md) for implemented features and the [roadmap](../ROADMAP.md) for current limitations.

A developer can design a system in a diagram, generate working Rust, optimize it manually, and continue developing through the same diagram. An existing project can be approached from the code side by recovering and checking a diagram, then editing either side. In a pull request, people see changes to rules, state, relationships, and interactions with the outside world. Each can be opened in the implementation.

**People decide how the system should behave. The verifier establishes how far the implementation corresponds to the specification in this version.** An agent can propose diagrams, code, mappings, invariants, and fixes. Every proposal is checked on the same grounds as a manual edit.

~~~text
                       change assessed by a person
     Diagram S₀ ─────────────────────────────────────────────► Diagram S₁
        ↕ pair verification                                     ↕ pair verification
       Code C₀ ─────────────────────────────────────────────► Code C₁
                           implementation change
~~~

**The workflow.** On the payout diagram, click ≥ and see < in the source on the right. The branches are in reverse order. Change the boundary in the table and see which additional request passes the shared quota. Insert a custom withholding function into the connection. It has code and types but no formula yet. A colleague reviewing the PR sees which conclusion remains open and can open the function body in one click.

**Test the product idea.** Give someone an unfamiliar project. They should understand the effect of a PR, navigate from a rule to a source line, change behavior through the diagram, add a custom Rust block, and survive the next refactoring. Another developer should be able to check the same Git branch and continue from either side.

[Principles](#principles) · [Getting started](#entry) · [Example](#example) · [Manual block](#manual) · [Diagram ↔ code](#navigate) · [Editor](#editor) · [PR](#review) · [Experiments](#experiments)

[Language](#language) · [Import](#lift) · [Ambiguous edits](#ambiguity) · [Synchronization](#sync) · [Verification](#proof) · [Loops](#loops) · [Reducing enumeration](#classes) · [Effects](#effects) · [CLI and CI](#build) · [Acceptance](#acceptance) · [Checked examples](#lab)

<a id="principles"></a>

## Principles

| Principle | How to check it at work |
|---|---|
| 1. People decide meaning | The tool explains a difference with an example. A change in requirements is a separate action |
| 2. Diagram and code have equal standing | Start on either side, switch editing modes twice, and obtain an ordinary buildable Rust project |
| 3. Every claim can be checked | Navigate from a result to its condition, source at the right revision, assumptions, and reproduction |
| 4. First value before migration | Open one PR, answer a behavior question, and close it without writing repository files |
| 5. Choose the representation for the task | Formula, table, graph, state machine, trace, and source preserve the selected rule, input, and context |
| 6. Preserve manual work | Edit a neighboring rule and retain manual blocks, names, layout, and comments |
| 7. Show the limits of confidence | Without opening a panel, see what remains unknown and what the conclusion depends on |
| 8. Leaving the tool remains possible | Source, tests, build, and decision history remain available after disabling CircuitPR |
| 9. Count the whole team's work | Include import time, binding repair, and waiting alongside reviewer benefit |
| 10. Voluntary return is the main adoption signal | After the pilot, people can choose their usual process without consequences for their PR |

**Target scope.** New and existing multi-file systems, optimized code, dynamic dispatch, state, loops and recursion, concurrency, asynchronous protocols, queues, transactions, FFI, and interservice interaction. Incremental onboarding lowers entry cost. Unsupported areas remain part of the assessment, including their effect on conclusions.

The screens, commands, and criteria below are product requirements. Checks performed during preparation are in the [appendix](#lab). The main product hypotheses and conditions for revisiting them are in [§10.1](#experiments).

<a id="entry"></a>

## Three ways to start

**Open a PR.** The usual review interface offers one updated view of behavior changes. It includes a distinguishing example, source links, uncovered changes, and a detailed report. A browser suffices for an existing report. Comments remain in the PR discussion. The tool does not automatically post a warning on every line.

**Open an existing project.** Select a function in the IDE and choose Show in diagram, or run `circuit inspect --entry payouts::run`. Without a registered diagram, build a temporary model from the actual build. Show discovered connections and unknown areas first. Allow opening code, running an example, and comparing against the base. Only Accept into project creates a versioned specification and bindings for the selected area. Users can leave without migration. External dependencies and missing access are visible immediately.

**Create a system.** In an empty project, choose New rule, enter a signature and example, specify a formula or table, run the example, and connect ports. Each node can generate Rust, bind an existing symbol, or use a manually written body. Before implementation, show Model only. Simulation executes defined parts and stops when it needs an unknown result. Explicit scenario values are marked throughout the dependent trace. No placeholder implementation enters the build.

The experiences of [Infer](https://cacm.acm.org/research/scaling-static-analyses-at-facebook/), [Google](https://cacm.acm.org/research/lessons-from-building-static-analysis-tools-at-google/), and [model-driven engineering practice](https://research.monash.edu/en/publications/the-state-of-practice-in-model-driven-engineering/) motivate testing these entry points. They address feedback during review, unhelpful warnings, and models of critical system parts. CircuitPR's own usefulness still needs verification.

<a id="example"></a>

## 1. End-to-end scenario — changing the payout amount

The `payouts-engine` project accepts a batch of requests. For each request it computes a fee and payout, applies quotas, stores the decision, and sends an instruction to a provider. A lost response can lead to a retry. Operations are recorded in an audit log.

~~~text
Request ─► Payout calculation ─► Quotas and order ─► Decision ─► Send ─► Confirmation
                │                      │              │         │            │
           fee and net           balances and     DB and    provider    payment
                                  queue            outbox                 audit
~~~

### 1.1. What the diagram shows

The Payout calculation node opens a rule. All amounts are in minor units of one currency. The threshold belongs to the upper range. The fee cannot exceed the request amount.

| Input `amount: u32` | Tariff | Fee `fee` | Payout `net` |
|---|---:|---|---|
| `amount < 5_000_000` | 15 000 | `min(amount, 15_000)` | `amount − fee` |
| `amount ≥ 5_000_000` | 10 000 | `min(amount, 10_000)` | `amount − fee` |

**Without code.** Create `quote` with one input and two outputs in the same units. Enter the two table rows, name the tariff column, and reference it in `fee = min(amount, tariff)`. Enter `net = amount − fee` with exact subtraction. If both rows exclude 5 000 000, the editor shows the uncovered input between them. Clicking it puts that number into the trial run. The author decides where the boundary belongs.

Add a Quota node with 4 990 000 remaining. Connect `net` to the amount to deduct, update the balance on acceptance, and preserve it on rejection. Specify request order. Run the batch in §1.3 and see the balance after each step before connecting a database. Connecting `fee` in place of `net` type-checks. Comparing the connections leaves 4 980 000 instead of zero after the first request. The author chooses the port.

Choose Implement → Rust, select a module, and open the proposed files and exported signature. The unconnected sending step has a visible execution boundary. Build and check the calculation separately. Once a real adapter is connected, rerun the batch with a substituted external provider in a test environment and compare steps up to the actual request. Click the amount field to trace its origin.

One valid implementation combines tariff selection and fee capping. It need not retain a separate Rust function for each block.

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

### 1.2. One cycle in both directions

1. **Import.** Recover the rule from `quote`, match both outputs, and check all `u32` inputs including zero and the maximum. Show why subtraction is defined. For a new project, start with the table and generate equivalent code.
2. **Edit the diagram.** Move 5 000 000 into the lower range. In the diagram ≥ becomes >. In this implementation < must become <=. Replacing the same sign textually would produce the wrong patch.
3. **Check before patching.** The old implementation differs from the new diagram on exactly one input. Show the amount, both results, and the branch. The proposed code edit removes the difference and preserves the rest.
4. **Edit the code.** Extract a tariff function, rename variables, and process requests in pairs. Preserve rules and their IDs when correspondence is proven. Show new bindings, operation order, and costs when observable.
5. **Change from code.** Raise the lower tariff to 16 000. Propose a local rule change. If the first branch still uses 15 000, subtraction can panic on 15 000…15 999 with overflow checks enabled. Merely changing the tariff label would hide this. The candidate diagram must reflect behavior or show the discrepancy.
6. **Next diagram edit.** Move confirmation to a single payout key while preserving pending operations from the old version (§7.3). Navigate from the protocol step to the provider request and back without losing the optimization from step 4.

### 1.3. The PR after step 3

~~~text
Payout calculation → Upper tariff      amount ≥ 5 000 000 → amount > 5 000 000

Input              Fee before → after          Payout before → after
4 999 999           15 000 → 15 000              4 984 999 → 4 984 999
5 000 000           10 000 → 15 000              4 990 000 → 4 985 000
5 000 001           10 000 → 10 000              4 990 001 → 4 990 001

Changed local results      exactly one u32 input
Downstream impact          quota → decision → request amount → audit
~~~

This is a report mockup. The phrase exactly one requires a separate check of the difference set. Downstream impact requires its own witness.

**Batch-level witness.** The quota is 4 990 000. Accept requests in order when the remaining quota covers the full payout. The first amount is 5 000 000 and the second is 20 000. Before the edit, the first consumes the quota and the second is rejected. Afterward, 5 000 remains, enough for the second. Show both requests in the PR. Another recipient gets paid even though the rule for 20 000 did not change.

<a id="ambiguity"></a>

### 1.4. One implementation, two future edits

Return to the original `quote`, before the threshold edit. The lower tariff is 15 000. Without a previously approved diagram, two explanations are possible. Here `rate` is the selected tariff.

- **A.** `fee = min(amount, rate)`. There is no separate lower boundary.
- **B.** `fee = if amount < 15_000 then amount else rate`. The 15 000 boundary is independent of the tariff.

They agree over all `u32` inputs and can both be checked against the current code. They differ when a person lowers the tariff to 12 000. Both implementations still compute without overflow.

~~~text
Change lower tariff        15 000 → 12 000

Request amount 14 000        Fee       Payout
A  Cap tariff by amount      12 000      2 000
B  Keep separate boundary    14 000          0

Inputs 12 001…14 999 differ. Results agree outside that range.
[Link to tariff] [Keep separate boundary] [Custom rule] [Defer]
~~~

This is a **question about the new edit**. With A already accepted, changing the tariff is unambiguous. Show a choice when a concrete edit has a material unresolved ambiguity. Save the answer in the expression or parameter binding. Defer leaves the project unchanged and allows other work.

**Test.** Import the original function without a hint about `min`. Obtain both alternatives, select each in separate runs, and check 12 000, 12 001, 14 000, 14 999, and 15 000. Reopen and change the tariff to 11 000. The saved binding should work without another question. At 16 000, B requires separate handling of the overflow from §1.2. The [appendix](#lab) contains the full calculation for the first edit.

<a id="language"></a>

## 2. Specification language

### 2.1. What the project stores

`circuit.json` is a versioned editable project model with stable IDs. Large projects are divided into modules along ownership boundaries. Each module has one definition, referenced by the others. The model stores types, rules, links, state machines, observable effects, contracts, and entry points. Manually assigned names, groups, and placement survive updates.

The model has three views.

| View | What users can see and edit |
|---|---|
| System | Component boundaries, state owners, buses, external services, protocols, and permitted exchange directions |
| Rule | Decision tables, formulas, transitions, error handling, retries, ordering, and effect conditions |
| Precise semantics | Typed operations, widths, rounding, input domain, evaluation order, permitted outcomes, and implementation links |

These are projections of the same data. Editing a table changes its model node and rebuilds all views. Free text explains behavior. Editing an explanation alone does not change execution.

Formulas, tables, and state diagrams edit operations with stable IDs. Textual changes appear in the graph and vice versa. Transformations require preserved meaning. A sequence with an early exit and a database write cannot silently become a pure table. Show the action call and link to its state machine. Conditions, actions, and explanatory comments are visually distinct.

Project structure and author-pinned groups are shared. Zoom, selection, automatic layout, and open panels remain local. Changing views, zooming, and navigating create no Git diff. Shared placement is saved only when explicitly pinned.

### 2.2. Serialization example

A standalone model of the original calculation from §1. The order of `results` matches positions in the returned tuple. Views reference one definition of the threshold and tariffs.

~~~json
{
  "format": 6,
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

References within a node resolve by ID. `bindings` define computations whose result types are inferred and checked. Here amount literals inherit the compared quantity's unit and `upper` is a `bool`. `sub_exact` requires proof that `fee ≤ amount` in every reachable computation. Adding that condition to the input merely to pass verification is invalid.

### 2.3. Required semantics

| Construct | Explicit semantics | Editing checks |
|---|---|---|
| Data | Width, sign, units, variants, records, collections, reference identity when aliases are observable | Type, unit, and lifetime compatibility, with visible conversions and precision losses |
| Expression | Evaluation order, lazy branches, overflow, division, rounding, NaN and signed zero where applicable | Distinct operations for saturation, wrapping, errors, and panic. Reordering division and multiplication requires checking |
| Decision table | First matching row with explicit priority or mutually exclusive rows. Explicit no-match semantics | Check overlaps, gaps, and unreachable rows. Prove completeness for declared complete tables |
| Composition | Typed ports, argument and result passing, error handling, call multiplicity, and state used | Show undeclared inputs, lost results, and broken dependencies on the relevant connection |
| State | Initialization, ownership, transitions, invariants, persistence after failure, and sharing policy | Check initial states, each transition, and migration of existing state |
| Collections and recursion | Order, filtering, grouping, accumulator, boundaries, interruption, reprocessing, and termination | Check correspondence of data, steps, remainder, exit, and progress separately |
| Effect | Recipient, data, response, failure, cancellation, commit, permitted retries, and atomicity | Bind the logical operation to the point where its action becomes observable |

A conditional evaluates only the selected branch. Early exit preserves effects already performed. A dependency cycle requires explicit feedback semantics, such as initialized state or a queue with delivery rules.

Language constructs expand into typed expressions and transitions. A new operator needs execution semantics, an analysis method, a human representation, and an example distinguishing it from a nearby incorrect implementation. While formal semantics are incomplete, preserve the exact source computation in an expandable binding and continue analyzing inputs, outputs, and influence. It remains in scope.

**Check interface meaning.** For each changed operator, reconstruct the checkable form from the visible rule data and compare it with the original node. In the browser check actual symbols, arrow direction, row order, and navigation to code. A rendering-only mutation from ≥ to > must fail the interface check even if the pair proof succeeds.

### 2.4. Authoring a protocol

Rules over time require transitions with a source state, event, condition, data reads, update, and outgoing actions. Separate a local atomic write from subsequent external effects. This table describes part of the single-payout protocol in §7.3.

| State and input | Condition | Durable change | Action |
|---|---|---|---|
| New, decision accepted | ID unused | In one transaction record the decision, payout data, key, job, and Pending send state | Job becomes available to workers after commit |
| Pending send, job taken | State and right to attempt checked atomically | Increment attempt, save Response unknown and key expiry | Send immutable data with the same key under §7.4 conditions |
| Response unknown, timeout | Guarantee covers all still possible deliveries and the next attempt | Return to Pending send with the same key | Retry through the same path |
| Response unknown, timeout | No retry guarantee | Move to Reconciliation required | Query operation status without a new debit |
| Pending send, response, or reconciliation, confirmation arrives | ID, key, and data match, confirmation not committed | Atomically mark Completed, close job, and write an outbox event with a stable ID | A separate sender reads the committed event |
| Completed, duplicate confirmation | Same confirmation | Create no new record. Preserve existing delivery status | Delivery continues independently |
| Event pending delivery | Broker acknowledgment absent | Retain until acknowledgment, then mark delivered | Publish with the same ID, including after restart |

The editor can add handling for a late response. Show overlapping transitions and which worker might already be sending a retry. Competing transitions require priority, an atomic condition, or explicitly permitted alternative outcomes. Missing cases, including contradictory responses, remain visible until behavior is defined. An absent row does not silently ignore an event.

<a id="manual"></a>

### 2.5. Insert custom Rust into the diagram

**Example.** Apply withholding from an external library between payout calculation and quota checking. The team wants to write the adapter itself. The withholding formula is still unknown. This is a valid element at any project stage.

~~~text
Calculation.net ──▶ [ { } Withholding · MANUAL · ! No rule ] ──▶ Quota.requested
                         │
                src/partner.rs → adjust
                u32 input · u32 output · library call
                Types checked. Withholding formula unknown.
                Quota, payout, and audit depend on the result.
                [Open code] [Show impact] [Define rule]
~~~

1. On the connection choose + → Insert block → Custom Rust. With the keyboard, select an output, invoke the same action through command search, and select an input. A block can also be created in empty space. While the change is a draft, the active connection remains intact.
2. Choose Bind function or Write here. Find the symbol by module and signature, open its body, and check it in the current build. Alternatively, obtain an editable signature from the ports, select a file, and write the body in the embedded editor or IDE. An empty body remains incomplete. An existing IDE function is never copied.
3. Specify names, input and output meaning, units, errors, permitted effects, and state access. Record unknowns explicitly. An absent declaration does not prove absence of effects. For a `Result`, propose a separate error route and show the unconnected port until a choice is made.
4. Show old and new connections, call site, code changes, and affected conclusions. Check the build, types, available structural requirements, and specified properties. Allow saving working code without a formula with the gap marked. Cancel creates no files. Confirmation writes the selected patch under §4.2.
5. Retain a Manual indicator and code icon. A separate amber dashed border and text explain what is unknown. A confirmed difference uses red and an error symbol. Collapsed groups show counts of manual blocks and open questions. All distinctions are available without color, hover, or a mouse.

**Storage model.** This fragment has no behavior definition. The implementation references an existing module. `unknown` means effects have not been established. Latest verification results do not belong in this record.

~~~json
{
  "id": "partner_adjustment",
  "kind": "component",
  "inputs": [{"id": "net", "type": "u32", "unit": "minor"}],
  "outputs": [{"id": "adjusted", "type": "u32", "unit": "minor"}],
  "implementation": {"mode": "manual", "symbol": "payouts::partner::adjust"},
  "behavior": null,
  "effects": "unknown"
}
~~~

**Three independent questions**

| Question | Answer and consequence |
|---|---|
| Who edits the body? | `manual` protects it from regeneration. `generated` permits updates through a displayed patch. Detect manual edits to a generated body before overwriting it |
| What does the diagram describe? | An interface, partial contract, or full behavior. A signature alone cannot establish a result |
| What was checked? | Separate conclusions under §8, such as a proven range and an unchecked absence of writes. Authorship does not determine the answer |

If `adjust` is unknown, the original fee formula may remain checked. The actual payout and decisions depending on it remain open without independent proof. With unknown effects, also consider shared memory, failure, and other external paths. Do not treat an unknown call as a pure function. Show impact explains each affected link and the first boundary at which a conclusion becomes independent again.

**Bring a block under specification.** Define rule opens manual authoring or recovery from code. Checking removes only the gap it establishes. Manual ownership remains. Permission to generate a body changes through a separate action with a preview. Returning to manual ownership preserves the rule. Review approval does not turn an observation into proof.

**Acceptance.** Insert a block, open it from a collapsed group, edit a neighboring rule, and import again. The body must remain byte-identical. A signature change shows affected calls and offers an adapter or manual edit. Define and prove the rule, then break the implementation. Switching ownership must not remove the difference. Removing a rule shows the lost guarantee relative to the base and retains access to the previous version's difference.

<a id="lift"></a>

## 3. Recovering a specification from an existing project

### 3.1. Separate behavior recovery from finding a useful representation

In [CoCompiler, §4.2 and §5](https://arxiv.org/pdf/2510.00210#page=9), renaming a variable or reordering function declarations could break lifting. Users found generated diagrams harder than handwritten ones. Producing a polished model immediately can lose details, while displaying every machine operation overloads the reader.

**v6 hypothesis.** First represent actual execution. Then search for several explanations of the computation, check each against the original semantics, and choose the one most stable under editing. Expanding a rule down to its implementation must remain possible.

1. **Capture the actual configuration.** For each target build obtain resolved types, calls, trait implementations, expanded macros, active `cfg`, generated code, and source locations. Bind them to Cargo package, target, profile, panic and overflow settings. Account separately for dynamic dispatch, callbacks, and entry points from other processes.
2. **Build the execution model.** Obtain data and control flow, memory reads and writes, interruption points, calls, and observable events from the compiler's typed representation. Retain links to source syntax for local edits. Evaluate [Charon](https://arxiv.org/abs/2410.18042) on real packages first. Check what information is lost in MIR conversion and where direct MIR access is needed. Use `syn` for text and early diagnostics.
3. **Find stable boundaries.** Start from outputs, state changes, transactions, and interactions. Trace dependencies backward. A rule-to-code mapping can have multiple regions on each side. One function may implement several rules, and one action may span tasks and processes.
4. **Normalize with justification.** Resolve names and scopes, normalize temporary values, comparisons, and pure expressions. Reordering actions, removing checks, changing arithmetic, and combining operations require their own applicability conditions. Preserve reverse source mappings and check the final candidate against the original execution model.
5. **Propose structure.** Start with the accepted diagram, then try reversible patterns, expression synthesis, trace alignment, and agent proposals. Find a distinguishing input when candidates differ now. When they agree, examine future edits under §3.3.
6. **Check completeness.** For each entry point, match computations and transitions affecting observations. An omitted branch needs proof of unreachability or irrelevance, including panic and nontermination. Otherwise it remains a visible verification task.

In [LLMLift, §3.2](https://arxiv.org/pdf/2406.03003#page=5), direct translation led the model to invent nonexistent DSL functions. A CircuitPR agent receives the real typed operation catalog, local context, and valid references. It returns a checkable model edit or mapping hypothesis. An unknown operator produces a type diagnostic. Empty stubs are disallowed.

### 3.2. When structures differ substantially

[CSEC, §§III–V](https://cse.iitk.ac.in/users/isaha/Publications/Conferences/CDC13.pdf#page=4) used call graph isomorphism for matching. A pair in a Toyota module with 24 functions took under 20 ms. Statically bounded loops were unrolled. That timing applies to the specific experiment.

Matching graphs accelerate search. When they differ:

- For an extracted or inlined function, expand the local region to common inputs and outputs and compare it as a whole, as with `quote` in §1.
- For fused loops, filters, and batches, seek intermediate points where processed data and accumulated results correspond (§6).
- For asynchronous operations, match causally related events and commit points (§7). Several physical steps may implement one logical action.
- If local correspondence fails, expand to the nearest common boundary. Retain the result for that region if confirmed. Inner nodes do not inherit its status without separate checks.

**Control case.** Two implementations return the same number, one using a common tariff calculation and the other duplicating it. Both can prove the result claim. The requirement that all payouts use the common component is checked separately against structure and actual calls. Distinguish logical dependencies from promises about physical routing.

### 3.3. Find ambiguous edits and choose a useful abstraction

**Separate observed behavior from assumed parameter relationships.** In §1.4 two literals of 15 000 can be independent parameters or two uses of one parameter. On import, collect candidates from data flow, named constants, repeated conditions, tests, and history. Record the source of each proposed link. Equal literals or names alone do not justify linking them. An explicit diagram link already records a decision.

**Checking a proposed edit**

1. Check each candidate against the current implementation. Separate matching, refuted, and unchecked alternatives.
2. Apply the same proposed edit `δ` to suitable candidates. During import, probe nearby values, boundaries, units, order, rounding, retry counts, and expiry. These probes leave the project unchanged.
3. Seek a permitted input or history where `Obs(A after δ) ≠ Obs(B after δ)`. Account separately for applicability, errors, effects, and structural requirements. If a difference exists, show a short example and alternative patches. For three or more candidates, choose examples that separate the remaining alternatives and group identical answers.
4. Ask for a choice only when the concrete edit has a material ambiguity. Without sufficient grounds, avoid the disputed replacement. On timeout, show the assumed links and allow explicit rules or manual Rust edits. Do not claim exhaustive search when only known candidates were examined.
5. Store the decision in the model, such as a reference to a parameter in place of a second literal. Future edits use it. Renaming a variable does not invalidate it. If its supporting branch or contract changes, show the concrete difference again.

**Quality of explanation.** Compare several valid representations of a region. Exclude candidates that lose effects or violate accepted boundaries. Prefer preserved manual links and a smaller scope for typical edits. On history available before the revision, measure how many rules must be read and edited, how many unrelated nodes change, and where users need source. Compare a single opaque block with a full operation tree. Compactness has no benefit if people cannot explain behavior or make the next edit.

<a id="sync"></a>

## 4. Keeping both sides aligned after edits

### 4.1. What counts as the original requirement

For an existing project use the agreed pair from a common Git version and current changes. Without a common verified state, show the initial mapping and unresolved differences. File modification times cannot silently designate a source of truth.

| Event | CircuitPR behavior |
|---|---|
| Diagram created | Generate ABI, orchestrator, and implementation. A person or agent may replace the implementation and check the pair |
| Code imported | Leave code unchanged. Create a candidate diagram and refine it with counterexamples |
| Only diagram changed | Apply its meaning to current code. Correct the proposed code patch when they differ |
| Only code changed | Check the previous diagram first. If behavior is preserved, update links. Otherwise show the difference and propose a diagram edit. Retain the approved rule until a direction is chosen |
| Both changed | Check the new pair first. Preserve compatible changes on both sides. For independent edits, build a joint candidate and check it against **both** intentions. Show local conflicts when incompatible |
| Dependency, profile, or environment changed | Recalculate affected claims even with unchanged source. Show the new context in the PR |

Example conflict. The base threshold is ≥ 5 000 000. The diagram changes it to > 5 000 000 while code changes it to ≥ 6 000 000. Both edits agree at 5 000 000 and differ at 5 000 001. Checking only the previous counterexample would miss the conflict. Show both versions and the distinguishing input. Offer resolutions without rewriting the stated rule during proof search.

**Resolution in the interface.** Open a conflict from the rule row. Show the common base, both edits, and the chosen result with the 5 000 001 example. Each conflicting fragment offers Keep rule, Accept code behavior, Edit, and Defer. Independent edits remain in the candidate under any choice. A mismatch in the original pair is a separate fact. Unresolved conflicts can be saved as a draft without changing the working pair.

**No conflict.** One branch changes the rule's sign and another extracts the tariff function. Match conditions through data again, apply the edit inside the extracted function, check calls, and retain the extraction. If two functions fit equally well, show both and their callers. Offer a distinguishing example when one exists. Identical behavior with different ownership requires an explicit choice of edit location.

### 4.2. Patch the current implementation

**Survive code movement and splitting.** Store stable bindings in Git alongside the model. Each records sets of rule and port IDs, implementation locations, and roles such as calculation, read, send, or confirmation. Identify a location by module, program item, and an anchor within it. Recompute line numbers. Preserve predecessor IDs across splits and merges. Recheck mappings after renaming. A binding suggests where to look and establishes no proof by itself.

When both sides change, compare structure and contracts against the common base too. Even if diagram and code produce the same new fee, duplicating a formula may violate the requirement that payouts use a shared calculation. Show loss of an explicit requirement as a conflict and avoid automatic merging.

[Retentive Lenses](https://arxiv.org/abs/2001.02031) explains why ordinary bidirectional laws do not suffice to preserve untouched parts after editing. In [Graph → Contract → Code, §§6–9](https://arxiv.org/html/2612.01657v1), local patches reproduced reference test outcomes in four of four cases, full regeneration in two. This is a small experiment. Its advantage on Rust remains to be tested.

**Patch algorithm**

1. Compute changes by stable IDs and operation meaning. Distinguish representation, implementation, interface, and required constraints.
2. Find dependencies and the smallest write region, often smaller than the recheck region. Start with replacing an expression, then try rewriting a block, extracting a function, or changing node composition. Trace macros back to their generation site.
3. Check the patch in a working copy. Match new code and diagram, preserving unaffected contracts, manual optimizations, and structural requirements. Explain which dependency required a larger write region.
4. Show a unified diff of diagram, bindings, code, and behavioral changes. Separate existing user edits from the proposal. For partial selection, rebuild a consistent set including dependencies and recheck that exact set.
5. Apply only the reviewed set. In the IDE compare affected buffer versions, including unsaved text, and disk files. A standalone CLI sees only disk and makes that boundary explicit. If versions changed, preserve working files and show an updated preview. Agent regeneration cannot replace the reviewed patch.
6. Prepare reversible changes before writing. A failure between writes or restart must allow finishing or undoing this operation. If another edit followed, recover through comparison with the base. Never reset the working directory. Do not create a commit without a user command.

Check untouched portions by original bytes outside declared fragments. For a performance-sensitive changed function, separately check allocation, call, and agreed measurement constraints. Equal return values do not establish these.

### 4.3. Laws of repeated editing

| Test | Observable result |
|---|---|
| Read and save unchanged | No source, ID, or manual layout changes |
| Diagram → code patch → import | Accepted diagram retains all requested changes. The next synchronization is empty |
| Code → diagram → update existing code | Manual implementation remains when it satisfies requirements |
| Split or merge blocks | PR shows correspondence history and transferred links. Ambiguous matches appear as a choice |
| Independent edits on both sides | Both survive. Dependencies and combined effects are rechecked |
| Conflict or interruption | Original versions of both sides remain recoverable without losing manual work |
| Generator update reformats a module | Unaffected code stays unchanged, formatting changes can be reviewed separately |
| A manual block moves and a new symbol takes its old name | Do not silently transfer body protection, conclusions, or comments |
| User edits the same file in the IDE after preview | Show the stale patch, preserve new content, and recalculate the affected part |

For complex simultaneous edits, [triple graph grammar model synchronization](https://arxiv.org/abs/2011.03357) offers a reference. First test whether explicit links and three-way comparison suffice. Introduce a more complex mechanism when it resolves a reproducible class of conflicts.

### 4.4. Generate code that helps the next cycle

When generating code, the generator already knows facts that are difficult to recover later. For example, `amount < 15_000` implements fee capping, or one loop iteration corresponds to two requests. Pass these as candidate mappings, boundaries, and invariants to the verifier. Check each candidate against the resulting Rust. For existing projects, §3's analyzer recovers such hypotheses.

This follows [Crellvm](https://sf.snu.ac.kr/publications/crellvm.pdf), where an optimizer supplied proofs for an independent checker. Start with checkable hints. Test the same inputs without hints, with correct hints, and with deliberately stale hints. Measure time and solved tasks. A stale hint may slow search but must never prove incorrect code.

When generated code is hard to check, allow an agent to propose another decomposition while preserving the original diagram, required constraints, and manual edits. If checking still fails, show the precise obstacle, such as the need to establish that an error in the second pass does not change the order of messages already sent. Never simplify the task by removing a branch, effect, or input class.

<a id="proof"></a>

## 5. What CircuitPR proves

### 5.1. Independent paths to verification

~~~text
Diagram → rule and transition semantics ─┐
                                       ├─► check → result and witness
Code    → semantics of chosen build ──┘                   │
                                                          ▼
Diagram → interpreter ────────────────┐               replay on
                                      ├──────────► both sides
Code    → compiled implementation ───┘
~~~

The generator does not define model semantics. An erroneous ≥ → > generation must be detected even if generated and checked Rust are byte-identical. Translate the diagram into logic using its operations' semantics. Obtain the implementation from an independent analysis of the selected build. Formula types and the solver may be shared. Do not use one translation to compute both sides of the disputed operation.

The trust boundary includes operator semantics, links between the model and actual source and I/O, program extraction, translation to formulas, the solver or proof checker, and external contracts. Reports state where checking ends, such as MIR from a specific build. Agreement with a compiled binary on examples increases confidence in translation and does not prove it. The long-term goal for a stable language core is verified semantics preservation, following [Vélus](https://xavierleroy.org/publi/velus-pldi17.pdf).

### 5.2. A behavioral claim

Each check specifies an entry point, build `B`, input and initial-state domain `D`, permitted environment `E`, observations `O`, and the required relation. `Beh(P, x, e, O)` is the set of observable behaviors of program or specification `P` for situation `x` under environment behavior `e`. In interactive systems the environment answers requests according to common rules and history. Different requests need not receive the same response.

- **Exact correspondence** means implementation and specification behavior sets are equal for all permitted `x` and `e`. For deterministic computations, equality of the sole outcome suffices. This is the primary import query.
- **Implementation refinement** means every observable code behavior is allowed by the specification, `Beh(C) ⊆ Beh(S)`. This is useful when the specification allows multiple executions. Reverse inclusion is a separate question with its own result.
- **Structural requirement** covers required boundaries, dependencies, absence of bypasses, and specific ownership or routing properties. Check these independently of result equality.
- **Change across versions** is a separate query about when behavior changes and which observations are affected. For pure functions, seek `Obs(S₀,x) ≠ Obs(S₁,x)` on the common domain and show added and removed inputs separately. For protocols compare permitted histories in both directions. Such differences can be the purpose of a PR.

Observations include return values, errors, visible state changes, committed effects, and execution outcome. Account for panic, cancellation, blocking, and divergence where possible. For long-running systems check admissibility of finite prefixes and progress separately, stating assumptions about scheduling and environment availability. Absence of prefix errors does not establish progress.

If a new version should replace panic with a typed error, specify an explicit migration relation with permitted outcomes and effect prefixes, for example panic before sending → `Err(Overflow)` without sending. Arbitrary behavior on previously failing inputs is disallowed. Rust undefined behavior needs a separate safety argument. It cannot be treated as a convenient equal outcome.

### 5.3. Checking connections and composing the result

In [PROOF, §4.2 and Limitations](https://arxiv.org/html/2609.06383v1), retention of previously passing tests measures recovery quality. The authors note dependence on coverage. Their static call graph experiment covers individual repositories. In v6 every link, including a queue or RPC, needs an explicit basis for its conclusion. If only tests ran, record that fact.

1. Check that the claimed domain is nonempty and assumptions are compatible. For internal nodes prove that the caller establishes the required conditions. Mark unreachable nodes separately. For external conditions distinguish proven facts, contractual commitments, and assumptions. A conditional theorem does not establish a claim about the running system until its condition is established.
2. Check correspondence of nodes or matched regions. Substitute outputs while preserving dependencies, state, and argument relationships. Do not independently choose different values for the same result consumed twice.
3. Check the entire orchestrator, including port and result matching, errors, effects, ownership, and order. Changing `net(amount, fee) → net(fee, fee)` leaves both blocks correct and breaks the payout.
4. For mutual recursion and cyclic contract dependencies prove a common invariant with a base case and a valid induction rule. Two claims cannot be accepted merely because they cite each other.
5. Check that all reachable effects and outputs are accounted for. When a neighboring region remains unproved, try proving independence of the particular observation, checking a larger region, or justifying a sufficient contract. Show remaining dependencies explicitly.

In [CSEC, §V](https://cse.iitk.ac.in/users/isaha/Publications/Conferences/CDC13.pdf#page=7), component checking included inputs where a lower bound exceeded an upper bound. In CircuitPR check caller reachability for such an input. If reachable, show a path from the entry. Otherwise use a proven invariant. An assumption introduced solely to eliminate a counterexample does not close the check.

### 5.4. From formula to reproducible difference

For a deterministic pure region, the violation query has the form

~~~text
permitted input ∧ related initial states ∧ semantics of both sides
                ∧ (different outcome ∨ different value ∨ different observable state)
~~~

Definedness, reachability, completeness of translation, and termination are checked separately. For nondeterministic systems, comparing two arbitrary runs is unsound. Refuting inclusion requires a permitted history on one side with no corresponding permitted history on the other under the same conditions.

| Local result | Action |
|---|---|
| `UNSAT` | Establish that translation is exact or abstraction preserves all possible violations. Close only this obligation |
| `SAT` | Extract input, initial state, environment responses, and event order. Check reachability and replay. For an abstract state, seek a concrete prefix |
| Spurious abstract witness | Refine domain, invariant, or data relation and retry. Do not present an invented defect |
| `UNKNOWN`, tool error, or timeout | Preserve the precise reason, solved parts, and remaining claim. Try another method within budget |

Minimize an input while rechecking the same difference. Retain the original witness if reduction changes the cause. Call a witness minimal only when minimality has been established. Replay external effects in an isolated environment with recorded responses, without making actual payouts.

**When automation stops.** Return a short task for the next step, such as whether returning from a cancellation handler can perform a send. First refine the call site, reachability conditions, and effect model. Then offer to open the dependency, specify a checkable contract, run another method, or leave the question open. A condition entered by a person becomes a separate obligation. Show budget spent and the remainder of the original task. Do not require the author to write a solver-language invariant immediately.

### 5.5. Rust semantics

- **Arithmetic.** Model bit operations at their actual width. For ordinary `+` account for the [Cargo profile](https://doc.rust-lang.org/cargo/reference/profiles.html#overflow-checks). Test `u32::MAX + 1` on a dynamic input in builds with different overflow checks. Ensure unselected branches are not incorrectly evaluated.
- **Memory.** Use ownership information to simplify pure calculations. [Aeneas](https://arxiv.org/abs/2206.07185) demonstrates this approach. A `&Bus` can change through [interior mutability](https://doc.rust-lang.org/reference/interior-mutability.html). Model actual operations and aliases for `Cell`, `Mutex`, and atomics.
- **Low-level regions.** Specify memory, representation, ABI, ownership, modifications, and errors. Match the contract against both sides of the call. For `unsafe`, investigate combining checkers as in [Gillian-Rust and Creusot](https://arxiv.org/abs/2403.15122). Proving buffer safety still leaves call behavior to check.
- **Build.** Test `cfg` changes, name shadowing, macros with added effects, different trait implementations, hidden `Drop` calls, and `Future` cancellation. Check each differing configuration or prove the differences irrelevant to the particular claim.

<a id="loops"></a>

## 6. Loops, large input spaces, and open regions

### 6.1. Align work already performed

In [KestRel, §§5.3–5.4](https://arxiv.org/pdf/2404.08106#page=19), difficult examples included skipped iterations and loop unrolling into blocks. They required synthesizing new conditions. Finding an invariant was difficult even after alignment.

**v6 hypothesis.** Align by data already processed and obligations still pending. One side can advance several steps while the other takes one. Matching iteration numbers is a simple special case.

| Transformation | State relation | How to break an incorrect proof |
|---|---|---|
| `while` → `fold` | Read prefix, result, remaining sequence | Advance index by 2 with the same body |
| Elementwise → pairs or blocks | Block contents, accumulator after the block, unprocessed tail | Skip the last element of an odd-length input |
| Filter → skipped iterations | Number of consumed elements and accepted ID sequence | Remove an iteration with an effect or panic |
| Two passes → one | Intermediate sequence as a logical value, dependencies, effect timing | Move a write past a possible early exit |
| Sorting or deduplication | Matching instances, multiplicities, order of equal priorities, window boundary | Swap two requests of equal priority |
| Recursion → explicit stack | Pending continuations and partial results | Lose a continuation on error |

Choose alignment points from data flow and several traces. Propose a relation `R` between states. Prove initial correspondence, coverage of permitted transitions, preservation of `R`, agreement of outputs and effects, and absence of infinite internal waiting when progress is required. For exact correspondence check both directions. Steps taken by only one side require a decreasing measure or another progress argument. Early exits and block tails belong in the proof.

**Example.** Let `⊕` be saturating `u32` addition. For a pair of elements check `(a ⊕ b) ⊕ c = a ⊕ (b ⊕ c)`. Then show both loops consume corresponding elements once, agree on empty input and tail, and terminate. Replacing the inner `⊕` with wrapping addition gives different results for `a = 0, b = u32::MAX, c = 1`. The law does not extend to signed saturation. For `i8`, the triple `127, 1, −1` gives 126 and 127.

**An invariant counterexample may be unreachable.** Two `u32` counters start at zero. One always adds 2 modulo the word size, the other adds 2 on even states and 1 on odd states. Equality alone fails at `(1,1)`. Strengthening it to `a = b ∧ a mod 2 = 0` proves the step. Do not present `(1,1)` as a real execution difference.

On failure, try another grouping of steps, refine the invariant using the spurious witness, and use library operation contracts. These transformations occur in the proof model without editing source. [Kani](https://model-checking.github.io/kani/reference/experimental/loop-contracts.html) independently checks some invariants and decreases measures. Check support for the specific loop and modified memory in the installed version. Exporting a `loop_invariant` attribute alone proves nothing.

### 6.2. Reduce uncertainty while preserving the original question

If the entire domain `D` cannot be proved in one query, retain a partition by meaningful conditions. Each part has its own result. Separate a final partial block, requests after timeout, or values where precision can be lost. Check coverage of `D`, disjointness, and nonemptiness of the listed parts for a valid partition. Avoid duplicating proofs for shared dependencies.

~~~text
D = proven regions ∪ regions with proven differences ∪ remainder
~~~

For a deterministic pair one reproduced difference refutes general equality but characterizes only one point. For a nondeterministic pair use the incompatible-history requirement from §5.4. To claim a difference over an interval, prove it throughout the interval and check both boundaries.

If an external call's result is unknown on the remaining branch, consider all permitted values while preserving dependencies, and try to prove independence of the observation. If dependencies matter, identify the required property of the call and pass a separate task to its implementation or caller.

**Payout example.** The payout amount is determined before provider selection. Even with an unknown send result, the amount formula can be proved if sending cannot affect its calculation. The claim that a second attempt cannot debit again requires the provider contract and proof that the key survives retries. Both tasks remain in the report.

### 6.3. Searching for differences complements proof

Concolic search inverts a condition while retaining earlier constraints. Use coverage of both versions, pairs of transitions, boundary values, state history, and differences in intermediate computations. After visiting every branch, continue seeking values that differ in result. Within a known path, directly solve for the same path conditions and different observations.

For `sum(x & 15)` in wrapping `u8` and `u16` accumulators, both cast to `u16` on output, eighteen ones produce 18 in both. Eighteen values of 15 produce 14 and 270. Length and branch directions match. Grouping repetitions as 0/1/2/many helps prioritize tests. It does not establish equivalence within a group.

[PASDA](https://arxiv.org/abs/2311.08071) uses heuristic classification for unresolved parts. It made mistakes on control pairs. In v6 heuristics select the next experiment. Report branch statistics, number of distinct signatures, length exhaustively checked, and number of runs separately. The set of discovered signatures has no known denominator until completeness is proved.

<a id="classes"></a>

### 6.4. Checking an entire input class

**For `quote`, first solve over the whole `u32` domain.** The width of `x` is fixed and its value free. If the difference boundary is unknown, ask the solver for any `x` with different tuples. Here it returns 5 000 000. Exclude that point and query again. `unsat` establishes that there are no other differences in the formulas. For a large domain seek a general condition without enumerating points.

If the hypothesis is that the versions differ exactly at `x = 5 000 000`, check it with one counterexample query. With `unsat` and a correct translation it holds for all inputs. Exhaustive enumeration in the [appendix](#lab) independently checks this example in native Rust. Routine PR checks do not require it.

If a single query is too expensive or an explanation is needed, partition the domain. The following combines boundaries of both implementations before and after the §1.2 edit. Quota and other requests remain outside this observation.

| Amount `x`, inclusive | `(fee, net)` before | `(fee, net)` after | Input count |
|---|---|---|---:|
| 0…14 999 | `(x, 0)` | `(x, 0)` | 15 000 |
| 15 000…4 999 999 | `(15 000, x − 15 000)` | same | 4 985 000 |
| 5 000 000 | `(10 000, 4 990 000)` | `(15 000, 4 985 000)` | 1 |
| 5 000 001…4 294 967 295 | `(10 000, x − 10 000)` | same | 4 289 967 295 |

In the first row the fee varies with each input. The answer to the equality question remains constant. For the second row, substitution and defined subtraction over the interval suffice. The singleton needs exact evaluation. Total: 4 294 967 296. Four arbitrary runs do not justify the table.

**When one representative suffices.** Fix the predicate `P`, such as equality of all observable results for a deterministic pair. For class `K` and representative `r ∈ K`, require `∀x ∈ K. P(x) = P(r)`. Symmetry or preservation of relevant features can establish it. Often proving `P` directly over the class is cheaper. Identical branch coverage is a useful search group. Overflow, rounding, or different quota state can change results within it.

**Algorithm for specification/code pairs and revision comparison**

1. Fix the domain and observations under §5.2. Remove inputs and computations only after proving they cannot influence the result, including failures and termination. For one payout, provider data may be irrelevant. For a second request, the balance after the first and ordering matter.
2. Try the general formula first. If necessary split on conditions from **both** sides, possible overflow points, and relations among inputs and state. Extract reachable combinations as needed instead of taking the Cartesian product of all intervals. For quota, the useful boundary is `net ≤ remaining`, which moves with the second parameter.
3. For candidate `K`, establish reachability. Check `D ∧ K ∧ ¬P`. If unsatisfiable, equality holds in `K`. If there is a witness, replay it. To mark the whole class as different, separately establish unsatisfiability of `D ∧ K ∧ P`. Split mixed regions or leave the remainder open when time runs out.
4. Check unsatisfiability of `D ∧ ¬(K₁ ∨ … ∨ Kₙ)` and disjointness of summed parts. A change in boundary, type, or observation requires revisiting these grounds. If classes grow rapidly, merge regions with the same proven continuation or use the invariant in §6.1. Failed partitioning does not reduce the original task.
5. Show the region formula, input count when known, and a concrete example. 12 001…14 999 with an example at 14 000 is more useful than 2 999 rows. On Check more, suggest an unexplored region or another kind of error first.

In [Partition-Based Regression Verification, fig. 2 and definition 1](https://mboehme.github.io/paper/ICSE13.pdf#page=2), tests at −1 and 1 cover all paths of both versions but miss another difference at 0. For protocols the domain includes history and environment. For nondeterminism use the relation between sets in §5.2. Comparing two random outcomes is unsuitable.

### 6.5. Avoid reanalyzing the entire project for every edit

**Retain common computation.** If the quota rule is unchanged and depends only on amount and balance, represent it by a single unexpanded function `Q(net, remaining)`. Equal arguments produce equal results. This can close unchanged regions immediately. At 5 000 000 amounts differ, so common `Q` alone does not establish equality. Expand the `net ≤ remaining` condition and balance update. Recover the second-request example from §1.3.

**Check for missing inputs.** If `Q` also reads a daily limit from the database, two calls with the same net and balance can differ. Include state versions, possible errors, read ordering, and effects in the relation, or abandon the reduction. Matching text or names is insufficient. For a changed body, prove the required contract under §9.3.

**Refine at the difference.** Suppose abstract `Q` rejected a request whose amount exactly matched the remaining quota. Check whether this combination can occur in actual code. If `≤` rules out rejection, add precisely that constraint and retry. Until concretization is justified, present the example as a question. If refinement fails to converge, retain the unchecked region and cost.

This combines [ARDiff, §§1–2](https://people.ece.ubc.ca/mjulia/publications/ARDiff_2020.pdf) on shared descriptions of unchanged code with [CEGAR, pp. 1–3](https://web.stanford.edu/class/cs357/cegar.pdf) on refinement from spurious counterexamples. To prove absence of differences, the abstraction must include every concrete violation. Bounded loop unwinding retains its bound.

<a id="effects"></a>

## 7. State, external effects and concurrency

### 7.1. Where to observe an action

In [ReFlex, §§4.5 and 5.3](https://arxiv.org/html/2612.17672), the initial OpenRaft check constructed messages from the engine's intent to send. The actual message was assembled later. Moving the verification boundary exposed a mix of entries from an old term and the commit position of a new one. In another case, actual calling code violated the assumption that persistence always preceded sending.

**CircuitPR rule.** Show the chain from decision to observable event for every external operation. For a payment this is `decision → outbox write → worker read → serialization → actual request → response or lost response → local commit`. A proof about the intent stops at an unverified data transformation.

An action has operation and attempt IDs, resource, actual data, causal predecessors, result and, where known, a point of irreversibility. Time, randomness, database state and service responses are explicit environment inputs. Account for errors, cancellation, partial sends and crash recovery. During import, look for bypasses of declared ports, including indirect calls and background tasks. A port binding must not replace the original call with a convenient stub.

For generation, use typed interfaces and pass access capabilities only to nodes that need them. A token provides a design constraint. Check the actual build separately for other access paths.

### 7.2. When one schema step spans several actions

Connect the implementation to the automaton through a logical action log used in the proof. For each region prove two things.

1. The log reflects actual state changes and messages. Extract verification data independently from the real I/O path.
2. The entries can be assembled into a permitted automaton history, preserving observable dependencies, unfinished operations, failures and commit order. Count every observable action with its correct multiplicity.

These obligations establish the direction from code to an allowed schema history. If the schema allows two outcomes and code implements only one, this direction may hold. Exact correspondence requires reverse inclusion, and progress requires a separate proof under §5.2.

The approach builds on ReFlex. Automatically recovering such links remains a research task. Start with operation keys and data sources, then check grouping rules inferred from successful and failed traces as general claims.

Preserve effect order by default. To reduce permutations, prove that each action preserves the other's availability in the permitted state, both orders lead to related states and produce the same observations, including responses, errors and available continuations. Reordering `ClockRead` and `DbRead(tariff)` at midnight needs separate justification. The name `Read` supplies none.

### 7.3. Double-charge experiment

Check the same operation at three levels: the automaton, concurrent implementation and actual provider boundary in a controlled environment. Define initial state, transitions and failure rules for the automaton, for example.

~~~text
New → Pending send → Response unknown
                       ├─ confirmation         → Completed
                       ├─ permanent rejection  → Rejected
                       ├─ safe to retry        → Pending send with same key
                       └─ outcome unavailable  → Reconciliation required
~~~

A lost response after a charge leaves the local system unaware of the outcome. After restart, reconcile the record against the same payment ID, amount, currency and recipient. Check key lifetime and uniqueness scope, handling of conflicting data, key persistence after a crash and provider reconciliation after expiry. Preventing duplicate charges and guaranteeing completion require different proofs.

**Migration between versions.** Before the update, a worker sent a request with an attempt key and crashed. Simply assigning a new payment key risks another charge. In the §1 scenario, retain old keys, reconcile outcomes with the provider and retry only when safe. Otherwise enter an explicit reconciliation state. Check crashes during migration, repeated migration and simultaneous old and new workers. If an old worker can send after reconciliation, the protocol must exclude the race or explicitly require stopping old senders.

**Minimal distinguishing example.** Two workers each perform three atomic steps. `R` reads the completion flag, `G` conditionally contacts the provider and `W` conditionally writes the flag. Each worker bases `G/W` on its own `R`. In order `R₁ R₂ G₁ G₂ W₁ W₂`, both send a request. The provider atomically executes the first request for each unseen key.

| Observation over 20 orders preserving each worker's steps | Attempt key | Shared payment key |
|---|---:|---:|
| Two physical requests | 18 | 18 |
| Two charges | 18 | 0 |
| One charge | 2 | 20 |

Changing the key eliminates duplicate charges **in this model**. If the schema promises exactly one HTTP request, it still differs from the implementation. Do not change the observation during the proof. The number of schedules is no estimate of probability.

**Removing repeated orders.** Here two cases suffice. If one worker completes `W` before the other's `R`, the second does not send. There are two such orders. In all remaining orders both read the original flag and both send. Accounting for sender identity leaves four request sequences, `1`, `2`, `1→2`, `2→1`. Swapping worker IDs preserves the rules and both counters. If only request and charge counts are observed, representatives `1` and `1→2` suffice. The appendix checks this grouping against all 20 orders.

For the general case use partial order reduction (POR). When selecting adjacent independent steps, check the conditions in §7.2. Explore alternative orders of dependent steps and provide a representative of each relevant class. [Chalupa et al., pp. 2–3](https://arxiv.org/pdf/1610.01188#page=2) also describe grouping by the write observed by each read under sequential consistency. External charges and their order must appear in our model if observable. Identical local database reads do not guarantee this.

**Checking the reduction.** Give one worker the old key algorithm or include sender ID in the report. Renaming workers is no longer justified without a new proof. If time, failure or infinite waiting matters, reestablish preservation of deadlines and progress. Grouping completed traces in the appendix checks the choice of classes. To accelerate search, prune equivalent continuations during exploration and compare with exhaustive search on small finite models.

**Extensions of the same experiment**

- Insert a crash after charging and before the local write, deliver an event twice, cancel a task at `await`, and separate provider acknowledgment from queue acknowledgment. Check recovery, key persistence and audit behavior.
- Corrupt the key after the application records its intent. Check the data actually sent. Separately model a provider that forgets keys.
- For shared-memory tasks, check the memory model, atomic ordering and synchronization. For distributed actions, check delivery, persistence and failure models. Simple interleavings do not cover weak memory. [RustMC](https://arxiv.org/abs/2502.06293) is a candidate for relevant Rust fragments.
- Move from bounded search to a proof for arbitrary attempts using an invariant over operation ID and stored provider state. Prove independence across IDs or account for shared limits. If progress depends on service availability, state the required fairness condition.

Check real execution records for a consistent model history. If events are missing, identify the steps reconstructed. As [Validating Traces of Distributed Programs Against TLA+ Specifications](https://arxiv.org/abs/2404.16075) shows, checking a finite observation has value of its own. Failure may indicate a code, schema or instrumentation error. Successful replay does not prove all executions.

### 7.4. Check gaps between actions

**Designer rule.** Separate database commit, send, external acceptance and acknowledgment receipt in the automaton. Between distinct atomicity boundaries the editor offers “Insert failure”. Show surviving data, in-flight operations and the first permitted step after restart. If two actions are declared atomic, identify what enforces that in the implementation.

| Where to stop | Risk | Required response |
|---|---|---|
| After committing “Completed”, before publishing audit | A repeated acknowledgment creates nothing and the event is lost | Create the outbox record in the same transaction. After restart the sender finds it without a new acknowledgment |
| Broker accepted the message, delivery marker lost | Publication repeats | Reuse the event ID. For one consumer result, verify atomic deduplication with the state change. Count transmissions separately |
| First worker stopped after authorization, second acquired the job | Old worker wakes and sends a forbidden request | Reject stale attempts at operation acceptance or establish sufficient idempotency for both deliveries. A local recheck before networking leaves a gap |
| Retry queued before protection expires, delivered afterward | The same key may cause a second charge | Check when the provider starts the clock, maximum delivery delay and clock skew. Without a guarantee, reconcile. Avoid blind retries |
| Old request remains in flight after reconciliation finds nothing | Both delayed and new operations may execute | Tie reconciliation to cancellation of the old attempt or a provider guarantee. Otherwise the outcome remains unknown |

**Who continues after failure.** Stopping at “Reconciliation required” may preserve safety. It does not prove completion. Show how to obtain a confirmed outcome, who owns the next action and when processing can continue. For each row run a protected version and one with the protection removed. Do not contact real providers in tests.

<a id="review"></a>

## 8. Editor, debugging and review

### 8.1. What the user sees first

The task determines the view. A PR opens a list of behavioral changes alongside the normal diff. An IDE opens the selected fragment and nearby links. A new project opens an editable schema. A failed check opens the first difference with its input and both traces. The second panel can be pinned, resized and closed without losing position.

~~~text
PR · payment calculation change                  Base … → revision …
Rules 1     Implementation 2     Manual 1     Outside schema 1     Open 1

01   Upper tariff      ≥ 5 000 000 → > 5 000 000
     At 5 000 000 the payment fell by 5 000.
     In a batch of two requests the second now fits the quota.
     [Show batch] [Open code] [Schema] [Evidence]

02   Batch calculation      Loop → pair processing
     Result and order match. Execution time was not checked.

03   Send           { } Manual · retry key
     Needs review   Provider protection period is unknown.
     [Show condition] [Insert failure] [Code]

Outside schema    Build configuration changed. Impact unknown.
[All files]  [Only new since my review]  [Open in IDE]
~~~

The mockup groups several changes. Counts refer to categories that may overlap. Every Git diff fragment must link to a rule, an implementation change or an explicit outside-schema remainder. Include configuration, global data, dependencies, macros and deleted files. The remainder stays visible in the summary even with filters. Marking a neighboring block reviewed cannot hide it.

**When a schema diff describes a code diff.** Transfer behavioral conclusions from schemas to implementations only with exact correspondence for both pairs on a common domain and comparable observations. If both schema versions allow providers A and B, code may change from A to B while the schema stays unchanged. Both implementations satisfy refinement. Compare `C₀` and `C₁` directly as well and show the choices or unresolved portion. An empty schema diff cannot establish unchanged behavior.

<a id="navigate"></a>

### 8.2. Clicking the schema and navigating back

~~~text
Schema · new version                 │ Implementation · PR source · Before / After / Diff
Payments › Calculation › Upper tier  │ src/quote.rs · quote
                                     │
 Upper at amount > 5 000 000         ◀┼── − } else if amount < 5_000_000 {
 10 000, otherwise 15 000            │   + } else if amount <= 5_000_000 {
                                     │         15_000
 Input 5 000 000                     │     } else {
 Condition false → lower tariff     │         10_000
                                     │     };
 [Why different signs?]             │ [Full file] [In IDE] [Comment]
~~~

The click explains that Rust first checks the lower range. At 5 000 000, `<=` is true and the upper branch does not run. Changing the input highlights both branches and the result. With only static bindings, highlight source locations. A “taken” label requires a specific execution.

| Action | Opens | When ambiguous |
|---|---|---|
| Click block body or press `Enter` | Actual implementation at the selected revision, with matching lines highlighted. PRs offer Before, After and diff | List locations with roles and files. If no body exists, show “Model only” and ways to add one |
| Click a condition, cell or constant | Definition and uses. In §1 show why schema `≥` corresponds to the opposite Rust branch `<` | For macros show invocation and expansion, indicating where edits are allowed |
| Click a wire or port | Trace the value from source to consumer through transformations, branches and process boundaries. Replay shows values from that run | Show the last established point and how to find the next region |
| Select Rust in IDE or diff → “Show on schema” | Focus the rule and all uses, retaining the selected comparison side | Offer extraction, manual binding or leaving it outside the schema |
| `Space` on a node or “Compare” | Actual Rust, reference generation if available, source rule, invariant, events and checker query | Clearly label missing material. A synthesized example is never working code |
| “Open in IDE”, then “Back” | Navigate to file and line range. Return with prior zoom, focus, filter and input | If the local revision differs, open historical content read-only and offer comparison with the working copy |

Clicking the body opens code, a separate arrow expands the group. Dragging a port connects it, dragging a header moves the block. Keep these actions distinct. Zoom preserves the selected point. Large graphs need symbol, rule and effect search, a path from entry and “Return to change”.

<a id="editor"></a>

### 8.3. Editing without requiring a mouse

**Repeatable sequence.** Select → draft → check local constraints → example difference → patch → apply → recheck. Initial highlighting and typing do not wait for builds, network or solver. Immediately mark old results after an edit. Editing can continue while a new check runs.

| Operation | Behavior |
|---|---|
| Edit a formula or table | Edit cells with the keyboard, paste rows and change priority. Highlight overlap and the first input where order matters. Switch between text and table before applying without writing to disk |
| Add a node to a wire | Choose a formula, subgraph, automaton, external port or [custom implementation](#manual). Show the old connection replaced by two new ones. Check type, unit, ownership, error returns and effect order |
| Reconnect an input | Drag the wire end or choose “Connect to…” from a list. Explain incompatibility using both types. Offer explicit conversion as a separate change. For same-type ports show an example of changed output |
| Delete a block or link | List consumers that lose an input, error handling or effect. Offer reconnection or retain a draft gap. Preserve linked source by default |
| Split or merge | Show old and new ports, state, comments, manual bodies and IDs. Choose screen grouping separately from implementation changes. Keep ambiguous correspondence visible |
| Set a constraint | Select the point of application, such as `max_retries = 5`. Clarify whether the initial request and attempts after restart count. For “no allocations in the loop”, show covered calls and test measurements separately |
| Ask an agent | `v` or “Propose change” accepts text, and shows transcribed text first if voice is available. Before generating code, show a translucent schema proposal with added and removed links, values and assumptions. Then offer patch review. All actions work without an LLM |
| Edit code in IDE | While Rust fails to build, retain the last matched schema with a version label and highlight the unconfirmed region. Once the build succeeds, recalculate affected links while preserving author edits |
| Undo or redo | Undo whole draft operations, including group moves and bulk pastes. After writing, offer a reverse patch accounting for later edits under §4.2 |

`j/k` navigates changes, `Esc` closes the current panel and returns focus. Letter shortcuts are disabled in text fields. All actions have named commands, tab navigation and a screen-reader-friendly node list. Visible labels and marker shapes supplement color. Reading a risk must not require targeting a thin line or holding a key.

### 8.4. Schema stability and teamwork

- **Location.** Re-layout affects only the changed area. Moving pinned blocks requires a separate decision. When one function appears in multiple places, label references and list uses to distinguish them from two implementations. [CG-Diff, §V-G](https://arxiv.org/html/2609.32057v1) observed this risk.
- **Size.** Show the source, changed rule, dependent observations and open boundaries first. A collapsed branch reports hidden changes and risks. Clicking “7 more dependencies” shows each with its reason for inclusion. “Whole system” preserves the path. An interrupted analysis shows where it stopped. “Changes only” retains necessary intermediate links.
- **Discussion.** Bind a comment to a base and revision, node, port or operation ID and, if needed, trace step. Links open that context. After a push show changes since the last review. Transfer discussions automatically only for unambiguous links, retaining the original. Deleted rules remain available in the old version.
- **Agreement.** “Reviewed”, “Accept patch”, “Approve rule change” and “Proved” have different consequences. A manual team decision on an open question retains a visible reason for the risk. A rerun preserves comments without duplication.

### 8.5. What a result means

| Result | When allowed |
|---|---|
| `PROVED` | The stated claim is proved across the entire specified domain, with method and assumptions |
| `REFUTED` | A justified refutation exists. Include replay or a checkable witness and its scope for a concrete difference |
| `OPEN` | A portion remains unresolved. State why, what was checked and the next required query |

Store the subject, mode, domain, build, observations, assumptions and their origins, source link, method and evidence with each result. `ERROR` means tool execution failed, and `STALE` means the result no longer applies. Neither permits displaying the previous result as current.

**Two different claims on one screen**

~~~text
Payment retry · manual implementation

Needs review       At most one charge in production
                   Provider key lifetime is unconfirmed.
                   Check provider agreement and maximum delivery delay.

Established        In the failure-free model with permanent key and atomic
                   deduplication, one charge in all 20 orders (§7.3).
Refuted            “At most one request” in the same model
                   R₁ R₂ G₁ G₂ W₁ W₂ → two requests.
~~~

Show conclusion, limitation and reason together, including collapsed views, CLI and PR. If space is limited, retain the open question and shorten secondary details. For a proved conditional theorem with an unknown assumption, the unconditional requirement remains `OPEN`. A missing rule means “No specification”. Behavior correspondence cannot be claimed then. An empty set of required checks has its own CI diagnostic.

A fixed difference triggers rechecking. An old counterexample that no longer triggers establishes only that fact. Show changed boundaries or removed obligations in the baseline comparison. A general “verified” label cannot follow from successful task counts or manual approval.

### 8.6. Live verification and replay

1. Select one conclusion, a node and dependencies, or the whole system. Set a time budget and run. Each task shows method, domain, elapsed time, reused results and reason for waiting. Branches and signatures open at exact lines. Run counts do not measure percentage proved.
2. “Stop and save” retains completed results, leaves unfinished work open and distinguishes an interrupted query from an unreachable branch. “Continue” restores applicable results and restarts indivisible queries. Reconnect to the same run after connection loss. Do not mix results across revisions.
3. Click a difference. Choose schema and code or before and after. Follow two tracks to the first observable difference, inspecting input, branches, state, queue, responses and effects. Replay locally or copy the command. An abstract witness without a reachable prefix opens a refinement task.
4. “Propose fix” explicitly shows which side will change. Preserve original intent by default (§4.1). Apply the reviewed patch, replay the witness, then rerun the affected check. For a manual body, open a proposal in the editor without automatic replacement.

<a id="build"></a>

## 9. Implementation and operation

### 9.1. Architectural boundaries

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

### 9.2. Target command interface

The commands below describe the intended CLI contract. Run them at the root of the project under review. Changes to existing files are initially available as a patch. Verification and viewing leave the project unchanged.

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

These are separate operations. `BASE` identifies the common revision, `PATCH` the saved proposal, and `RUN_ID` and `CASE_ID` come from the report. `inspect` builds a temporary schema. `lift` saves a proposal, accepts multiple entry points and shows uncovered public paths. `compile` creates a new implementation. `sync` edits an existing one. The proposal contains exact changes and input versions. On `--apply`, show the proposed diff and apply the confirmed set from memory. Changed inputs require another review (§4.2).

`diff` links verification of both pairs to the schema change. `verify` returns a report even when its budget expires. `--resume` allocates additional time to applicable tasks. `export-kani` writes harnesses, preconditions and supported loop contracts, listing omitted obligations (§6). A successful export establishes file creation only.

**CI.** Output is informational by default. Highlight new differences, lost guarantees, blocking assumptions or uncovered code in the summary. Each item has an action and source location. Reruns update the same report. Known remaining questions are available through links and in affected blocks. When interactive views are unavailable, provide a text report with stable source links and a reproduction command.

The team may explicitly require particular claims. Success requires confirming each within the requested scope. Distinguish refutation, incompleteness and tool failure. Compare against baseline requirements and show weakened observations, changed assumptions, removed obligations and excluded configurations. A weakened set cannot satisfy the previous requirements.

### 9.3. Budget and reuse

First reproduce known differences and check changes to the model, observation points and bindings. Then allocate time among quick proofs, difference search, abstraction refinement and difficult obligations. Give higher priority to changed assumptions, irreversible effects, shared dependencies and tasks that resolve several questions. Reserve time for unexplored regions. Full branch coverage does not remove their priority.

Local, interactive and long-running checks use one task graph. Example budgets are 2 seconds, 30 seconds and 40 minutes. When time expires, the report may contain open tasks. Account for extraction costs and show preparation time separately. On interruption, retain completed results and remaining questions. On resumption, continue applicable tasks.

**The unit of reuse is a specific claim and its dependencies.** Its key includes the semantics of corresponding regions on both sides and their connections, conditions, observations, build configuration, library and environment models, and versions of translation rules and checkers. When a callee body changes, first reprove the contract actually used. If it remains the same and the caller relied only on that contract, the caller proof can be retained. When a body is inlined into a formula, the dependency is on the body itself.

The basis includes work on [caching in Boogie](https://doi.org/10.1007/978-3-319-21690-4_22) and [semantic impact analysis in SymDiff](https://arxiv.org/abs/1609.08734). Check the implementation by comparing warm and clean runs on identical completed queries. The examples found within a time budget may differ. Contradictory conclusions about the same claim require stopping publication of that result and retaining evidence for investigation.

Generate `Circuit.lock` automatically for reproducible environments. It contains tool versions, translation rules, profiles and selected dependency models. References to individual results and unfinished work belong in local `.circuit-cache/` or CI storage. Trusting a result submitted in a PR requires rechecking it or matching it to a verified CI result. Until then it is a hint.

### 9.4. Everyday team workflow

| Moment | Action and responsibility |
|---|---|
| Adoption | The author selects scope and checks proposed rules and bindings. Commit the model, accepted links, shared settings from §2.1, environment versions and required build code. A rerun without edits changes no files |
| Local work | Write, build, test and debug Rust with ordinary tools, without a service or agent. Generated types and adapters are available as source with explicit Cargo dependencies. Avoid hidden generation on every build |
| Review | The author owns the proposed meaning of the change. The reviewer sees consequences and can respond in the usual PR. An optional suggestion may be declined with a reason. The obligation remains |
| New contributor | Ordinary project commands suffice after cloning. The latest schema is available on request. Version mismatches, missing tools and unsupported configurations appear alongside the relevant output |
| Disabling | In a separate copy, disable integration, remove the cache and make the next edit in ordinary Rust. Compare the build, tests, public types and observable behavior before that edit. Model text and team decisions remain readable in Git |

**Data.** Local analysis does not send code, comments or traces to an external model by default. Before connecting an agent, show which fragments will go to the selected provider. Isolate execution of foreign build scripts and PR replays from working data and external operations. In public reports use a minimal synthetic input with a rechecked difference. If one cannot be produced, keep data within its original access boundary and state what can be reproduced there.

<a id="acceptance"></a>

## 10. What could falsify the concept and how to test it

<a id="experiments"></a>

### 10.1. Where to start

**Run the first three experiments in parallel.** The most expensive mistakes are building a perfect verifier for an unusable representation, mistaking a successful reconstruction of the past for a useful basis for new development, and proving only insignificant properties. An interactive mockup suffices for the first risk. The other two require working prototypes.

| Priority | Risk | First action | When to change course |
|---|---|---|---|
| P0 · E1 | The schema looks clear while a person misses a consequence | Give experienced developers unfamiliar PRs and an editor with prepared, checked examples | People miss the second payment, treat a local result as global or cannot reach the actual code |
| P0 · E2 | An accurate schema recovered from code is useless for the next edit | Recover the model before receiving the next task, then perform it in both directions | People must reread the whole module, repeatedly answer the same question or manually rewrite working code |
| P0 · E3 | Convincing proofs concern only secondary parts | Record the real project's main claims before running checks and check them individually and in composition | All important answers remain open, rely on unconfirmed environments or require unacceptable manual work |
| P1 · E4 | Maintaining a second representation costs more than it saves after several PRs | Run a series of changes and allow the team to return to its normal process at any time | Total effort rises without quality gains, false bindings appear or developers do not voluntarily return |

Record source revisions, build commands, task selection, success criteria, acceptable quality loss, effort limits and rejection conditions with the plan. The team sets these before seeing results, considering project risk. The numbers below are a proposed pilot design. Pilot observations improve the mechanics and inform the size of the next study.

#### E1. Do people understand and make the change?

Start with a qualitative pilot of 8–12 experienced developers, including people who prefer code and do not use visual editors. Include familiar and unfamiliar modules. Label prepared data honestly in the mockup and link it to real files and correct answers. Count manual schema preparation separately. This experiment estimates usefulness with a good representation. Measure automatic construction speed and maintenance effort in E2–E4.

| Task without a button hint | Observable success | Easily missed error |
|---|---|---|
| “Who is affected by the PR and why?” | Find both requests in §1.3, show the remaining quota calculation and the changed line | Report only the first payment |
| “Where is the key actually set?” | Follow the wire through the adapter to the actual request field and return to the same step | Show generator code or logging |
| “Can a second charge be excluded?” | Distinguish two requests from two charges and identify unknown protection lifetime or late delivery | Treat 20 explored orders as a production guarantee |
| “The schema is unchanged. What does the PR change?” | Find the provider or configuration change outside the schema | Approve after reviewing an empty rule list |
| “Create a calculation from these conditions, then change it” | Create a rule without existing code, find the missing boundary, check an example and obtain a buildable patch | The graph cannot execute or the person must edit JSON |
| “Insert your own function and hand work to a colleague” | One author adds a block, the other finds an unconfirmed effect, changes a neighboring tariff and preserves the body | Confuse authorship with an error or assume the signature verifies the block |
| “Return after a new push” | Find the new change, old comment and current implementation after rebasing | Read the old version as current |

Compare four variants on an ordinary diff. **A** uses familiar tools. **B** adds a good text explanation. **C** presents the same facts and examples through a schema with links. **D** adds checkable conclusions, limitations and replay. Equalize source access, search and time. In a separate comparison provide the same proofs and links as text. This separates the value of the schema from the value of prepared analysis. If a table or text serves the task better, open it first while retaining navigation to the schema.

Assign distinct comparable tasks in balanced order. Nobody reviews one PR twice. Mix correct changes, agreed behavior changes and undeclared consequences. Independently score answers against prepared criteria without knowing the interface variant. Measure time to first correct explanation, incorrect approvals, unjustified objections, unanswered questions, lost context, returns to source and need for hints. Opening code to check a hypothesis is useful.

**Test false confidence separately.** On equally difficult teaching PRs vary the visibility of a limitation on a true local conclusion. Show it beside the result in one case and in an expanded view in another. Add controls where the required conclusion really is proved. Ask participants what was established and what it depends on. Count unsafe approval and unnecessary work stoppage. Do not release a variant that systematically misleads people. Revise wording or layout and test on new tasks.

#### E2. Does the schema predict the next edit?

1. Take independently developed multi-file Rust projects with history. Hold out entire projects and later periods. When recovering revision `t`, prevent access to later commits, tests and discussions, including for the agent. Save rules and bindings before assigning the task.
2. Independently prepare the desired change and hidden checks from task materials. Include a new function, behavior-preserving optimization, contract change, manual-code edit and conflict with a parallel branch. For the ambiguous task in §1.4, test both answers from the author.
3. Compare ordinary IDE work, agent edits to code, schema editing with a local patch and full generation. Use the same model, task context and budget for agent comparisons. Compare the two extreme representations in §3.3 as well. Separate import quality from editor quality by repeating some tasks with independently prepared schemas.
4. Check the build, hidden examples, agreements, unrelated changes and the next edit from the opposite side. The historical patch is one possible answer. Accept other implementations meeting the same requirements. Count a correct clarification question separately from a completed edit.

The primary measure is the fraction of all assigned tasks correctly completed through the second edit. Also track effort to repair bindings, missed and unnecessary questions, code read and reuse of prior decisions. If only manually prepared schemas work, measure where automatic import lost an editable link.

#### E3. Can important claims be established in the available time?

Before running, list claims with project owners. Record each one's inputs, exclusions, observations, build and importance. Use five classes of problem, arithmetic, reordered collections, transactions and recovery, asynchronous delivery with failures, and concurrency. Each needs a correct version, controlled bug and hidden significant dependency. Add real changes. Compare methods in §10.5 with equal total time and hardware.

Run 2-second, 30-second and 40-minute checks with cold and warm environments, automatic and human-provided hints. Measure preparation, waiting, useful manual time and memory separately. For each original claim report a complete result, conditional result with hypotheses, reproduced difference, reason for incompleteness or failure. Count cases where the input did not build or the claim could not be expressed. Do not split one simple task into a hundred to improve the metric.

On disagreement inspect extraction → matching → formulation → solving → replay. Supply one correct intermediate result manually and repeat the remainder. If the solver finishes with the correct formulation, improve the preceding stage. If difficulty remains, compare representation, decomposition and proof methods on the same question. Every false positive guarantee requires stopping use of that conclusion and rechecking dependent results.

#### E4. Does collaboration survive real history?

On a selected area perform, for example, 50 consecutive changes without resetting the model to an ideal one after each PR. Preserve human decisions across versions. Add separate controlled cases for missing function merges, conflicting renames, library updates, state migrations or interrupted writes and report them separately. After several edits have another person continue from a clean copy. Perform the exit check in §9.4.

Then run an optional team trial. First collect results without affecting decisions, then provide access and training. After familiarization remove reminders and mandatory demonstrations. Count actual opportunities to choose for each participant. Report eligible PRs, usable reports, people with a subsequent task and voluntary second and later returns separately. Separate authors from reviewers and reading from editing. Automatic panel opening is not a return. Investigate reasons for refusal, including people who never opened a schema.

Count total person-minutes for authors, reviewers and maintainers, including setup and schema repair. Report blocking wait and time to merge separately without double counting. Compare against the baseline on comparable tasks. Preselect the primary outcome, acceptable quality degradation and minimum useful gain. Account for repeated observations across people, tasks and projects. Show variation and uncertainty intervals. Insufficient precision leaves the conclusion open.

### 10.2. End-to-end technical trials

Build the full cycle on `quote` from §1 and the harder retry-payment path from §7. Both use the same language, editor and report. In parallel test the existing project from E2.

| Stage | End-to-end behavior | Result that would challenge the approach |
|---|---|---|
| 1. Executable schema | Author defines calculation and retry protocol, obtains implementation, steps through model and code, sees an incorrect generated comparison and incorrect actual key | Explaining the difference requires hidden code absent from the schema. Extend semantics and bindings |
| 2. Import and reverse edit | Recover rules from an independently written implementation, edit through the editor, then manually optimize and make the next edit | Renaming breaks import or regeneration destroys optimization. Check data-based matching and patch locality |
| 3. Composition verification | Find a faulty wire between correct components, retain proof when a function is inlined, reproduce the changed decision for the second request | The conclusion rests on function names or loses a dependency. Change comparison boundaries |
| 4. Loops and state | Prove elementwise and batched implementations equal for arbitrary permitted lengths, find a tail error and reordered equal priorities | Alignment works only for one step per iteration. Test alignment by consumed data and relation synthesis |
| 5. Protocol and external boundary | Check retries, restart, concurrent sends, FFI and failure effects on state. Show logical versus physical operation differences | A violation beyond logging is missed. Move the observation and check serialization and environment contract |
| 6. Repeated development | Rebuild both sides over a change history, produce meaningful PRs, measure human effort and compare alternatives | Proof requires more manual effort than the schema saves or people miss important changes. Reconsider language and representation |

Stages permit parallel experiments. A stage demonstration is complete only after positive and negative cases pass. An unproved general claim remains `OPEN` even when a weaker test gives a useful intermediate result.

### 10.3. Required tests for false confidence

Introduce mutations individually. Have people independent of the algorithm authors prepare some variants. Record the expected changed conclusion in advance. After removing a mutation, the correct version must pass again.

| Mutation | Required result |
|---|---|
| Generator sign is wrong and code matches the faulty generation | Difference from schema semantics |
| Sign wrong only in editor | Display consistency failure, with formula comparison unchanged |
| Compatible argument types swapped, local computations correct | Counterexample at composition boundary |
| Schema permits A and B, implementation switches from A to B | PR shows provider choice despite unchanged schema |
| Dependency constant, build profile or `Drop` handler changes | Recompute affected conclusion, reject old result as proof |
| False precondition excludes all inputs or the problematic branch | Empty domain or unfulfilled caller obligation |
| Inductive step fails only in an unreachable state | Suggest stronger invariant or leave open. Do not report a real execution failure |
| Every path has a representative but accumulator width changed | Continue search within the path and reproduce difference |
| Partition omits `5 000 000` or two adjacent intervals include it | Coverage or disjointness check yields a concrete input. No global conclusion |
| Workers declared interchangeable but one uses the old key | Symmetry result no longer applies. Explore both role assignments |
| Equal priorities, two payments reordered | Show recipient IDs and execution order difference |
| Response lost after charge, adapter changes key | Counterexample with attempts, actual data and second charge |
| Query interrupted, method unavailable or stale foreign result supplied | No current proof. Show stop reason and remaining task, reject unconfirmed result |
| Operation expires in transit despite matching key | Show unproved lifetime guarantee or replay two charges outside the window |
| Audit handler applies duplicate message | Two observed results for one logical operation even with working outbox |
| Condition proved only with permanent key storage, lifetime unknown | Main view shows open requirement and missing condition |
| Manual block rule removed after difference found | Show lost requirement and last checked version. Do not present old difference as a result for the new rule |

### 10.4. Workspace trials

Test in browser, IDE and PR on real file versions. Check navigation mechanics separately from people's understanding of changes in E1.

| Situation | Acceptance criterion |
|---|---|
| New user opens a PR without extension or write access | Reaches the change and actual source. Nothing is created in the repository or discussion |
| Branch spans three files, one renamed after a push | Click shows all roles and correct revision, return goes to original place. No false binding when ambiguous |
| Graph larger than screen, neighboring branch collapsed | Selected path, manual area and open risk remain discoverable. Pinned positions do not move |
| Keyboard and monochrome screen only | Insert a block, connect it, understand risk, open file, undo and return without losing focus |
| Build broken while typing, network unavailable | Text and local edits persist. Schema revision is clear. No false confirmation |
| IDE buffer changes after patch review, then writing is interrupted | First attempt requires new review. Second can finish or undo its own changes without losing others |
| Reimport after manual optimization and neighboring edit | Body, comments and decisions survive. A repeat without changes yields an empty patch |
| Long check interrupted while another rule is edited | Input stays responsive, completed tasks visible. Resumption does not reuse stale results. Changed tasks recompute |
| Another branch updated, CI rerun, return from IDE | No duplicate discussion. Old comment context and new change are available |
| Service disabled and tools removed | Project builds normally, tests pass and the next change is possible in ordinary Rust |

For interactive operations measure median and 95th percentile from input to visible response, click to source and analysis start to first useful result. For small, typical and largest projects separately count viewport jumps, focus loss, wrong navigation and canceled actions. Compare with ordinary go-to-definition in the same IDE and machine. Verify that solver slowdown does not slow input.

### 10.5. Comparisons and acceptance

Compare the same revisions with equal budget, environment and source access. Separate development on known examples from evaluation on held-out changes. Repeat generative runs and retain variation. Publish the denominator, including failures to build or formulate the task.

| Hypothesis | Baseline | Measures |
|---|---|---|
| Computation-based matching survives refactoring | One-to-one name and call matching | Import success after renames, merges and splits, retained IDs, manual fixes, false links |
| Local patch preserves the project better | Full regeneration and ordinary agent code edits | Preserved optimizations, unrequested changes, behavior, cost of the next edit |
| Combining methods achieves more at equal budget | Tests, unfolding and synchronized induction separately | Proven claims, confirmed differences, remainder, time to first useful result, CPU and memory |
| Partitioning accelerates checks without weakening them | One query, joint partition, partition with shared-code refinement, exhaustive small-domain search | Time including class construction and coverage, memory, queries, remainder, exact difference sets, slowdowns |
| Order reduction preserves observations | Exhaustive small models, independence reduction, plus symmetry | Outcome and reachable violation sets, explored prefixes, independence-check cost. Repeat with an asymmetric worker |
| Checking actual I/O catches real differences | Checking before the adapter | Missed mutations after serialization, instrumentation errors, required external assumptions |
| Editable schemas help people | Ordinary Git diff and diff with text summary | Correctness of schema edits, detected and missed violations, false comments, time, source navigation and maintenance effort |

In the [change decomposition experiment](https://arxiv.org/abs/1805.10978), 28 participants produced fewer false comments, with no detected increase in defects found. Reduced visible diff, click counts and subjective ease cannot individually establish benefit.

**Technical acceptance.** Pass all six stages of §10.2 and the tests in §10.3–10.4. Reproduce the cycle on an independently created project, keeping both sides editable after a sequence of changes. `OPEN` on a required proof leaves the task incomplete. Do not improve the result by moving hard examples into exclusions.

**Product acceptance.** Evaluate greenfield design, editing existing code and reviewing PRs separately. For each mode show a quality or total-cost gain within preselected limits on other measures. Demonstrate repeated voluntary use in real work. If only PR review wins, editor value remains unestablished. If proofs are strong but people draw wrong conclusions, revise the interface and repeat E1 before broader adoption.

<a id="lab"></a>

## Appendix. Checking the original examples

The following four checks have been performed. They establish expected results for a future implementation. Editor studies, integration with a real queue and measurement of maintenance costs remain to be done.

**1. Native Rust.** The §1 function and its copy using `<= 5_000_000` were compiled with `rustc 1.100.1` using `--edition=2024 -O -C overflow-checks=yes`. For each of the 4,294,967,296 `u32` values, both tuples were compared against the corresponding table calculation using `min`. Neither table differed. The versions differ only at `5_000_000`. With sequential quota consumption in §1.3, the second request's decision changed.

**2. Formulas.** Manually written bit-vector formulas were separately checked in Z3 4.15.4. The following reproduces them in Python with `z3-solver==4.15.4.0`. `unsat` means no counterexample to the formula. Checking one step does not automatically establish correctness of array traversal.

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

before = z.If(z.ULT(x, low), x, z.If(z.ULT(x, T), low, high))
def obs(f):
    return f, x - f

def same(f, g):
    return z.And(*(u == v for u, v in zip(obs(f), obs(g))))

search = z.Solver()
search.add(z.Not(same(before, fused)))
assert search.check() == z.sat
point = search.model().eval(x).as_long()
search.add(x != point)
assert search.check() == z.unsat
assert point == T

claim = z.And(same(old, before), same(new, fused),
              z.ULE(before, x), z.ULE(fused, x),
              z.Not(same(before, fused)) == (x == T))
check(claim)

regions = [(0, 14_999, x, x), (15_000, T-1, low, low),
           (T, T, high, low), (T+1, 2**32-1, high, high)]
parts = [z.And(z.UGE(x, lo), z.ULE(x, hi)) for lo, hi, _, _ in regions]
check(z.Sum([z.If(p, 1, 0) for p in parts]) == 1)
assert sum(hi-lo+1 for lo, hi, _, _ in regions) == 2**32
for p, (lo, hi, f, g) in zip(parts, regions):
    assert 0 <= lo <= hi < 2**32
    check(z.Implies(p, z.And(same(before, f), same(fused, g),
                            z.ULE(f, x), z.ULE(g, x),
                            same(f, g) == (lo != T))))

def variants(tariff):
    rate = z.If(z.ULT(x, T), z.BitVecVal(tariff, 32), high)
    return cap(rate), z.If(z.ULT(x, low), x, rate)

a0, b0 = variants(15_000)
check(z.And(a0 == b0, a0 == old))
a1, b1 = variants(12_000)
check(z.And(z.ULE(a1, x), z.ULE(b1, x)))
check((a1 != b1) == z.And(z.UGT(x, 12_000), z.ULT(x, 15_000)))
check(z.Implies(x == 14_000, z.And(x - a1 == 2_000, x - b1 == 0)))
a2, b2 = variants(16_000)
check(z.ULE(a2, x))
check(z.UGT(b2, x) == z.And(z.UGE(x, 15_000), z.ULT(x, 16_000)))
~~~

For §6.4 the general formula was checked over all `u32` values and each of the four regions separately. Exactly one region predicate holds for any input. `before` and `fused` are manual translations of Rust branches, and `old` and `new` translate schema formulas. The same manual translation error on both sides remains possible.

**Partitioning cost in this example.** One `check(claim)` call was compared with five calls, checking membership in exactly one region and `check(z.Implies(p, claim))` for each `p`. Both used the same `claim` from the listing. Version expressions and four input predicates were already constructed. Time includes new solvers and query preparation, excluding Rust import, version construction and boundary search. After two warmups per variant, 30 pairs were measured with alternating order on macOS arm64, Python 3.15.2 and Z3 4.15.4. Medians were **3.5 ms** for the whole query and **10.5 ms** for partitioning. Additional queries cost more for this small computation. Speed conclusions for large projects require E3.

For §1.4 the original variants matched over the whole domain and the exact difference set after the tariff change contained 2,999 inputs. Raising the tariff to 16,000 yielded exactly 1,000 inputs with `fee > amount` for B. The subtraction behavior depends on overflow mode.

**3. Two-worker interleavings.** All ways to choose three positions for the first worker among six steps were enumerated. The model assumes instant atomic provider deduplication, permanent key storage and no failures. Results appear in §7.3.

~~~python
from collections import Counter
from itertools import combinations

def trace(first):
    done = False
    enabled = [False, False]
    pc = [0, 0]
    requests = []
    for pos in range(6):
        w = 0 if pos in first else 1
        if pc[w] == 0:
            enabled[w] = not done
        elif pc[w] == 1 and enabled[w]:
            requests.append(w)
        elif pc[w] == 2 and enabled[w]:
            done = True
        pc[w] += 1
    return tuple(requests)

def observe(calls, shared):
    keys = ["payment" if shared else ("payment", w) for w in calls]
    return len(keys), len(set(keys))

traces = Counter(trace(s) for s in combinations(range(6), 3))
assert traces == {(0,): 1, (1,): 1, (0, 1): 9, (1, 0): 9}

def counts(shared):
    result = Counter()
    for calls, n in traces.items():
        result[observe(calls, shared)] += n
    return result

for shared in (False, True):
    observed = set(counts(shared))
    assert observed == {observe(c, shared) for c in [(0,), (0, 1)]}

assert counts(False) == {(2, 2): 18, (1, 1): 2}
assert counts(True) == {(2, 1): 18, (1, 1): 2}
~~~

The code uses zero-based numbering. Four sequences were checked with multiplicities 1, 1, 9 and 9. Two representatives yield the same set of request-count and charge-count pairs for each key mode. Recovering multiplicities also requires class sizes.

**4. Failure during audit publication.** One payment has already been confirmed. Compare three points of a single failure followed by successful recovery. With direct sending, repeated confirmation is ignored and no other queue exists. With an outbox, the record is created atomically with payment confirmation. The broker here delivers each accepted publication once. The consumer either applies all publications or atomically combines recording the ID with applying the event.

~~~python
def audit(outbox, crash):
    pending = outbox
    accepted = []
    event = "audit:payment-1"
    if crash != "before_publish":
        accepted.append(event)
        if crash != "before_mark":
            pending = False
    if pending:
        accepted.append(event)
    return len(accepted), len(set(accepted))

cuts = ["before_publish", "before_mark", "after_mark"]
assert [audit(False, c) for c in cuts] == [(0, 0), (1, 1), (1, 1)]
assert [audit(True, c) for c in cuts] == [(1, 1), (2, 1), (1, 1)]
~~~

At the first crash point direct sending loses the event. At the second the outbox leads to two publications with the same ID. Each run reports the number of applications without and with deduplication. This finite check illustrates differences in observations. It assumes atomic operations and successful restart, leaving verification of those assumptions in the implementation as a separate task.
