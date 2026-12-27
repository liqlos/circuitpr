# CircuitPR

**An AI agent can write a patch faster than you can work out what changed. You still have to decide whether to merge it.**

Can `block_on` return a value after a panic shuts down the runtime? In a [Tokio PR](research/reviews/tokio/README.md), a separate Rust experiment showed that it could. Moving the shutdown check before the first poll changed the outcome from returning `42` to panicking. CircuitPR aims to help reviewers spot decisions like this in a large diff.

CircuitPR explores whether an executable diagram can help you review a PR and guide your AI agent through the next change. **Rust is our first test case.** We want to test the approach in other languages. Today the prototype supports Rust only.

## Does this mean rebuilding my app in a low-code editor?

No. Start with an existing PR. CircuitPR builds a view of changed paths and links decisions back to the code. You can review the diff without adding a specification to the project.

A generated summary can explain a change. CircuitPR also lets you check an executable rule against the implementation. When a rule is worth keeping, your AI agent can turn it into an executable specification. You can change the rule, generate a patch, edit the implementation by hand and check it against the rule again. Your team keeps its source files, IDE and build. You can do the whole review without drawing a block.

## Two things to ask your AI agent

Give your agent this repository and ask it to follow the [setup guide](docs/GUIDE.md#build-the-prototype). It can open a local review report without building the PR itself.

**Review a public Rust PR**

> Use CircuitPR to review [PR URL]. Show me the decision that changed, where it lives in Rust and a scenario that would expose the difference. Tell me which parts you could verify.

**Develop a feature**

> Use CircuitPR to model [desired behavior] in [project]. Show me the diagram and a boundary case before editing code. Once I approve the rule, generate the Rust patch, preserve manual implementations and check the result.

## What can I trust?

You decide whether the rule is right. A diagram extracted from code can repeat the same mistake. The verifier can establish agreement for selected calculations and state transitions under stated assumptions.

A trace alone cannot prove a path is reachable. **The prototype cannot fully verify arbitrary Rust or guarantee deterministic execution.** Scheduling, cancellation and external effects can change outcomes. An open check means the evidence is incomplete. We still need to [test with developers](docs/design/evaluation.md) whether the time saved in review outweighs setup and maintenance.

[Developer guide](docs/GUIDE.md) · [Roadmap](docs/ROADMAP.md) · [Design](docs/design/CircuitPR-v6.md) · [Related tools](research/workflow/README.md#existing-tools) · [Verification results](research/compiler/README.md)
