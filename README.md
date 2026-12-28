# CircuitPR

**A Rust research prototype for reviewing and changing code with AI agents.** We tried to give developers an executable picture of a rule that survives the next edit. We found useful ways to reproduce changes. We have yet to show that maintaining the picture saves anyone work.

## Why we tried it

An agent can change a dozen files before a reviewer has worked out which users will see a difference. We wanted to ask an agent to draw the changed decision, click through to the Rust behind it, and check the diagram against execution. In the other direction, you could change a rule, generate a patch and check later hand edits against the same rule.

## What worked

In [rust-url #1204](https://github.com/servo/rust-url/pull/1204), CircuitPR ran the same caller against two revisions. The call `Host::parse_opaque("")` used to accept an empty domain. The new revision returns `Err(EmptyHost)`. The input `"a"` still works. You can reproduce the call and decide whether that change makes sense.

![CircuitPR ran the same empty host input before and after the change. The public API now returns EmptyHost.](docs/demos/public-replay.png)

The prototype found repeatable examples through public APIs in **7 of 22 selected Rust PRs**. In 11 searches we could not run even the first call. [All attempts and reader scores](docs/demos/public-replay.png)

Checking a diagram against execution also caught a real omission. A parser diagram promised success after a previous failure. One upstream test contradicted it. [Five generated diagrams and their counterexamples](research/reviews/diagram-check/README.md)

## Where the idea struggled

- **Review.** In a small [blind agent study](research/reviews/luna-dec28/README.md), a diff alone, a diff with text and a diff with a static diagram each produced two complete open reviews out of six. We have no evidence of a time saving for human reviewers.
- **Editing.** On [four small Rust tasks](research/workflow/editing/README.md) and a [cross-module change in serde_json](research/workflow/handoff/README.md), agents with a schema took longer than agents editing Rust directly. In the library, both passed the external checks. The schema caught an error in a generated decision and missed a stale string in hand-written code. Rust tests caught both.
- **Trust.** Code and model can share the same misunderstanding. A test can show what happened for one input. In [one Rust example](research/reviews/transfer/dispatch.md#how-many-times-must-the-child-run), removing a call contradicted the original test and produced an entire sequence that two other tests actually ran. A general rule needs the conditions that distinguish those inputs.

Schema editing remains experimental. The most useful output so far is a small program a reviewer can run on both revisions.

## Try it with an agent

> Review this Rust PR. Find an input that behaves differently, run it on both revisions, show an unchanged neighbor and link the code that ran. Tell me what you couldn't check.

> Change this rule in the inventory example. Show the boundary case first. Preserve my manual code and report which parts you could verify.

Start with the [build guide](docs/GUIDE.md#build-the-prototype). The [inventory example](examples/inventory/README.md) runs locally. Review third-party builds before authorizing execution. The checker covers selected Rust constructs and observations. Unsupported checks stay open.

[Agent setup](docs/GUIDE.md#build-the-prototype) · [Roadmap](docs/ROADMAP.md) · [Design](docs/design/CircuitPR-v6.md) · [Related tools](research/workflow/README.md#existing-tools) · [Results](research/compiler/README.md)

## License

CircuitPR is available under the [MIT License](LICENSE). You can use, modify and distribute the prototype, including commercially. Keep the copyright and permission notices in copies or substantial portions. Third-party code, fixtures and datasets retain their own terms.
