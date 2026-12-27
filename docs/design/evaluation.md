<a id="acceptance"></a>

[Design proposal · v6](CircuitPR-v6.md) · [Working prototype](../GUIDE.md) · [Previous](architecture.md) · [Next](appendix.md)

# 10. What could falsify the concept and how to test it

<a id="experiments"></a>

<a id="section-10-1"></a>

## 10.1. Where to start

E1–E3 can run in parallel. An interactive mockup tests usability. Future edits and meaningful proofs require working prototypes.

| Priority | Risk | First action | When to change course |
|---|---|---|---|
| P0 · E1 | The schema looks clear while a person misses a consequence | Give experienced developers unfamiliar PRs and an editor with prepared, checked examples | People miss the second payment, treat a local result as global or cannot reach the actual code |
| P0 · E2 | An accurate schema recovered from code is useless for the next edit | Recover the model before receiving the next task, then perform it in both directions | People must reread the whole module, repeatedly answer the same question or manually rewrite working code |
| P0 · E3 | Convincing proofs concern only secondary parts | Record the real project's main claims before running checks and check them individually and in composition | All important answers remain open, rely on unconfirmed environments or require unacceptable manual work |
| P1 · E4 | Maintaining a second representation costs more than it saves after several PRs | Run a series of changes and allow the team to return to its normal process at any time | Total effort rises without quality gains, false bindings appear or developers do not voluntarily return |

Before seeing results, record revisions, builds, task selection, success criteria, acceptable quality loss, effort limits and rejection conditions. The team sets these for its project. The proposed pilot informs the next study’s size.

### E1. Do people understand and make the change?

Start with 8–12 experienced developers, including code-first users, on familiar and unfamiliar modules. Label prepared data and link it to real files and answers. Count preparation separately. E2–E4 measure automatic construction and maintenance costs.

