<a id="review"></a>

[Design proposal · v6](CircuitPR-v6.md) · [Working prototype](../GUIDE.md) · [Previous](effects.md) · [Next](architecture.md)

# 8. Review and editing

<a id="section-8-1"></a>

## 8.1. Start with the reviewer's work

A reviewer opens a PR to decide whether the change should merge. They need to understand the intended change, locate the implementation, check important consequences and leave actionable feedback. Start with the normal diff and an optional summary of behavioral changes. Let reviewers open the source, tests and evidence where they already work. They can ignore the summary and finish in their usual tools.

The summary should distinguish an observed difference, a claim supported within a stated scope, and an open question. Show uncovered changes and the exact revision alongside the summary. A useful example is the [payment case](example.md#section-1-3) where a boundary change affects the second request in a batch. Another is the [retry protocol](effects.md), where two requests can occur even if a provider deduplicates charges. A local result cannot establish a production guarantee when the provider's key lifetime is unknown.

~~~text
PR · payment calculation                  Base → revision
Upper tariff    ≥ 5 000 000 → > 5 000 000
At 5 000 000 the payment fell by 5 000.
[Source] [Example] [Evidence]

Retry           Two requests possible in the model
Open            Provider key lifetime is unknown
[Source] [Assumptions]

Other changes   Build configuration changed · impact unknown
[Full diff]
~~~

This is a proposed view. A summary can be plain text with links. Its value over a strong AI-assisted review with the same evidence remains to be measured in the [field test](evaluation.md#experiments).

<a id="navigate"></a>
<a id="section-8-2"></a>

## 8.2. Move between the change and the source

<a id="editor"></a>

Select a summary item to open the corresponding source at the reviewed revision. A boundary in the model can correspond to an opposite branch in Rust, as in [§1](example.md). Show the actual condition and input before describing a branch as taken. If a mapping is ambiguous, show the candidate locations. Keep the normal diff accessible for configuration, dependencies, macros and deleted files as well as code outside the model.

A reviewer can follow a value to the actual request field, inspect the evidence and return to the same place in the PR. Comments should link to the revision and source location. After a push, distinguish the old comment context from the new change. Keep unresolved questions visible even when the reviewer filters the view.

An unchanged schema does not imply unchanged code behavior. If both schemas permit providers A and B, an implementation can switch from A to B while satisfying both contracts. Compare the implementations or leave the choice unresolved.

<a id="section-8-3"></a>

## 8.3. Editing is a separate design track

The longer-term editor would let an author change a formula, table or connection, preview the affected code and apply a local patch. Preserve manual implementations and show uncertainty when a code edit cannot be matched back to the schema. A broken build can leave the last matched view available with its revision labeled.

For example, changing a tariff boundary should expose the affected input and preview the Rust patch. Inserting a custom function should preserve its body when a colleague edits a neighboring rule. Text entry and keyboard navigation remain useful even when a graph is available. These capabilities need independent evaluation before they can justify an editing product.

<a id="section-8-4"></a>

## 8.4. Collaboration

A review decision, a patch acceptance and a proved claim have different meanings. Keep their context visible. Preserve existing comments and manual work across revisions where the correspondence is clear, and leave ambiguous mappings for the author to resolve. A reviewer should be able to finish without adopting an editor.

<a id="section-8-5"></a>

## 8.5. Interpret the evidence

| Result | Meaning |
| --- | --- |
| `PROVED` | The stated claim holds over its specified domain under the stated assumptions. |
| `REFUTED` | A justified counterexample exists. Show its input and scope, with replay when available. |
| `OPEN` | The claim remains unresolved. Explain what was checked and what is missing. |
| `ERROR` or `STALE` | The check failed to run or no longer applies to this revision. |

Show the subject, revision, domain, observations, assumptions and method with the result. A proof conditional on permanent deduplication does not establish an unconditional production guarantee. A finite set of explored orders is evidence about those orders. A missing specification leaves correspondence open.

<a id="section-8-6"></a>

## 8.6. Replay and follow-up

When evidence includes a concrete witness, let the reviewer inspect the input and the first observable difference, then replay it or copy the command. A witness without a reachable prefix needs further investigation. After a fix, recheck the relevant claim at the new revision. A vanished witness alone establishes only that the old example no longer reproduces.
