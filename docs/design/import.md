<a id="lift"></a>

[Design proposal · v6](CircuitPR-v6.md) · [Working prototype](../GUIDE.md) · [Previous](language.md) · [Next](editing.md)

# 3. Recovering a specification from an existing project

<a id="section-3-1"></a>

## 3.1. Separate behavior recovery from finding a useful representation

In [CoCompiler, §4.2 and §5](https://arxiv.org/pdf/2510.00210#page=9), renaming a variable or reordering function declarations could break lifting. Users found generated diagrams harder than handwritten ones. Producing a polished model immediately can lose details, while displaying every machine operation overloads the reader.

**v6 hypothesis.** First represent actual execution. Then search for several explanations of the computation, check each against the original semantics, and choose the one most stable under editing. Expanding a rule down to its implementation must remain possible.

1. **Capture the actual configuration.** For each target build obtain resolved types, calls, trait implementations, expanded macros, active `cfg`, generated code, and source locations. Bind them to Cargo package, target, profile, panic and overflow settings. Account separately for dynamic dispatch, callbacks, and entry points from other processes.
2. **Build the execution model.** Obtain data and control flow, memory reads and writes, interruption points, calls, and observable events from the compiler's typed representation. Retain links to source syntax for local edits. Evaluate [Charon](https://arxiv.org/abs/2410.18042) on real packages first. Check what information is lost in MIR conversion and where direct MIR access is needed. Use `syn` for text and early diagnostics.
3. **Find stable boundaries.** Start from outputs, state changes, transactions, and interactions. Trace dependencies backward. A rule-to-code mapping can have multiple regions on each side. One function may implement several rules, and one action may span tasks and processes.
4. **Normalize with justification.** Resolve names and scopes, normalize temporary values, comparisons, and pure expressions. Reordering actions, removing checks, changing arithmetic, and combining operations require their own applicability conditions. Preserve reverse source mappings and check the final candidate against the original execution model.
5. **Propose structure.** Start with the accepted diagram, then try reversible patterns, expression synthesis, trace alignment, and agent proposals. Find a distinguishing input when candidates differ now. When they agree, examine future edits under [§3.3](import.md#section-3-3).
6. **Check completeness.** For each entry point, match computations and transitions affecting observations. An omitted branch needs proof of unreachability or irrelevance, including panic and nontermination. Otherwise it remains a visible verification task.

In [LLMLift, §3.2](https://arxiv.org/pdf/2406.03003#page=5), direct translation led the model to invent nonexistent DSL functions. A CircuitPR agent receives the real typed operation catalog, local context, and valid references. It returns a checkable model edit or mapping hypothesis. An unknown operator produces a type diagnostic. Empty stubs are disallowed.

<a id="section-3-2"></a>

## 3.2. When structures differ substantially

[CSEC, §§III–V](https://cse.iitk.ac.in/users/isaha/Publications/Conferences/CDC13.pdf#page=4) used call graph isomorphism for matching. A pair in a Toyota module with 24 functions took under 20 ms. Statically bounded loops were unrolled. That timing applies to the specific experiment.

Matching graphs accelerate search. When they differ:

- For an extracted or inlined function, expand the local region to common inputs and outputs and compare it as a whole, as with `quote` in [§1](example.md).
- For fused loops, filters, and batches, seek intermediate points where processed data and accumulated results correspond ([§6](loops.md)).
- For asynchronous operations, match causally related events and commit points ([§7](effects.md)). Several physical steps may implement one logical action.
- If local correspondence fails, expand to the nearest common boundary. Retain the result for that region if confirmed. Inner nodes do not inherit its status without separate checks.

**Control case.** Two implementations return the same number, one using a common tariff calculation and the other duplicating it. Both can prove the result claim. The requirement that all payouts use the common component is checked separately against structure and actual calls. Distinguish logical dependencies from promises about physical routing.

<a id="section-3-3"></a>

## 3.3. Find ambiguous edits and choose a useful abstraction

**Separate observed behavior from assumed parameter relationships.** In [§1.4](example.md#section-1-4) two literals of 15 000 can be independent parameters or two uses of one parameter. On import, collect candidates from data flow, named constants, repeated conditions, tests, and history. Record the source of each proposed link. Equal literals or names alone do not justify linking them. An explicit diagram link already records a decision.

**Checking a proposed edit**

1. Check each candidate against the current implementation. Separate matching, refuted, and unchecked alternatives.
2. Apply the same proposed edit `δ` to suitable candidates. During import, probe nearby values, boundaries, units, order, rounding, retry counts, and expiry. These probes leave the project unchanged.
3. Seek a permitted input or history where `Obs(A after δ) ≠ Obs(B after δ)`. Account separately for applicability, errors, effects, and structural requirements. If a difference exists, show a short example and alternative patches. For three or more candidates, choose examples that separate the remaining alternatives and group identical answers.
4. Ask for a choice only when the concrete edit has a material ambiguity. Without sufficient grounds, avoid the disputed replacement. On timeout, show the assumed links and allow explicit rules or manual Rust edits. Do not claim exhaustive search when only known candidates were examined.
5. Store the decision in the model, such as a reference to a parameter in place of a second literal. Future edits use it. Renaming a variable does not invalidate it. If its supporting branch or contract changes, show the concrete difference again.

**Quality of explanation.** Compare several valid representations of a region. Exclude candidates that lose effects or violate accepted boundaries. Prefer preserved manual links and a smaller scope for typical edits. On history available before the revision, measure how many rules must be read and edited, how many unrelated nodes change, and where users need source. Compare a single opaque block with a full operation tree. Compactness has no benefit if people cannot explain behavior or make the next edit.
