<a id="review"></a>

[Design proposal · v6](CircuitPR-v6.md) · [Working prototype](../GUIDE.md) · [Previous](effects.md) · [Next](architecture.md)

# 8. Editor, debugging and review

<a id="section-8-1"></a>

## 8.1. What the user sees first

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

<a id="section-8-2"></a>

## 8.2. Clicking the schema and navigating back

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
| Click a condition, cell or constant | Definition and uses. In [§1](example.md) show why schema `≥` corresponds to the opposite Rust branch `<` | For macros show invocation and expansion, indicating where edits are allowed |
| Click a wire or port | Trace the value from source to consumer through transformations, branches and process boundaries. Replay shows values from that run | Show the last established point and how to find the next region |
| Select Rust in IDE or diff → “Show on schema” | Focus the rule and all uses, retaining the selected comparison side | Offer extraction, manual binding or leaving it outside the schema |
| `Space` on a node or “Compare” | Actual Rust, reference generation if available, source rule, invariant, events and checker query | Clearly label missing material. A synthesized example is never working code |
| “Open in IDE”, then “Back” | Navigate to file and line range. Return with prior zoom, focus, filter and input | If the local revision differs, open historical content read-only and offer comparison with the working copy |

Clicking the body opens code, a separate arrow expands the group. Dragging a port connects it, dragging a header moves the block. Keep these actions distinct. Zoom preserves the selected point. Large graphs need symbol, rule and effect search, a path from entry and “Return to change”.

<a id="editor"></a>

<a id="section-8-3"></a>

## 8.3. Editing without requiring a mouse

**Repeatable sequence.** Select → draft → check local constraints → example difference → patch → apply → recheck. Initial highlighting and typing do not wait for builds, network or solver. Immediately mark old results after an edit. Editing can continue while a new check runs.

| Operation | Behavior |
|---|---|
| Edit a formula or table | Edit cells with the keyboard, paste rows and change priority. Highlight overlap and the first input where order matters. Switch between text and table before applying without writing to disk |
| Add a node to a wire | Choose a formula, subgraph, automaton, external port or [custom implementation](language.md#manual). Show the old connection replaced by two new ones. Check type, unit, ownership, error returns and effect order |
| Reconnect an input | Drag the wire end or choose “Connect to…” from a list. Explain incompatibility using both types. Offer explicit conversion as a separate change. For same-type ports show an example of changed output |
| Delete a block or link | List consumers that lose an input, error handling or effect. Offer reconnection or retain a draft gap. Preserve linked source by default |
| Split or merge | Show old and new ports, state, comments, manual bodies and IDs. Choose screen grouping separately from implementation changes. Keep ambiguous correspondence visible |
| Set a constraint | Select the point of application, such as `max_retries = 5`. Clarify whether the initial request and attempts after restart count. For “no allocations in the loop”, show covered calls and test measurements separately |
| Ask an agent | `v` or “Propose change” accepts text, and shows transcribed text first if voice is available. Before generating code, show a translucent schema proposal with added and removed links, values and assumptions. Then offer patch review. All actions work without an LLM |
| Edit code in IDE | While Rust fails to build, retain the last matched schema with a version label and highlight the unconfirmed region. Once the build succeeds, recalculate affected links while preserving author edits |
| Undo or redo | Undo whole draft operations, including group moves and bulk pastes. After writing, offer a reverse patch accounting for later edits under [§4.2](editing.md#section-4-2) |

`j/k` navigates changes, `Esc` closes the current panel and returns focus. Letter shortcuts are disabled in text fields. All actions have named commands, tab navigation and a screen-reader-friendly node list. Visible labels and marker shapes supplement color. Reading a risk must not require targeting a thin line or holding a key.

<a id="section-8-4"></a>

## 8.4. Schema stability and teamwork

- **Location.** Re-layout affects only the changed area. Moving pinned blocks requires a separate decision. When one function appears in multiple places, label references and list uses to distinguish them from two implementations. [CG-Diff, §V-G](https://arxiv.org/html/2609.32057v1) observed this risk.
- **Size.** Show the source, changed rule, dependent observations and open boundaries first. A collapsed branch reports hidden changes and risks. Clicking “7 more dependencies” shows each with its reason for inclusion. “Whole system” preserves the path. An interrupted analysis shows where it stopped. “Changes only” retains necessary intermediate links.
- **Discussion.** Bind a comment to a base and revision, node, port or operation ID and, if needed, trace step. Links open that context. After a push show changes since the last review. Transfer discussions automatically only for unambiguous links, retaining the original. Deleted rules remain available in the old version.
- **Agreement.** “Reviewed”, “Accept patch”, “Approve rule change” and “Proved” have different consequences. A manual team decision on an open question retains a visible reason for the risk. A rerun preserves comments without duplication.

<a id="section-8-5"></a>

## 8.5. What a result means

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

<a id="section-8-6"></a>

## 8.6. Live verification and replay

1. Select one conclusion, a node and dependencies, or the whole system. Set a time budget and run. Each task shows method, domain, elapsed time, reused results and reason for waiting. Branches and signatures open at exact lines. Run counts do not measure percentage proved.
2. “Stop and save” retains completed results, leaves unfinished work open and distinguishes an interrupted query from an unreachable branch. “Continue” restores applicable results and restarts indivisible queries. Reconnect to the same run after connection loss. Do not mix results across revisions.
3. Click a difference. Choose schema and code or before and after. Follow two tracks to the first observable difference, inspecting input, branches, state, queue, responses and effects. Replay locally or copy the command. An abstract witness without a reachable prefix opens a refinement task.
4. “Propose fix” explicitly shows which side will change. Preserve original intent by default ([§4.1](editing.md#section-4-1)). Apply the reviewed patch, replay the witness, then rerun the affected check. For a manual body, open a proposal in the editor without automatic replacement.
