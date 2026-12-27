<a id="loops"></a>

[Design proposal · v6](CircuitPR-v6.md) · [Working prototype](../GUIDE.md) · [Previous](verification.md) · [Next](effects.md)

# 6. Loops, large input spaces, and open regions

<a id="section-6-1"></a>

## 6.1. Align work already performed

In [KestRel, §§5.3–5.4](https://arxiv.org/pdf/2404.08106#page=19), difficult examples included skipped iterations and loop unrolling into blocks. They required synthesizing new conditions. Finding an invariant was difficult even after alignment.

**v6 hypothesis.** Align by data already processed and obligations still pending. One side can advance several steps while the other takes one. Matching iteration numbers is a simple special case.

| Transformation | State relation | How to break an incorrect proof |
|---|---|---|
| `while` → `fold` | Read prefix, result, remaining sequence | Advance index by 2 with the same body |
| Elementwise → pairs or blocks | Block contents, accumulator after the block, unprocessed tail | Skip the last element of an odd-length input |
| Filter → skipped iterations | Number of consumed elements and accepted ID sequence | Remove an iteration with an effect or panic |
| Two passes → one | Intermediate sequence as a logical value, dependencies, effect timing | Move a write past a possible early exit |
| Sorting or deduplication | Matching instances, multiplicities, order of equal priorities, window boundary | Swap two requests of equal priority |
| Recursion → explicit stack | Pending continuations and partial results | Lose a continuation on error |

Choose alignment points from data flow and several traces. Propose a relation `R` between states. Prove initial correspondence, coverage of permitted transitions, preservation of `R`, agreement of outputs and effects, and absence of infinite internal waiting when progress is required. For exact correspondence check both directions. Steps taken by only one side require a decreasing measure or another progress argument. Early exits and block tails belong in the proof.

**Example.** Let `⊕` be saturating `u32` addition. For a pair of elements check `(a ⊕ b) ⊕ c = a ⊕ (b ⊕ c)`. Then show both loops consume corresponding elements once, agree on empty input and tail, and terminate. Replacing the inner `⊕` with wrapping addition gives different results for `a = 0, b = u32::MAX, c = 1`. The law does not extend to signed saturation. For `i8`, the triple `127, 1, −1` gives 126 and 127.

**An invariant counterexample may be unreachable.** Two `u32` counters start at zero. One always adds 2 modulo the word size, the other adds 2 on even states and 1 on odd states. Equality alone fails at `(1,1)`. Strengthening it to `a = b ∧ a mod 2 = 0` proves the step. Do not present `(1,1)` as a real execution difference.

On failure, try another grouping of steps, refine the invariant using the spurious witness, and use library operation contracts. These transformations occur in the proof model without editing source. [Kani](https://model-checking.github.io/kani/reference/experimental/loop-contracts.html) independently checks some invariants and decreases measures. Check support for the specific loop and modified memory in the installed version. Exporting a `loop_invariant` attribute alone proves nothing.

<a id="section-6-2"></a>

## 6.2. Reduce uncertainty while preserving the original question

If the entire domain `D` cannot be proved in one query, retain a partition by meaningful conditions. Each part has its own result. Separate a final partial block, requests after timeout, or values where precision can be lost. Check coverage of `D`, disjointness, and nonemptiness of the listed parts for a valid partition. Avoid duplicating proofs for shared dependencies.

~~~text
D = proven regions ∪ regions with proven differences ∪ remainder
~~~

For a deterministic pair one reproduced difference refutes general equality but characterizes only one point. For a nondeterministic pair use the incompatible-history requirement from [§5.4](verification.md#section-5-4). To claim a difference over an interval, prove it throughout the interval and check both boundaries.

If an external call's result is unknown on the remaining branch, consider all permitted values while preserving dependencies, and try to prove independence of the observation. If dependencies matter, identify the required property of the call and pass a separate task to its implementation or caller.

**Payout example.** The payout amount is determined before provider selection. Even with an unknown send result, the amount formula can be proved if sending cannot affect its calculation. The claim that a second attempt cannot debit again requires the provider contract and proof that the key survives retries. Both tasks remain in the report.

<a id="section-6-3"></a>

## 6.3. Searching for differences complements proof

Concolic search inverts a condition while retaining earlier constraints. Use coverage of both versions, pairs of transitions, boundary values, state history, and differences in intermediate computations. After visiting every branch, continue seeking values that differ in result. Within a known path, directly solve for the same path conditions and different observations.

For `sum(x & 15)` in wrapping `u8` and `u16` accumulators, both cast to `u16` on output, eighteen ones produce 18 in both. Eighteen values of 15 produce 14 and 270. Length and branch directions match. Grouping repetitions as 0/1/2/many helps prioritize tests. It does not establish equivalence within a group.

[PASDA](https://arxiv.org/abs/2311.08071) uses heuristic classification for unresolved parts. It made mistakes on control pairs. In v6 heuristics select the next experiment. Report branch statistics, number of distinct signatures, length exhaustively checked, and number of runs separately. The set of discovered signatures has no known denominator until completeness is proved.

<a id="classes"></a>

<a id="section-6-4"></a>

## 6.4. Checking an entire input class

**For `quote`, first solve over the whole `u32` domain.** The width of `x` is fixed and its value free. If the difference boundary is unknown, ask the solver for any `x` with different tuples. Here it returns 5 000 000. Exclude that point and query again. `unsat` establishes that there are no other differences in the formulas. For a large domain seek a general condition without enumerating points.

If the hypothesis is that the versions differ exactly at `x = 5 000 000`, check it with one counterexample query. With `unsat` and a correct translation it holds for all inputs. Exhaustive enumeration in the [appendix](appendix.md) independently checks this example in native Rust. Routine PR checks do not require it.

If a single query is too expensive or an explanation is needed, partition the domain. The following combines boundaries of both implementations before and after the [§1.2](example.md#section-1-2) edit. Quota and other requests remain outside this observation.

| Amount `x`, inclusive | `(fee, net)` before | `(fee, net)` after | Input count |
|---|---|---|---:|
| 0…14 999 | `(x, 0)` | `(x, 0)` | 15 000 |
| 15 000…4 999 999 | `(15 000, x − 15 000)` | same | 4 985 000 |
| 5 000 000 | `(10 000, 4 990 000)` | `(15 000, 4 985 000)` | 1 |
| 5 000 001…4 294 967 295 | `(10 000, x − 10 000)` | same | 4 289 967 295 |

In the first row the fee varies with each input. The answer to the equality question remains constant. For the second row, substitution and defined subtraction over the interval suffice. The singleton needs exact evaluation. Total: 4 294 967 296. Four arbitrary runs do not justify the table.

**When one representative suffices.** Fix the predicate `P`, such as equality of all observable results for a deterministic pair. For class `K` and representative `r ∈ K`, require `∀x ∈ K. P(x) = P(r)`. Symmetry or preservation of relevant features can establish it. Often proving `P` directly over the class is cheaper. Identical branch coverage is a useful search group. Overflow, rounding, or different quota state can change results within it.

**Algorithm for specification/code pairs and revision comparison**

1. Fix the domain and observations under [§5.2](verification.md#section-5-2). Remove inputs and computations only after proving they cannot influence the result, including failures and termination. For one payout, provider data may be irrelevant. For a second request, the balance after the first and ordering matter.
2. Try the general formula first. If necessary split on conditions from **both** sides, possible overflow points, and relations among inputs and state. Extract reachable combinations as needed instead of taking the Cartesian product of all intervals. For quota, the useful boundary is `net ≤ remaining`, which moves with the second parameter.
3. For candidate `K`, establish reachability. Check `D ∧ K ∧ ¬P`. If unsatisfiable, equality holds in `K`. If there is a witness, replay it. To mark the whole class as different, separately establish unsatisfiability of `D ∧ K ∧ P`. Split mixed regions or leave the remainder open when time runs out.
4. Check unsatisfiability of `D ∧ ¬(K₁ ∨ … ∨ Kₙ)` and disjointness of summed parts. A change in boundary, type, or observation requires revisiting these grounds. If classes grow rapidly, merge regions with the same proven continuation or use the invariant in [§6.1](loops.md#section-6-1). Failed partitioning does not reduce the original task.
5. Show the region formula, input count when known, and a concrete example. 12 001…14 999 with an example at 14 000 is more useful than 2 999 rows. On Check more, suggest an unexplored region or another kind of error first.

In [Partition-Based Regression Verification, fig. 2 and definition 1](https://mboehme.github.io/paper/ICSE13.pdf#page=2), tests at −1 and 1 cover all paths of both versions but miss another difference at 0. For protocols the domain includes history and environment. For nondeterminism use the relation between sets in [§5.2](verification.md#section-5-2). Comparing two random outcomes is unsuitable.

<a id="section-6-5"></a>

## 6.5. Avoid reanalyzing the entire project for every edit

**Retain common computation.** If the quota rule is unchanged and depends only on amount and balance, represent it by a single unexpanded function `Q(net, remaining)`. Equal arguments produce equal results. This can close unchanged regions immediately. At 5 000 000 amounts differ, so common `Q` alone does not establish equality. Expand the `net ≤ remaining` condition and balance update. Recover the second-request example from [§1.3](example.md#section-1-3).

**Check for missing inputs.** If `Q` also reads a daily limit from the database, two calls with the same net and balance can differ. Include state versions, possible errors, read ordering, and effects in the relation, or abandon the reduction. Matching text or names is insufficient. For a changed body, prove the required contract under [§9.3](architecture.md#section-9-3).

**Refine at the difference.** Suppose abstract `Q` rejected a request whose amount exactly matched the remaining quota. Check whether this combination can occur in actual code. If `≤` rules out rejection, add precisely that constraint and retry. Until concretization is justified, present the example as a question. If refinement fails to converge, retain the unchecked region and cost.

This combines [ARDiff, §§1–2](https://people.ece.ubc.ca/mjulia/publications/ARDiff_2020.pdf) on shared descriptions of unchanged code with [CEGAR, pp. 1–3](https://web.stanford.edu/class/cs357/cegar.pdf) on refinement from spurious counterexamples. To prove absence of differences, the abstraction must include every concrete violation. Bounded loop unwinding retains its bound.
