# CircuitPR on real Rust reviews

This directory contains reproducible slices of public Rust changes, behavior models, anonymized tasks and scores. The studies test how to represent behavior and what reviewers can infer from it. GitHub API working copies in `.tools/pr-lab` are needed only to rebuild the sample. See [development and review workflows](../workflow/README.md) for the wider process research and compiler matrix.

## Research questions

Can reviewers predict a behavior change from a textual diagram? Which observations must the diagram preserve? Start with [the blind comparison](#results-of-three-series) for scores and limitations, or choose a case by the kind of reasoning it requires.

| Decision to inspect | Case studies |
| --- | --- |
| Order and ownership | [Tokio shutdown](tokio/README.md), [partition queues](physical/README.md), [SD clusters](driver/README.md), [I3C completion](i3c/README.md), [redb transactions](storage/README.md) |
| Hidden state across calls | [Resize](viewport/README.md), [input position](browser/README.md), [state classes](state/README.md), [iterator and argument sequences](sequences/README.md) |
| Numeric boundaries | [Chrono](duration/README.md), [Rapier](engine/README.md), [rounding](numeric/README.md), [LCD divisors](device/README.md), [watchdog timing](watchdog/README.md) |
| Interpretation of inputs | [Ruff cells](editor/README.md), [SUM statistics](query/README.md), [ripgrep paths](../ripgrep/README.md) |

## Method and evidence

Primary sources are the discussion of a specific GitHub PR line, exact source at the parent and commented revision, a later behavior-changing commit, and project tests. We used `gh api` to find comments with checkable conditions in active public Rust projects, including “what if”, “should”, “off by one”, “empty”, “zero”, “round”, “overflow” and “boundary”, then checked chronology and code. For mathematical and application logic, we used actual Rust calls, boundary cases or exhaustive domains. Style and security topics were excluded. Extracted fragments have narrower scope than full builds.

The evaluation records the expected difference, a reproducing input and the result after the fix before examination. Review tasks exclude answers, discussion and future revisions. Both phases should exist as verifiable Git objects. Check descriptions against facts and identify manually specified model parts separately.

## Comprehension experiment

Each condition used a new GPT-6 Luna Low session without development context or access to adjacent materials by instruction. Within a series the review prompt was held constant. Each reviewer saw one revision per task, either as Rust or as a textual rendering of branches. Some conditions included execution observations. No reviewer used the interactive studio. Scoring considered specific behavior, an executable example, omissions and comments after the fix. Context volume, hints, familiarity with public code and extraction errors can affect the comparison. A small purposive sample helps debug the representation. It cannot estimate effectiveness for developers.

## Testing architectural decisions

The transfer question is which observations matter to the next action and under what conditions they can be hidden. Relevant search terms for automata and verification include “Mealy machine distinguishing sequence”, “bisimulation partition refinement”, “counterexample guided abstraction refinement” and “regression verification”. The analysis checked determinism, transition completeness, continuation equivalence and termination assumptions. For diagram reading, the search covered empirical studies of “code review comprehension”, “visualization control flow experiment” and “programming examples projection boxes”. Application evidence came from GitHub source, discussions and tests via gh.

Transfer applies the unchanged algorithm to another domain with a separate adapter. Comparisons use the original grid and look for counterexamples to state merging. Risks include unnoticed side effects, panics, signed zero, missing events, changes to subsequent calls, wording hints and differences in available information. A UX experiment should compare prediction of results, identification of verification boundaries and finding the relevant edit. Model responses provide early diagnostics. Transfer to users requires a separate human experiment.

## Complex changes

The complex-change studies selected public Rust PRs involving multiple functions or modules, including database query execution, storage and queued I/O. Search terms included “join”, “partition”, “spill”, “batch”, “flush”, “transaction”, “descriptor”, “queue”, “driver”, “regression” and “order”. Sources include the original review, revision SHAs, diff, regression test and caller code. The strongest evidence is the same test on old and fixed code. Distinguish an in-PR pair from a comparison of the original base and merged PR. Check full change size, observable chain, available and missing effects, divergence location, environment and actual correspondence scope. Prefer a normal local build without devices or remote services. Device mocks, extracted fragments and full source projects support different conclusions.

## Retest of hidden-state errors

Before reevaluation, two problematic first-series cases were selected (V, cursor position, and N, argument parsing), alongside control I, iterator length. The original texts were preserved. Eight independent Luna Low sessions each received three tasks. For each PR all eight combinations of revision, representation and presence of eight observations had one response per cell. Each input showed only execution of the received version. The [script](retest.py) fixes count and selection, and the [brief](retest-brief.txt) specifies the task. No future-commit documentation, expected values or indication of a defect is provided.

The main criterion is a localized condition and observable effect with an executable example. Partial answers explain the mechanism without sufficient reproduction. For fixed versions, separately count repetition of the original complaint and new complaints requiring independent checking. Selection after error analysis and reuse of materials prevent treating this as a fresh independent PR sample.

## Results of three series

The [archive](review-inputs.zip) contains source texts, questions and assignment keys. For a blind repeat, give the reviewer one `set-*.txt` and the corresponding `question.txt` without the key. The [first series](reviews.json), [new projects](holdout-reviews.json) and [retest](retest-reviews.json) contain responses. Run `python3 -B research/reviews/scores.py` to check responses against the key and recompute the table. Twenty-four independent sessions of one model produced 104 decisions on ten PRs. These are dependent repeated observations. The first two series used five tasks per session, the third three. The denominator for “exact” is the number of exposures to the **before** version. The fixed version has the same number of exposures.

| Series | Material | Exact | Partial | Other comment on fixed version |
|---|---|---:|---:|---:|
| First | Rust | 9/10 | 1 | 6/10 |
| First | Branches | 6/10 | 1 | 6/10 |
| New PRs | Rust | 3/5 | 1 | 3/5 |
| New PRs | Rust and observations | 3/5 | 1 | 3/5 |
| New PRs | Branches | 4/5 | 0 | 4/5 |
| New PRs | Branches and observations | 5/5 | 0 | 3/5 |
| Retest | Rust | 2/3 | 0 | 2/3 |
| Retest | Rust and observations | 2/3 | 1 | 2/3 |
| Retest | Branches | 3/3 | 0 | 2/3 |
| Retest | Branches and observations | 3/3 | 0 | 2/3 |

The first series used Tokio, Chrono, Ratatui, coreutils and itertools. The second used DataFusion, iced, Ruff, Rapier and Embassy. Inputs and adapters are listed in [packets.py](packets.py), [holdout.py](holdout.py) and [retest.py](retest.py). Reviewers read source or a textual branch representation, sometimes with observations for that version. These scores do not measure the full interactive gallery. Questions and languages differed, and some fragments were adapted. Public code may have appeared in model training. The last series has one response per cell for each PR. Its evaluator received shuffled answers without format labels. Only unescaped JSON quotes were fixed in two answers.

### An error in selecting the reference

Eight comments on fixed versions in the retest were checked separately. Four identify the same [consumption of a one-character filename](sequences/README.md) in both `pr` versions. Builds of both revisions really read stdin where GNU pr 9.5 reads the file. This is one persistent problem and one fix location. In the other four cases, [Ratatui tests](viewport/README.md) reproduce two positioning effects under refined preconditions. One answer incorrectly names the only correct result. Some behavior is already expected by developer tests. Observing it does not decide which behavior should be accepted. The first two series did not receive this complete analysis of other comments.

The `other` count cannot be used as a false-positive count. Evaluation needs separate records for the original complaint, new observations, reproducibility and contract decisions. The interface needs a visible version and a path from a conclusion to the example and operation. A dangerous block label or green match alone is insufficient.

## Implications for CircuitPR

| Observation | Implication for the mechanism |
|---|---|
| [Queue and JOIN statistics](physical/README.md) | Resource release timing matters even for equal results. Constant substitution needs a concrete input and physical plan. Events and values need different observers. |
| [Two redb descriptors](storage/README.md) | The condition distinguishing branches can be proved over the numeric domain. API reachability of that state is a separate question. |
| [SD/FAT](driver/README.md) and [I3C](i3c/README.md) | Separate a counter representation from ownership. A queue needs the operation associated with a signal; a filesystem needs allocation-chain and free-space-cache checks. |
| [Ratatui and compound actions](state/README.md) | Equal current screens can hide state. Compare the next observable response for every allowed action and refine classes to stability. |
| [Floating-point numbers](numeric/README.md) | A positive mathematical result can round to zero. Search each class for a counterexample to the expected property. Success on a finite grid applies to that grid. |
| [Regular languages](../ripgrep/README.md) | Separate automata and partitioning preserve local conclusions within a memory budget. Combining them requires checking rule priorities. |

### Sources of hypotheses

[CEGAR](https://web.stanford.edu/class/cs357/cegar.pdf) motivates checking a distinguishing path against the full model and refining the representation for spurious counterexamples. [State partitioning](https://arxiv.org/abs/1806.05654) explains why merging must consider possible continuations. CircuitPR has separate experiments with these ideas. A general proven reducer for arbitrary Rust remains open.

In the [controlled change decomposition study](https://doi.org/10.7717/peerj-cs.193), decomposition reduced unfounded complaints. Improved defect detection was not established. [Projection Boxes](https://cseweb.ucsd.edu/~lerner/papers/projection-boxes-chi2020.pdf) motivates showing values alongside programs, and [the live observations study](https://arxiv.org/abs/2412.06274) reports a debugging-time benefit under the authors' conditions. These studies do not measure review of our diagrams. The [separate collection](../workflow/README.md) covers current development processes and testing hypotheses with people.
