# CircuitPR

An AI agent can change a dozen files in minutes. As the reviewer, you still need to answer **what will happen differently, for whom, and how can I check?**

Consider a [DataFusion change](research/reviews/physical/README.md#when-the-optimizer-replaces-a-query-result). Ten rows each match twice after a join. The old optimizer replaces a sum with the constant **10**. The new plan computes **20**. A separate native experiment reproduced that difference. CircuitPR's own proof for the selected planner function remains open.

CircuitPR is a proof of concept for bringing that kind of evidence into a pull request. **Rust is the first experiment and the only language supported for executable models today.**

## Review a change

> Review this Rust PR with CircuitPR. Show me the changed decision, a concrete input and both outcomes if available. Link the relevant source and tell me what you could not check.

Start with an existing diff. No diagram to draw or commit. The prototype can show changed paths and link them to source. For supported computations it can compare behavior and produce a counterexample. A path alone does not prove that execution can reach it. An agent may need to select the function or supply observations from a separate test.

## Make the next change

> Model this rule in my project. Show me a boundary case before editing. Once I approve, generate a Rust patch, preserve my manual code and check it against the rule.

The same rule can become an executable specification. You can edit it, generate code and check later hand edits against it. Your team keeps its source, IDE and build. An AI summary alone cannot be rerun as a check.

You decide whether the rule is right. An extracted model can repeat the implementation's mistake. Checks depend on inputs, build and modeled effects. Arbitrary Rust, concurrency and deterministic execution remain open problems. We still need to [measure whether the extra view helps reviewers](docs/design/evaluation.md).

[Agent setup](docs/GUIDE.md#build-the-prototype) · [Roadmap](docs/ROADMAP.md) · [Design](docs/design/CircuitPR-v6.md) · [Related tools](research/workflow/README.md#existing-tools) · [Results](research/compiler/README.md)
