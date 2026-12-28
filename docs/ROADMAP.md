# CircuitPR roadmap (historical)

**Closed.** The [decision and evidence](../README.md#why-we-stopped) supersede the priorities below. Resume only on an explicit new request.

## Acceptance and next priorities

**Next decision: does the extra view earn its place in a real review?** Start with maintainers who review unfamiliar AI-written changes to established systems. They need to tell which inputs, state changes or side effects matter before merging. A convincing explanation that takes as long to check as the patch has failed to save work.

The [public replay study](../research/reviews/public-replay/README.md) gives us concrete calls for the first sessions. Start with an inline text example and offer the branching view on demand. Ask the reviewer to predict an unseen adjacent input, then run it. Record unsupported calls as well as successful imports.

The [diagram fault study](../research/reviews/diagram-check/README.md) found witnesses for missing and reordered actions. Preserve the underlying action set across visual folds. In the next diagram study, predict a concrete value or effect through a public caller, and compare the prediction to an observation on a previously unseen input. Use [compiler path checks](../research/reviews/containment/README.md) for impossible orders. Test shared guards, collection counts and call boundaries on unseen code before trusting data-dependent paths. The [transfer check](../research/reviews/transfer/README.md) checks concrete paths. The [hidden-path study](../research/reviews/transfer/projection.md) handles multiple alignments. Preserve a call continuation when folding the diagram. Use [callback counts](../research/reviews/transfer/dispatch.md#how-many-times-must-the-child-run) to locate unresolved branches. Carry the caller’s input and result variant into hidden helpers and validate new exclusions against alternative real executions. Keep replay evidence scoped to its test. Keep unbound and timed-out observations visible.

### Run the review pilot before expanding the engine

1. Prepare the [blind field test](../research/reviews/pilot.md) from the existing cases. Start with an unfamiliar change where a real input distinguishes two revisions. Include a correct control and a case outside the model. Record failed imports, hand-written adapters and the time it takes to produce usable evidence.
2. Compare the ordinary workflow including a strong AI assistant with CircuitPR. Separately give reviewers the same facts, examples and links as text. This separates the value of finding evidence from the value of the diagram. Follow the [evaluation criteria](design/evaluation.md#section-10-1). No human result has been recorded yet.
3. Try the winning presentation on a new revision of a real PR. Check whether the reviewer can identify which earlier conclusions still hold and voluntarily uses it again. If nobody is available for a session, verify that the materials can be prepared from a clean checkout and record the missing human evidence. Agent reviews cannot close this gate.

### Decide what to keep

- **The evidence helps and text works as well.** Deliver the example, scope and source link directly in the review. Offer a diagram on demand for paths through state or time.
- **The diagram helps on specific decisions.** Improve navigation and automatic preparation for those decisions. Show the cost of unsupported changes alongside successes.
- **Neither helps after costs, or the view increases confident mistakes.** Stop expanding review features. Revisit the failure on observed tasks before investing further. A faster import or more solver verdicts alone cannot reverse that decision.

## Engineering work tied to those decisions

- **Trust.** Bind claims to revisions, input domain, compiler definitions, dependencies, target and effects. Keep extraction, independent observations and proofs distinguishable. Test lookalikes, incomplete domains, altered dependencies and stale evidence. An unresolved assumption leaves the wider claim open.
- **Architecture and modularity.** Trace one user-visible property across the source reader, typed driver, MIR importer, verifier and generator. Assign one owner for call identity, types, effects and source mapping. Compare their interpretations against native executions before consolidating modules. Keep unstable compiler APIs outside the normal build.
- **Composition.** Choose a blocked property from the pilot. Determine what a caller observes and prove that omitted behavior cannot affect it. For example, an equal return value says nothing about [when a queued batch is released](../research/reviews/physical/README.md). Cache only under matching assumptions. Use the [fixed matrix](../research/compiler/README.md) to catch regressions, including cases outside Embassy.

## Development through the model

Both the [small editing pilot](../research/workflow/editing/README.md) and the [serde_json handoff](../research/workflow/handoff/README.md) found similar sampled behavior and longer sessions with schemas. Pause editor expansion. The next useful verification question is whether a reviewer can see all public callers that bypass a checked decision. Compare the result with ordinary Rust integration tests. Human maintenance cost remains unmeasured.
