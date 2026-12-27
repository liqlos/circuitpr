# CircuitPR

**See what a pull request changes in a behavior diagram. Use that diagram to develop the next change with your coding agent.**

CircuitPR is a Rust proof of concept. The goal is to reduce how much code you have to hold in your head to understand a change.

## Why keep a diagram?

A hand-drawn diagram needs maintenance. A diagram generated from code can faithfully reproduce a mistake. An AI summary can miss a branch. Even a code generator leaves a question after the first manual edit. Does the implementation still follow the rule?

CircuitPR starts from existing Rust or a request to your agent. **You can edit the rule, generate a patch, then change the Rust by hand and check it against the rule again.** CircuitPR checks correspondence for the parts it understands. You decide whether the behavior is right.

## Review a pull request

Can a task still run after shutdown? In [a Tokio PR](research/reviews/tokio/README.md), the answer depended on whether the runtime checked for shutdown before or after polling the task. CircuitPR can show the changed paths in a local HTML report and take you from a decision to the relevant Rust. You can start without a specification.

Give your coding agent this repository and a public Rust PR.

> Use CircuitPR to review [PR URL]. Show me the changed paths in a diagram and link each decision to the Rust behind it. Find an input or event sequence that makes the difference visible. Separate what you verified from what you inferred.

## Develop through the diagram

Describe the change in your own words. Your agent can propose an executable rule. Inspect it in the local studio, ask for a revision or edit it yourself.

> Use CircuitPR to model this change in [project]: [desired behavior]. Show me the diagram and a boundary case. Once I approve the rule, generate the Rust patch, preserve manual implementations and check the result against the diagram.

## What can I trust today?

CircuitPR can prove agreement for selected integer and Boolean calculations and state transitions under stated assumptions. A trace can show the order of actions without proving that a path is reachable. An example establishes only what happened on that input.

**The prototype cannot verify arbitrary Rust or guarantee deterministic execution.** Scheduling, cancellation and external services can affect the outcome. An open check means the evidence is incomplete. It tells you neither that the code matches nor that it differs. Whether this approach reduces review effort for people still needs testing.

[Developer guide](docs/GUIDE.md) · [Roadmap](docs/ROADMAP.md) · [Design](docs/design/CircuitPR-v6.md) · [Related tools](research/workflow/README.md#existing-tools) · [Verification results](research/compiler/README.md)
