# CircuitPR design · v6

**Proposal.** Rust is the first test of a broader idea. Can a developer review an AI-generated patch, change its behavior through an executable rule and keep working after a manual refactor?

For the working prototype, see the [guide](../GUIDE.md). For current work, see the [roadmap](../ROADMAP.md). The sections below describe design goals and experiments. Proposed commands may be unavailable.

~~~text
                       change assessed by a person
     Diagram S₀ ─────────────────────────────────────────────► Diagram S₁
        ↕ pair verification                                     ↕ pair verification
       Code C₀ ─────────────────────────────────────────────► Code C₁
                           implementation change
~~~

People decide what behavior they want. The vertical checks ask whether code implements a rule in a given build. The horizontal comparison asks what changed. Agreement on both sides can still leave a harmful change for a reviewer to catch.

## Read by question

| Chapter | Question |
| --- | --- |
| 1. [Payout example](example.md) | How can the same implementation support two different future edits? |
| 2. [Executable rules](language.md) | What does a rule specify, and what remains open for a manual block? |
| 3. [Import from code](import.md) | How do we recover a useful model when the implementation looks different? |
| 4. [Editing and synchronization](editing.md) | Which edits are safe to apply after a refactor? |
| 5. [Verification](verification.md) | Which observations and assumptions define a claim? |
| 6. [Loops and input classes](loops.md) | How can a check cover more inputs without losing a difference? |
| 7. [State and concurrency](effects.md) | Which actions are observable across retries, failures and cancellation? |
| 8. [Review and editing UI](review.md) | What should a reviewer see first, and how do they get back to code? |
| 9. [Architecture and proposed CLI](architecture.md) | Where are the boundaries between extraction, proofs, editing and CI? |
| 10. [Evaluation plan](evaluation.md) | Which results would make us reconsider the design? |
| [Appendix · Worked checks](appendix.md) | What did the original examples actually establish? |

<a id="principles"></a>

## Principles

| Principle | How to check it at work |
|---|---|
| 1. People decide meaning | The tool explains a difference with an example. A change in requirements is a separate action |
| 2. Diagram and code have equal standing | Start on either side, switch editing modes twice, and obtain an ordinary buildable Rust project |
| 3. Every claim can be checked | Navigate from a result to its condition, source at the right revision, assumptions, and reproduction |
| 4. First value before migration | Open one PR, answer a behavior question, and close it without writing repository files |
| 5. Choose the representation for the task | Formula, table, graph, state machine, trace, and source preserve the selected rule, input, and context |
| 6. Preserve manual work | Edit a neighboring rule and retain manual blocks, names, layout, and comments |
| 7. Show the limits of confidence | Without opening a panel, see what remains unknown and what the conclusion depends on |
| 8. Leaving the tool remains possible | Source, tests, build, and decision history remain available after disabling CircuitPR |
| 9. Count the whole team's work | Include import time, binding repair, and waiting alongside reviewer benefit |
| 10. Voluntary return is the main adoption signal | After the pilot, people can choose their usual process without consequences for their PR |

**Target scope.** New and existing multi-file systems, optimized code, dynamic dispatch, state, loops and recursion, concurrency, asynchronous protocols, queues, transactions, FFI, and interservice interaction. Incremental onboarding lowers entry cost. Unsupported areas remain part of the assessment, including their effect on conclusions.

<a id="entry"></a>

## Three ways to start

**Open a PR.** The usual review interface offers one updated view of behavior changes. It includes a distinguishing example, source links, uncovered changes, and a detailed report. A browser suffices for an existing report. Comments remain in the PR discussion. The tool does not automatically post a warning on every line.

**Open an existing project.** Select a function in the IDE. Without a registered diagram, build a temporary model from the actual build. Show discovered connections and unknown areas first. Allow opening code, running an example, and comparing against the base. Only Accept into project creates a versioned specification and bindings for the selected area. Users can leave without migration. External dependencies and missing access are visible immediately.

**Create a system.** In an empty project, choose New rule, enter a signature and example, specify a formula or table, run the example, and connect ports. Each node can generate Rust, bind an existing symbol, or use a manually written body. Before implementation, show Model only. Simulation executes defined parts and stops when it needs an unknown result. Explicit scenario values are marked throughout the dependent trace. No placeholder implementation enters the build.

The experiences of [Infer](https://cacm.acm.org/research/scaling-static-analyses-at-facebook/), [Google](https://cacm.acm.org/research/lessons-from-building-static-analysis-tools-at-google/), and [model-driven engineering practice](https://research.monash.edu/en/publications/the-state-of-practice-in-model-driven-engineering/) motivate testing these entry points. They address feedback during review, unhelpful warnings, and models of critical system parts. CircuitPR's own usefulness still needs verification.
