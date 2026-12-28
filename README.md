# CircuitPR

An AI agent can change a dozen files in minutes. As the reviewer, you still need to answer **what will happen differently, for whom, and how can I check?**

CircuitPR helps an AI agent review a Rust pull request. It searches for a public call that behaves differently, runs the same caller against both revisions and links the result to the code that ran. The reviewer decides whether the change fits the intended rule.

![CircuitPR ran the same empty host input before and after the change. The public API now returns EmptyHost.](docs/demos/public-replay.png)

In [rust-url #1204](https://github.com/servo/rust-url/pull/1204), CircuitPR found that `Host::parse_opaque("")` used to accept an empty domain. The new revision returns `Err(EmptyHost)`. The input `"a"` still works in both builds. A reviewer can open either source link or copy the Rust program to reproduce the example.

In [Jiff #737](https://github.com/BurntSushi/jiff/pull/737), subtracting the minimum signed duration from itself changed from `None` to `Some(0s)`. The old implementation overflowed while negating the second argument. In [regex #1394](https://github.com/rust-lang/regex/pull/1394), the generator reused one parser twice and observed a panic before the patch and a successful parse afterwards.

This Rust prototype found repeatable examples in **7 of 22 selected PRs**. [See every attempt and the blind review results](research/reviews/public-replay/README.md). Each result covers one input and build configuration. [Run a public comparison](docs/GUIDE.md#compare-public-behavior).

[Inspect five AI-generated diagrams](research/reviews/diagram-check/README.md) from real Rust changes. On a parser reuse PR a single upstream test exposed a diagram that promised success even after a failed nesting check. Try the counterexample and inspect the errors that escaped.

## Review a change

> Review this Rust PR with CircuitPR. Show me the changed decision, a concrete input and both outcomes if available. Link the relevant source and tell me what you could not check.

Start with an existing diff. No diagram to draw or commit. The prototype can show changed paths and link them to source. For supported computations it can compare behavior and produce a counterexample. A path alone does not prove that execution can reach it. An agent may need to select the function or supply observations from a separate test.

## Make the next change

> Model this rule in my project. Show me a boundary case before editing. Once I approve, generate a Rust patch, preserve my manual code and check it against the rule.

The same rule can become an executable specification. You can edit it, generate code and check later hand edits against it. Your team keeps its source, IDE and build. An AI summary alone cannot be rerun as a check.

You decide whether the rule is right. An extracted model can repeat the implementation's mistake. Checks depend on inputs, build and modeled effects. Arbitrary Rust, concurrency and deterministic execution remain open problems. We still need to [measure whether the extra view helps reviewers](docs/design/evaluation.md).

[Agent setup](docs/GUIDE.md#build-the-prototype) · [Roadmap](docs/ROADMAP.md) · [Design](docs/design/CircuitPR-v6.md) · [Related tools](research/workflow/README.md#existing-tools) · [Results](research/compiler/README.md)
