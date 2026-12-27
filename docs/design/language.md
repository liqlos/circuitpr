<a id="language"></a>

[Design proposal · v6](CircuitPR-v6.md) · [Working prototype](../GUIDE.md) · [Previous](example.md) · [Next](import.md)

# 2. Specification language

<a id="section-2-1"></a>

## 2.1. What the project stores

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

<a id="section-2-2"></a>

## 2.2. Serialization example

A standalone model of the original calculation from [§1](example.md). The order of `results` matches positions in the returned tuple. Views reference one definition of the threshold and tariffs.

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

<a id="section-2-3"></a>

## 2.3. Required semantics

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

<a id="section-2-4"></a>

## 2.4. Authoring a protocol

Rules over time require transitions with a source state, event, condition, data reads, update, and outgoing actions. Separate a local atomic write from subsequent external effects. This table describes part of the single-payout protocol in [§7.3](effects.md#section-7-3).

| State and input | Condition | Durable change | Action |
|---|---|---|---|
| New, decision accepted | ID unused | In one transaction record the decision, payout data, key, job, and Pending send state | Job becomes available to workers after commit |
| Pending send, job taken | State and right to attempt checked atomically | Increment attempt, save Response unknown and key expiry | Send immutable data with the same key under [§7.4](effects.md#section-7-4) conditions |
| Response unknown, timeout | Guarantee covers all still possible deliveries and the next attempt | Return to Pending send with the same key | Retry through the same path |
| Response unknown, timeout | No retry guarantee | Move to Reconciliation required | Query operation status without a new debit |
| Pending send, response, or reconciliation, confirmation arrives | ID, key, and data match, confirmation not committed | Atomically mark Completed, close job, and write an outbox event with a stable ID | A separate sender reads the committed event |
| Completed, duplicate confirmation | Same confirmation | Create no new record. Preserve existing delivery status | Delivery continues independently |
| Event pending delivery | Broker acknowledgment absent | Retain until acknowledgment, then mark delivered | Publish with the same ID, including after restart |

The editor can add handling for a late response. Show overlapping transitions and which worker might already be sending a retry. Competing transitions require priority, an atomic condition, or explicitly permitted alternative outcomes. Missing cases, including contradictory responses, remain visible until behavior is defined. An absent row does not silently ignore an event.

<a id="manual"></a>

<a id="section-2-5"></a>

## 2.5. Insert custom Rust into the diagram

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
4. Show old and new connections, call site, code changes, and affected conclusions. Check the build, types, available structural requirements, and specified properties. Allow saving working code without a formula with the gap marked. Cancel creates no files. Confirmation writes the selected patch under [§4.2](editing.md#section-4-2).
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
| What was checked? | Separate conclusions under [§8](review.md), such as a proven range and an unchecked absence of writes. Authorship does not determine the answer |

If `adjust` is unknown, the original fee formula may remain checked. The actual payout and decisions depending on it remain open without independent proof. With unknown effects, also consider shared memory, failure, and other external paths. Do not treat an unknown call as a pure function. Show impact explains each affected link and the first boundary at which a conclusion becomes independent again.

**Bring a block under specification.** Define rule opens manual authoring or recovery from code. Checking removes only the gap it establishes. Manual ownership remains. Permission to generate a body changes through a separate action with a preview. Returning to manual ownership preserves the rule. Review approval does not turn an observation into proof.

**Acceptance.** Insert a block, open it from a collapsed group, edit a neighboring rule, and import again. The body must remain byte-identical. A signature change shows affected calls and offers an adapter or manual edit. Define and prove the rule, then break the implementation. Switching ownership must not remove the difference. Removing a rule shows the lost guarantee relative to the base and retains access to the previous version's difference.
