# Can we detect mistakes in generated behavior diagrams?

Keep this pilot for comparison with the next independent representation. The protocol predates the first diagram.

Five Rust PR heads covering argument precedence, variable-height list navigation, a table delimiter state machine, URL authority handling and stateful regular expression parsing. Use existing upstream tests. Keep test inputs and all resulting traces hidden from diagram generators. A missing build, empty trace or uncovered action stays open. Use a single project-independent event language and checker. No PR-specific assertions in the checker or input generator. The base revision provides diff context. This experiment tests a diagram against the head.

Record statement **entry** with source offsets in functions touched by the PR. Instrumented code must pass the same selected upstream tests as the original. A test execution gives one ordered trace for the selected region. Test selection uses the existing Cargo harness and upstream suite names. A diagram author gets code, a patch and the static event key. It can select events, combine them into named phases and propose the order and alternatives in the format below. Each proposed phase means execution visited its source sites. The checker verifies visible order and occurrence. It cannot infer arbitrary English predicates, whether a call succeeded or a write persisted.

## Blinding and scoring

Use [the author contract](author.md). Authors see the selected head functions and implementation diff with numeric source IDs. They may inspect the static inventory. They get no execution data, project-specific harness or mutation key. Include every author attempt. Restrict traces to the vocabulary declared by the author and freeze that boundary for the variants. A meaningful variant omitting a step must keep the step observable. No tester may choose paths based on which ones trigger the mutations.

For each diagram retain the original and a presentation-only control that renames a phase. Deliberately damage three operational claims by dropping a relevant action, reversing two actions, and changing a branch or loop condition (e.g. make a conditional action mandatory). Add a fourth fault by lying only in natural language. Design mutations from source and the generated diagrams without consulting trace values. Record targets before execution. Shuffle opaque packets. The checker receives a fixed observation alphabet, an executable diagram and the recorded test paths. Keep the assignment key outside. Credits require a concrete test path accepted by the original and rejected by the variant. Report pre-existing problems separately. A missing trigger stays open. Blind negative controls must retain their outcomes. A caption alone has no executable consequence. Keep these errors in the overall denominator.

Build both clean and instrumented PR heads using the same upstream suites. Compare pass counts and recheck stable traces of distinguishing tests. The original base is context, no equivalence claim spans revisions. Tests may execute internal APIs. No proof of public reachability is inferred from a unit test. Keep Rust build inputs and raw captures under ignored .tools/diagram-check.

## Follow-up protocol

The first results warranted two separate checks. Do not add them to the frozen scores.

1. The trace language cannot read natural language. Give four independent Luna Low readers source, an exact source anchor and a single caption. Each sees one caption per project in [two mixed packets](audit.py), replicated twice. Keep surrounding execution data and the other wording hidden. Require a correct contradicts verdict with a supporting source operation to flag a seeded caption. Record unsupported verdicts and false alarms on original labels. This is a static opinion.
2. Test overpermissiveness using an unordered diagram that preserves the alphabet and one that adds a feasible-looking alternative. Keep each original path available. Report failure to refute an overbroad diagram separately. Positive executions alone cannot disprove pure language enlargement.
