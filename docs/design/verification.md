<a id="proof"></a>

[Design proposal · v6](CircuitPR-v6.md) · [Working prototype](../GUIDE.md) · [Previous](editing.md) · [Next](loops.md)

# 5. What a verification claim would establish

<a id="section-5-1"></a>

## 5.1. Independent paths to verification

~~~text
Diagram → rule and transition semantics ─┐
                                       ├─► check → result and witness
Code    → semantics of chosen build ──┘                   │
                                                          ▼
Diagram → interpreter ────────────────┐               replay on
                                      ├──────────► both sides
Code    → compiled implementation ───┘
~~~

The generator does not define model semantics. An erroneous ≥ → > generation must be detected even if generated and checked Rust are byte-identical. Translate the diagram into logic using its operations' semantics. Obtain the implementation from an independent analysis of the selected build. Formula types and the solver may be shared. Do not use one translation to compute both sides of the disputed operation.

The trust boundary includes operator semantics, links between the model and actual source and I/O, program extraction, translation to formulas, the solver or proof checker, and external contracts. Reports state where checking ends, such as MIR from a specific build. Agreement with a compiled binary on examples increases confidence in translation and does not prove it. The long-term goal for a stable language core is verified semantics preservation, following [Vélus](https://xavierleroy.org/publi/velus-pldi17.pdf).

<a id="section-5-2"></a>

## 5.2. A behavioral claim

Each check specifies an entry point, build `B`, input and initial-state domain `D`, permitted environment `E`, observations `O`, and the required relation. `Beh(P, x, e, O)` is the set of observable behaviors of program or specification `P` for situation `x` under environment behavior `e`. In interactive systems the environment answers requests according to common rules and history. Different requests need not receive the same response.

- **Exact correspondence** means implementation and specification behavior sets are equal for all permitted `x` and `e`. For deterministic computations, equality of the sole outcome suffices. This is the primary import query.
- **Implementation refinement** means every observable code behavior is allowed by the specification, `Beh(C) ⊆ Beh(S)`. This is useful when the specification allows multiple executions. Reverse inclusion is a separate question with its own result.
- **Structural requirement** covers required boundaries, dependencies, absence of bypasses, and specific ownership or routing properties. Check these independently of result equality.
- **Change across versions** is a separate query about when behavior changes and which observations are affected. For pure functions, seek `Obs(S₀,x) ≠ Obs(S₁,x)` on the common domain and show added and removed inputs separately. For protocols compare permitted histories in both directions. Such differences can be the purpose of a PR.

Observations include return values, errors, visible state changes, committed effects, and execution outcome. Account for panic, cancellation, blocking, and divergence where possible. For long-running systems check admissibility of finite prefixes and progress separately, stating assumptions about scheduling and environment availability. Absence of prefix errors does not establish progress.

If a new version should replace panic with a typed error, specify an explicit migration relation with permitted outcomes and effect prefixes, for example panic before sending → `Err(Overflow)` without sending. Arbitrary behavior on previously failing inputs is disallowed. Rust undefined behavior needs a separate safety argument. It cannot be treated as a convenient equal outcome.

<a id="section-5-3"></a>

## 5.3. Checking connections and composing the result

In [PROOF, §4.2 and Limitations](https://arxiv.org/html/2609.06383v1), retention of previously passing tests measures recovery quality. The authors note dependence on coverage. Their static call graph experiment covers individual repositories. In v6 every link, including a queue or RPC, needs an explicit basis for its conclusion. If only tests ran, record that fact.

1. Check that the claimed domain is nonempty and assumptions are compatible. For internal nodes prove that the caller establishes the required conditions. Mark unreachable nodes separately. For external conditions distinguish proven facts, contractual commitments, and assumptions. A conditional theorem does not establish a claim about the running system until its condition is established.
2. Check correspondence of nodes or matched regions. Substitute outputs while preserving dependencies, state, and argument relationships. Do not independently choose different values for the same result consumed twice.
3. Check the entire orchestrator, including port and result matching, errors, effects, ownership, and order. Changing `net(amount, fee) → net(fee, fee)` leaves both blocks correct and breaks the payout.
4. For mutual recursion and cyclic contract dependencies prove a common invariant with a base case and a valid induction rule. Two claims cannot be accepted merely because they cite each other.
5. Check that all reachable effects and outputs are accounted for. When a neighboring region remains unproved, try proving independence of the particular observation, checking a larger region, or justifying a sufficient contract. Show remaining dependencies explicitly.

In [CSEC, §V](https://cse.iitk.ac.in/users/isaha/Publications/Conferences/CDC13.pdf#page=7), component checking included inputs where a lower bound exceeded an upper bound. In CircuitPR check caller reachability for such an input. If reachable, show a path from the entry. Otherwise use a proven invariant. An assumption introduced solely to eliminate a counterexample does not close the check.

<a id="section-5-4"></a>

## 5.4. From formula to reproducible difference

For a deterministic pure region, the violation query has the form

~~~text
permitted input ∧ related initial states ∧ semantics of both sides
                ∧ (different outcome ∨ different value ∨ different observable state)
~~~

Definedness, reachability, completeness of translation, and termination are checked separately. For nondeterministic systems, comparing two arbitrary runs is unsound. Refuting inclusion requires a permitted history on one side with no corresponding permitted history on the other under the same conditions.

| Local result | Action |
|---|---|
| `UNSAT` | Establish that translation is exact or abstraction preserves all possible violations. Close only this obligation |
| `SAT` | Extract input, initial state, environment responses, and event order. Check reachability and replay. For an abstract state, seek a concrete prefix |
| Spurious abstract witness | Refine domain, invariant, or data relation and retry. Do not present an invented defect |
| `UNKNOWN`, tool error, or timeout | Preserve the precise reason, solved parts, and remaining claim. Try another method within budget |

Minimize an input while rechecking the same difference. Retain the original witness if reduction changes the cause. Call a witness minimal only when minimality has been established. Replay external effects in an isolated environment with recorded responses, without making actual payouts.

**When automation stops.** Return a short task for the next step, such as whether returning from a cancellation handler can perform a send. First refine the call site, reachability conditions, and effect model. Then offer to open the dependency, specify a checkable contract, run another method, or leave the question open. A condition entered by a person becomes a separate obligation. Show budget spent and the remainder of the original task. Do not require the author to write a solver-language invariant immediately.

<a id="section-5-5"></a>

## 5.5. Rust semantics

- **Arithmetic.** Model bit operations at their actual width. For ordinary `+` account for the [Cargo profile](https://doc.rust-lang.org/cargo/reference/profiles.html#overflow-checks). Test `u32::MAX + 1` on a dynamic input in builds with different overflow checks. Ensure unselected branches are not incorrectly evaluated.
- **Memory.** Use ownership information to simplify pure calculations. [Aeneas](https://arxiv.org/abs/2206.07185) demonstrates this approach. A `&Bus` can change through [interior mutability](https://doc.rust-lang.org/reference/interior-mutability.html). Model actual operations and aliases for `Cell`, `Mutex`, and atomics.
- **Low-level regions.** Specify memory, representation, ABI, ownership, modifications, and errors. Match the contract against both sides of the call. For `unsafe`, investigate combining checkers as in [Gillian-Rust and Creusot](https://arxiv.org/abs/2403.15122). Proving buffer safety still leaves call behavior to check.
- **Build.** Test `cfg` changes, name shadowing, macros with added effects, different trait implementations, hidden `Drop` calls, and `Future` cancellation. Check each differing configuration or prove the differences irrelevant to the particular claim.
