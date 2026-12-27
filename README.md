# CircuitPR

**Review a pull request through the behavior it changes. Develop a feature with your coding agent through the same diagram.**

CircuitPR is a Rust proof of concept. The goal is to reduce how much code you have to hold in your head to understand a change.

## Why keep a diagram?

A diagram drawn by hand is another document to maintain. A diagram generated from code can faithfully reproduce a mistake. And a convincing AI summary can miss a branch.

CircuitPR starts from existing Rust or a request to your agent. **You can edit the rule, generate a patch, then change the Rust by hand and check it against the rule again.** The diagram gives you something concrete to question in review and something executable to build from. You decide whether the behavior is right.

## Review a pull request

Can a task still run after shutdown? In [a Tokio PR](research/reviews/tokio/README.md), the answer depended on whether the runtime checked for shutdown before or after polling the task. A reviewer could follow that decision straight to the relevant Rust. No upfront modeling is required.

Give your coding agent this repository and a public Rust PR.

> Use CircuitPR to review [PR URL]. Show me the changed paths in a diagram and link each decision to the Rust behind it. Find an input or event sequence that makes the difference visible. Separate what you verified from what you inferred.

## Develop through the diagram

Describe the change in your own words. Have the agent propose the rule and show its consequences before it touches the implementation.

> Use CircuitPR to model this change in [project]: [desired behavior]. Show me the diagram and a boundary case. Once I approve the rule, generate the Rust patch, preserve manual implementations and check the result against the diagram.

## What can I trust today?

CircuitPR can prove agreement for selected calculations and state transitions under stated assumptions. A trace can show the order of actions without proving that a path is reachable. An example establishes only what happened on that input.

**The prototype cannot verify arbitrary Rust or guarantee deterministic execution.** Scheduling, cancellation and external services can affect the outcome. Unsupported operations and unfinished checks stay open. Whether this approach reduces review effort for people still needs testing.

[Developer guide](docs/GUIDE.md) · [Roadmap](docs/ROADMAP.md) · [Design](docs/design/CircuitPR-v6.md) · [Related tools](research/workflow/README.md#existing-tools) · [Verification results](research/compiler/README.md)
