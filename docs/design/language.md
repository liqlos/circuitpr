<a id="language"></a>

[Design proposal · v6](CircuitPR-v6.md) · [Working prototype](../GUIDE.md) · [Previous](example.md) · [Next](import.md)

# 2. Specification language

<a id="section-2-1"></a>

## 2.1. What the project stores

The proposed `circuit.json` is a versioned project model with stable IDs. An agent can create and update it; people review the behavior and can edit the representation when useful. Large projects are divided into modules along ownership boundaries. Each module has one definition, referenced by the others. The model stores types, rules, links, state machines, observable effects, contracts, and entry points. Manually assigned names, groups, and placement survive updates.

The model can be presented in three views.

| View | What users can see and edit |
|---|---|
| System | Component boundaries, state owners, buses, external services, protocols, and permitted exchange directions |
| Rule | Decision tables, formulas, transitions, error handling, retries, ordering, and effect conditions |
| Precise semantics | Typed operations, widths, rounding, input domain, evaluation order, permitted outcomes, and implementation links |

These are projections of the same data. Editing a table changes its model node and rebuilds all views. Free text explains behavior. Editing an explanation alone does not change execution.

Formulas, tables, and state diagrams edit operations with stable IDs. Textual changes appear in the graph and vice versa. Transformations require preserved meaning. A sequence with an early exit and a database write cannot silently become a pure table. Show the action call and link to its state machine. Conditions, actions, and explanatory comments are visually distinct.

Project structure and explicitly shared groups can survive updates. Navigation and temporary view state should not create repository changes.

<a id="section-2-2"></a>

## 2.2. Serialization example

Illustrative serialization of the original calculation from [§1](example.md). The order of `results` matches positions in the returned tuple. Views reference one definition of the threshold and tariffs.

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

**Check interface meaning.** A visible ≥ must mean the same thing as the underlying operation. A rendering error from ≥ to > can mislead a reviewer even when the code and model agree.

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

The agent can propose a block on the connection and bind an existing function, or leave the implementation for a person. The reviewer can open the code and see which downstream decisions depend on it. A signature alone leaves behavior and effects unknown. The proposed connection can be previewed before it is applied.

Specify or recover the input and output meaning, units, errors and permitted effects as evidence allows. A `Result` may require a separate error route. A working implementation can remain manual while its rule is unknown.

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

A rule can be recovered from code or supplied separately. Checking it closes only the claim established; manual ownership remains independent. Changing permission to regenerate the body requires a preview of the proposed changes.

**Example check.** After editing a neighboring rule or importing again, the manual body should remain intact. If its signature changes, show affected calls. Defining a rule and then breaking its implementation should leave the difference visible regardless of ownership.