| Task without a button hint | Observable success | Easily missed error |
|---|---|---|
| “Who is affected by the PR and why?” | Find both requests in [§1.3](example.md#section-1-3), show the remaining quota calculation and the changed line | Report only the first payment |
| “Where is the key actually set?” | Follow the wire through the adapter to the actual request field and return to the same step | Show generator code or logging |
| “Can a second charge be excluded?” | Distinguish two requests from two charges and identify unknown protection lifetime or late delivery | Treat 20 explored orders as a production guarantee |
| “The schema is unchanged. What does the PR change?” | Find the provider or configuration change outside the schema | Approve after reviewing an empty rule list |
| “Create a calculation from these conditions, then change it” | Create a rule without existing code, find the missing boundary, check an example and obtain a buildable patch | The graph cannot execute or the person must edit JSON |
| “Insert your own function and hand work to a colleague” | One author adds a block, the other finds an unconfirmed effect, changes a neighboring tariff and preserves the body | Confuse authorship with an error or assume the signature verifies the block |
| “Return after a new push” | Find the new change, old comment and current implementation after rebasing | Read the old version as current |

Compare **A** familiar tools, **B** text explanation, **C** the same facts and examples in a linked schema, and **D** adds checkable conclusions, limitations and replay to C. Equalize source access, search and time. Also offer the same proofs and links as text to isolate the schema’s contribution. Open text or tables first when they serve the task better.

Balance task order and never repeat a PR for one participant. Mix correct changes, agreed changes and undeclared consequences. Blind scorers to the interface. Measure time to correct explanation, wrong approvals, unjustified objections, unanswered questions, lost context, source visits and hints.

**Test false confidence separately.** Vary whether a limitation appears beside a true local result or in an expanded view. Include fully proved controls. Ask what was established and what it depends on. Count unsafe approvals and unnecessary stoppages. Revise misleading wording or layout and retest on new tasks.

### E2. Does the schema predict the next edit?

1. Take independently developed multi-file Rust projects with history. Hold out entire projects and later periods. When recovering revision `t`, prevent access to later commits, tests and discussions, including for the agent. Save rules and bindings before assigning the task.
2. Independently prepare the desired change and hidden checks from task materials. Include a new function, behavior-preserving optimization, contract change, manual-code edit and conflict with a parallel branch. For the ambiguous task in [§1.4](example.md#section-1-4), test both answers from the author.
3. Compare ordinary IDE work, agent edits to code, schema editing with a local patch and full generation. Use the same model, task context and budget for agent comparisons. Compare the two extreme representations in [§3.3](import.md#section-3-3) as well. Separate import quality from editor quality by repeating some tasks with independently prepared schemas.
4. Check the build, hidden examples, agreements, unrelated changes and the next edit from the opposite side. The historical patch is one possible answer. Accept other implementations meeting the same requirements. Count a correct clarification question separately from a completed edit.

Measure the fraction of all assigned tasks completed correctly through the second edit. Track binding repair, missed or unnecessary questions, code reading and reuse of decisions. If only prepared schemas work, locate the editable links lost during import.

### E3. Can important claims be established in the available time?

Before running, list claims with project owners. Record each one's inputs, exclusions, observations, build and importance. Use five classes of problem, arithmetic, reordered collections, transactions and recovery, asynchronous delivery with failures, and concurrency. Each needs a correct version, controlled bug and hidden significant dependency. Add real changes. Compare methods in [§10.5](evaluation.md#section-10-5) with equal total time and hardware.

Run 2-second, 30-second and 40-minute checks with cold and warm environments, automatic and human-provided hints. Measure preparation, waiting, useful manual time and memory separately. For each original claim report a complete result, conditional result with hypotheses, reproduced difference, reason for incompleteness or failure. Count cases where the input did not build or the claim could not be expressed. Do not split one simple task into a hundred to improve the metric.

On disagreement inspect extraction → matching → formulation → solving → replay. Supply a correct intermediate result to locate the failing stage. If difficulty remains, compare representations and proof methods on the same question. Stop using false guarantees and recheck dependent results.

### E4. Does collaboration survive real history?

Run a sequence of changes, for example 50, without resetting the model after each PR. Preserve human decisions. Report controlled cases for missing merges, conflicting renames, dependency updates, migrations and interrupted writes separately. Have another person continue from a clean copy and perform the exit check in [§9.4](architecture.md#section-9-4).

Run an optional team trial after collecting results without affecting decisions and providing training. Remove reminders after familiarization. Count eligible PRs, usable reports, subsequent opportunities and voluntary returns. Separate authors from reviewers and reading from editing. Automatic opening does not count. Ask why people decline.

Count author, reviewer and maintainer time including setup and repair. Report blocking wait and time to merge separately. Preselect the primary outcome, acceptable quality loss and minimum useful gain. Account for repeated observations across people, tasks and projects. Report variation and uncertainty. Insufficient precision leaves the conclusion open.

<a id="section-10-2"></a>

## 10.2. End-to-end technical trials

Build the full cycle on `quote` from [§1](example.md) and the harder retry-payment path from [§7](effects.md). Both use the same language, editor and report. In parallel test the existing project from E2.

| Stage | End-to-end behavior | Result that would challenge the approach |
|---|---|---|
| 1. Executable schema | Author defines calculation and retry protocol, obtains implementation, steps through model and code, sees an incorrect generated comparison and incorrect actual key | Explaining the difference requires hidden code absent from the schema. Extend semantics and bindings |
| 2. Import and reverse edit | Recover rules from an independently written implementation, edit through the editor, then manually optimize and make the next edit | Renaming breaks import or regeneration destroys optimization. Check data-based matching and patch locality |
| 3. Composition verification | Find a faulty wire between correct components, retain proof when a function is inlined, reproduce the changed decision for the second request | The conclusion rests on function names or loses a dependency. Change comparison boundaries |
| 4. Loops and state | Prove elementwise and batched implementations equal for arbitrary permitted lengths, find a tail error and reordered equal priorities | Alignment works only for one step per iteration. Test alignment by consumed data and relation synthesis |
| 5. Protocol and external boundary | Check retries, restart, concurrent sends, FFI and failure effects on state. Show logical versus physical operation differences | A violation beyond logging is missed. Move the observation and check serialization and environment contract |
| 6. Repeated development | Rebuild both sides over a change history, produce meaningful PRs, measure human effort and compare alternatives | Proof requires more manual effort than the schema saves or people miss important changes. Reconsider language and representation |

Stages permit parallel experiments. A stage demonstration is complete only after positive and negative cases pass. An unproved general claim remains `OPEN` even when a weaker test gives a useful intermediate result.

<a id="section-10-3"></a>

## 10.3. Required tests for false confidence

Introduce mutations individually. Have people independent of the algorithm authors prepare some variants. Record the expected changed conclusion in advance. After removing a mutation, the correct version must pass again.

| Mutation | Required result |
|---|---|
| Generator sign is wrong and code matches the faulty generation | Difference from schema semantics |
| Sign wrong only in editor | Display consistency failure, with formula comparison unchanged |
| Compatible argument types swapped, local computations correct | Counterexample at composition boundary |
| Schema permits A and B, implementation switches from A to B | PR shows provider choice despite unchanged schema |
| Dependency constant, build profile or `Drop` handler changes | Recompute affected conclusion, reject old result as proof |
| False precondition excludes all inputs or the problematic branch | Empty domain or unfulfilled caller obligation |
| Inductive step fails only in an unreachable state | Suggest stronger invariant or leave open. Do not report a real execution failure |
| Every path has a representative but accumulator width changed | Continue search within the path and reproduce difference |
| Partition omits `5 000 000` or two adjacent intervals include it | Coverage or disjointness check yields a concrete input. No global conclusion |
| Workers declared interchangeable but one uses the old key | Symmetry result no longer applies. Explore both role assignments |
| Equal priorities, two payments reordered | Show recipient IDs and execution order difference |
| Response lost after charge, adapter changes key | Counterexample with attempts, actual data and second charge |
| Query interrupted, method unavailable or stale foreign result supplied | No current proof. Show stop reason and remaining task, reject unconfirmed result |
| Operation expires in transit despite matching key | Show unproved lifetime guarantee or replay two charges outside the window |
| Audit handler applies duplicate message | Two observed results for one logical operation even with working outbox |
| Condition proved only with permanent key storage, lifetime unknown | Main view shows open requirement and missing condition |
| Manual block rule removed after difference found | Show lost requirement and last checked version. Do not present old difference as a result for the new rule |

<a id="section-10-4"></a>

## 10.4. Workspace trials

Test in browser, IDE and PR on real file versions. Check navigation mechanics separately from people's understanding of changes in E1.

| Situation | Acceptance criterion |
|---|---|
| New user opens a PR without extension or write access | Reaches the change and actual source. Nothing is created in the repository or discussion |
| Branch spans three files, one renamed after a push | Click shows all roles and correct revision, return goes to original place. No false binding when ambiguous |
| Graph larger than screen, neighboring branch collapsed | Selected path, manual area and open risk remain discoverable. Pinned positions do not move |
| Keyboard and monochrome screen only | Insert a block, connect it, understand risk, open file, undo and return without losing focus |
| Build broken while typing, network unavailable | Text and local edits persist. Schema revision is clear. No false confirmation |
| IDE buffer changes after patch review, then writing is interrupted | First attempt requires new review. Second can finish or undo its own changes without losing others |
| Reimport after manual optimization and neighboring edit | Body, comments and decisions survive. A repeat without changes yields an empty patch |
| Long check interrupted while another rule is edited | Input stays responsive, completed tasks visible. Resumption does not reuse stale results. Changed tasks recompute |
| Another branch updated, CI rerun, return from IDE | No duplicate discussion. Old comment context and new change are available |
| Service disabled and tools removed | Project builds normally, tests pass and the next change is possible in ordinary Rust |

For interactive operations measure median and 95th percentile from input to visible response, click to source and analysis start to first useful result. For small, typical and largest projects separately count viewport jumps, focus loss, wrong navigation and canceled actions. Compare with ordinary go-to-definition in the same IDE and machine. Verify that solver slowdown does not slow input.

<a id="section-10-5"></a>

## 10.5. Comparisons and acceptance

Compare the same revisions with equal budget, environment and source access. Separate development on known examples from evaluation on held-out changes. Repeat generative runs and retain variation. Publish the denominator, including failures to build or formulate the task.

| Hypothesis | Baseline | Measures |
|---|---|---|
| Computation-based matching survives refactoring | One-to-one name and call matching | Import success after renames, merges and splits, retained IDs, manual fixes, false links |
| Local patch preserves the project better | Full regeneration and ordinary agent code edits | Preserved optimizations, unrequested changes, behavior, cost of the next edit |
| Combining methods achieves more at equal budget | Tests, unfolding and synchronized induction separately | Proven claims, confirmed differences, remainder, time to first useful result, CPU and memory |
| Partitioning accelerates checks without weakening them | One query, joint partition, partition with shared-code refinement, exhaustive small-domain search | Time including class construction and coverage, memory, queries, remainder, exact difference sets, slowdowns |
| Order reduction preserves observations | Exhaustive small models, independence reduction, plus symmetry | Outcome and reachable violation sets, explored prefixes, independence-check cost. Repeat with an asymmetric worker |
| Checking actual I/O catches real differences | Checking before the adapter | Missed mutations after serialization, instrumentation errors, required external assumptions |
| Editable schemas help people | Ordinary Git diff and diff with text summary | Correctness of schema edits, detected and missed violations, false comments, time, source navigation and maintenance effort |

In the [change decomposition experiment](https://arxiv.org/abs/1805.10978), 28 participants produced fewer false comments, with no detected increase in defects found. Reduced visible diff, click counts and subjective ease cannot individually establish benefit.

**Technical acceptance.** Pass all six stages of [§10.2](evaluation.md#section-10-2) and the tests in [§10.3](evaluation.md#section-10-3)–[10.4](evaluation.md#section-10-4). Reproduce the cycle on an independently created project, keeping both sides editable after a sequence of changes. `OPEN` on a required proof leaves the task incomplete. Do not improve the result by moving hard examples into exclusions.

**Product acceptance.** Evaluate greenfield design, editing existing code and reviewing PRs separately. For each mode show a quality or total-cost gain within preselected limits on other measures. Demonstrate repeated voluntary use in real work. If only PR review wins, editor value remains unestablished. If proofs are strong but people draw wrong conclusions, revise the interface and repeat E1 before broader adoption.
