# CircuitPR

An AI agent can generate hundreds of lines of Rust while you're still reviewing its last patch. A single rule can end up spread across a parser, a validator and three callers. To spot a missing exception, you have to piece the rule back together and keep it in your head as you move between files.

**Could you review the rule once and let a tool check whether the code follows it?** We built CircuitPR to try that. An agent draws the decision, the reviewer follows a branch back to Rust, and the checker looks for disagreements in both directions. The idea was to let people spend their attention on whether the rule makes sense.

We saw the volume of incoming work rise in [eight Rust repositories](research/workflow/sample.md). They received 359 pull requests in the first two weeks of October 2024 and 1,019 in the same period in 2026. We couldn't tell how much code AI wrote. Individual patches grew in some projects and shrank in others.

## Can you trust the diagram?

- **What did the diagram leave out?** Run the Rust tests. If the code takes a path the diagram forbids, show the test and the first step where they disagree.
- **What did the diagram invent?** Take a path the diagram allows and ask whether the compiler’s control-flow graph permits it. A diagram can explain every test run and still promise an impossible shortcut.

In a [Rust regex parser](research/reviews/containment/README.md), we deliberately made a reset step optional in the diagram. [Every recorded execution](research/reviews/diagram-check/README.md) still fit. The reverse check found the problem: the diagram let the parser skip clearing capture names, while the compiler’s control flow required that step.

CircuitPR checked only the behavior we modeled. A helper could pass while its caller skipped it entirely. Unresolved calls stayed open. People still judged whether the rule was right.

## Can a customer take the last item?

Imagine an agent changes the [warehouse example](examples/inventory/README.md). The Rust diff shows a single character disappearing:

```diff
- let allowed = requested <= stock;
+ let allowed = requested < stock;
```

A PR summary might say “reserve one item.” The diff leaves a question for the reviewer: should that rule apply to every order?

Here’s what the change means at checkout when ordering is enabled:

| In stock | Requested | Before | After |
|---:|---:|---|---|
| 4 | 3 | Accepted, 1 left | Accepted, 1 left |
| 4 | 4 | Accepted, 0 left | Rejected, 4 left |
| 4 | 5 | Rejected, 4 left | Rejected, 4 left |

Suppose the warehouse needs one spare item **only for online orders**. You edit the decision in the diagram and check the boundary before generating Rust. An online order for all four items should fail. A customer at the counter should get all four.

Months later, an agent merges the two checkout paths. A fresh diagram of the code now shows both orders failing. The saved rule still allows the in-store purchase, so the checker has a concrete disagreement to show the reviewer.

The [prototype](docs/GUIDE.md) can generate Rust and find counterexamples for supported computations. Existing Rust may need manual annotations. The warehouse change illustrates the intended workflow.

## A change we could reproduce

In [rust-url #1204](https://github.com/servo/rust-url/pull/1204), CircuitPR ran the same caller against two revisions. The call `Host::parse_opaque("")` used to accept an empty domain. The new revision returns `Err(EmptyHost)`. The input `"a"` still works. You can reproduce the call and decide whether that change makes sense.

![CircuitPR ran the same empty host input before and after the change. The public API now returns EmptyHost.](docs/demos/public-replay.png)

CircuitPR found a repeatable difference through a public API in **7 of 22 selected Rust PRs**. In four more it ran calls without confirming a difference. In the remaining eleven it couldn't run a single call. [All attempts and reader scores](research/reviews/public-replay/README.md)

## Why we stopped

We expected the diagram to pay off when a rule spanned several modules and a new agent took over. In [serde_json](research/workflow/handoff/README.md), the agent editing Rust directly put the rule in a shared function. Five changes took 164 seconds with Rust alone, 171 with written rules and 337 with the executable diagram. All three versions passed the same external checks. All three still had failing project tests with the new features enabled.

We then deliberately put the wrong label in a hand-written branch. CircuitPR verified both helpers, but the branch bypassed them. Three public calls returned the wrong string. Rust tests caught that error and a second fault we planted inside a helper. CircuitPR caught only the second.

The [review pilot](research/reviews/luna-dec28/README.md) gave us little reason to keep building the diagram view either. Agents met all three review criteria in two of six open-ended reviews in each group — the diff alone, the diff with text and the diff with a static diagram. We didn't measure human review time.

We stopped developing CircuitPR as a standalone product. The code and studies remain available for reuse.

## Try the prototype

Follow the [build guide](docs/GUIDE.md#build-the-prototype). Review third-party builds before authorizing execution. Then give your agent a Rust PR and ask:

> Find an input that behaves differently on the two revisions. Run it on both, show a nearby input that still works the same way, and link the code that ran. Tell me what you couldn't check.

[Editing pilot](research/workflow/editing/README.md) · [Design](docs/design/CircuitPR-v6.md) · [Compiler experiments](research/compiler/README.md) · [Historical roadmap](docs/ROADMAP.md)

## License

[MIT](LICENSE)
