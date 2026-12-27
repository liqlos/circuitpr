<a id="sync"></a>

[Design proposal · v6](CircuitPR-v6.md) · [Working prototype](../GUIDE.md) · [Previous](import.md) · [Next](verification.md)

# 4. Keeping both sides aligned after edits

<a id="section-4-1"></a>

## 4.1. What counts as the original requirement

For an existing project use the agreed pair from a common Git version and current changes. Without a common verified state, show the initial mapping and unresolved differences. File modification times cannot silently designate a source of truth.

| Event | CircuitPR behavior |
|---|---|
| Diagram created | Generate ABI, orchestrator, and implementation. A person or agent may replace the implementation and check the pair |
| Code imported | Leave code unchanged. Create a candidate diagram and refine it with counterexamples |
| Only diagram changed | Apply its meaning to current code. Correct the proposed code patch when they differ |
| Only code changed | Check the previous diagram first. If behavior is preserved, update links. Otherwise show the difference and propose a diagram edit. Retain the approved rule until a direction is chosen |
| Both changed | Check the new pair first. Preserve compatible changes on both sides. For independent edits, build a joint candidate and check it against **both** intentions. Show local conflicts when incompatible |
| Dependency, profile, or environment changed | Recalculate affected claims even with unchanged source. Show the new context in the PR |

Example conflict. The base threshold is ≥ 5 000 000. The diagram changes it to > 5 000 000 while code changes it to ≥ 6 000 000. Both edits agree at 5 000 000 and differ at 5 000 001. Checking only the previous counterexample would miss the conflict. Show both versions and the distinguishing input. Offer resolutions without rewriting the stated rule during proof search.

**Resolution in the interface.** Open a conflict from the rule row. Show the common base, both edits, and the chosen result with the 5 000 001 example. Each conflicting fragment offers Keep rule, Accept code behavior, Edit, and Defer. Independent edits remain in the candidate under any choice. A mismatch in the original pair is a separate fact. Unresolved conflicts can be saved as a draft without changing the working pair.

**No conflict.** One branch changes the rule's sign and another extracts the tariff function. Match conditions through data again, apply the edit inside the extracted function, check calls, and retain the extraction. If two functions fit equally well, show both and their callers. Offer a distinguishing example when one exists. Identical behavior with different ownership requires an explicit choice of edit location.

<a id="section-4-2"></a>

## 4.2. Patch the current implementation

**Survive code movement and splitting.** Store stable bindings in Git alongside the model. Each records sets of rule and port IDs, implementation locations, and roles such as calculation, read, send, or confirmation. Identify a location by module, program item, and an anchor within it. Recompute line numbers. Preserve predecessor IDs across splits and merges. Recheck mappings after renaming. A binding suggests where to look and establishes no proof by itself.

When both sides change, compare structure and contracts against the common base too. Even if diagram and code produce the same new fee, duplicating a formula may violate the requirement that payouts use a shared calculation. Show loss of an explicit requirement as a conflict and avoid automatic merging.

[Retentive Lenses](https://arxiv.org/abs/2001.02031) explains why ordinary bidirectional laws do not suffice to preserve untouched parts after editing. In [Graph → Contract → Code, §§6–9](https://arxiv.org/html/2612.01657v1), local patches reproduced reference test outcomes in four of four cases, full regeneration in two. This is a small experiment. Its advantage on Rust remains to be tested.

**Patch algorithm**

1. Compute changes by stable IDs and operation meaning. Distinguish representation, implementation, interface, and required constraints.
2. Find dependencies and the smallest write region, often smaller than the recheck region. Start with replacing an expression, then try rewriting a block, extracting a function, or changing node composition. Trace macros back to their generation site.
3. Check the patch in a working copy. Match new code and diagram, preserving unaffected contracts, manual optimizations, and structural requirements. Explain which dependency required a larger write region.
4. Show a unified diff of diagram, bindings, code, and behavioral changes. Separate existing user edits from the proposal. For partial selection, rebuild a consistent set including dependencies and recheck that exact set.
5. Apply only the reviewed set. In the IDE compare affected buffer versions, including unsaved text, and disk files. A standalone CLI sees only disk and makes that boundary explicit. If versions changed, preserve working files and show an updated preview. Agent regeneration cannot replace the reviewed patch.
6. Prepare reversible changes before writing. A failure between writes or restart must allow finishing or undoing this operation. If another edit followed, recover through comparison with the base. Never reset the working directory. Do not create a commit without a user command.

Check untouched portions by original bytes outside declared fragments. For a performance-sensitive changed function, separately check allocation, call, and agreed measurement constraints. Equal return values do not establish these.

<a id="section-4-3"></a>

## 4.3. Laws of repeated editing

| Test | Observable result |
|---|---|
| Read and save unchanged | No source, ID, or manual layout changes |
| Diagram → code patch → import | Accepted diagram retains all requested changes. The next synchronization is empty |
| Code → diagram → update existing code | Manual implementation remains when it satisfies requirements |
| Split or merge blocks | PR shows correspondence history and transferred links. Ambiguous matches appear as a choice |
| Independent edits on both sides | Both survive. Dependencies and combined effects are rechecked |
| Conflict or interruption | Original versions of both sides remain recoverable without losing manual work |
| Generator update reformats a module | Unaffected code stays unchanged, formatting changes can be reviewed separately |
| A manual block moves and a new symbol takes its old name | Do not silently transfer body protection, conclusions, or comments |
| User edits the same file in the IDE after preview | Show the stale patch, preserve new content, and recalculate the affected part |

For complex simultaneous edits, [triple graph grammar model synchronization](https://arxiv.org/abs/2011.03357) offers a reference. First test whether explicit links and three-way comparison suffice. Introduce a more complex mechanism when it resolves a reproducible class of conflicts.

<a id="section-4-4"></a>

## 4.4. Generate code that helps the next cycle

When generating code, the generator already knows facts that are difficult to recover later. For example, `amount < 15_000` implements fee capping, or one loop iteration corresponds to two requests. Pass these as candidate mappings, boundaries, and invariants to the verifier. Check each candidate against the resulting Rust. For existing projects, [§3](import.md)'s analyzer recovers such hypotheses.

This follows [Crellvm](https://sf.snu.ac.kr/publications/crellvm.pdf), where an optimizer supplied proofs for an independent checker. Start with checkable hints. Test the same inputs without hints, with correct hints, and with deliberately stale hints. Measure time and solved tasks. A stale hint may slow search but must never prove incorrect code.

When generated code is hard to check, allow an agent to propose another decomposition while preserving the original diagram, required constraints, and manual edits. If checking still fails, show the precise obstacle, such as the need to establish that an error in the second pass does not change the order of messages already sent. Never simplify the task by removing a branch, effect, or input class.
