# CircuitPR on real Rust reviews

This directory contains reproducible slices of public Rust changes, behavior models, anonymized tasks and scores. The studies test how to represent behavior and what reviewers can infer from it. GitHub API working copies in `.tools/pr-lab` are needed only to rebuild the sample. See [development and review workflows](../workflow/README.md) for the wider process research and compiler matrix.

Archive a case with its sources, results and licenses when it is retired from evaluation.

[Blind diagram study](diagram-check/README.md) tests five generated diagrams against real PR executions and deliberately incorrect variants. It includes exact replay paths and readable diagrams.

[Extra paths](containment/README.md) compares those diagrams with compiler control flow and cross-checks the results with hardware verification tools.

[Shared decisions and return paths](transfer/README.md) checks ten pinned Rust changes for contradictory guards, cross-call results and impossible vector counts.

[Nested calls](transfer/dispatch.md) measures which observed calls depend on an opaque callback and which trace edits survive.

[Hidden paths](transfer/projection.md) replays upstream test observations against projected Rust branches and measures where abstraction loses return-site checks.

[Public replay](public-replay/README.md) reports execution on two revisions and a three-arm comparison.

[Automatic witness follow-up](witness/README.md) tests generated numeric examples and documents an unreachable input.

[Three-way Luna Low pilot](luna-dec28/README.md) compares diff alone, matched text and the rendered branch view on fresh PRs.

## Research questions

Can reviewers predict a behavior change from a textual diagram? Which observations must the diagram preserve? Start with [the blind comparison](#results-of-three-series) for scores and limitations, or choose a case by the kind of reasoning it requires.

| Decision to inspect | Case studies |
| --- | --- |
| Order and ownership | [Tokio shutdown](tokio/README.md), [partition queues](physical/README.md), [SD clusters](driver/README.md), [I3C completion](i3c/README.md), [redb transactions](storage/README.md) |
| Hidden state across calls | [Resize](viewport/README.md), [input position](browser/README.md), [state classes](state/README.md), [iterator and argument sequences](sequences/README.md) |
| Numeric boundaries | [Chrono](duration/README.md), [Rapier](engine/README.md), [rounding](numeric/README.md), [LCD divisors](device/README.md), [watchdog timing](watchdog/README.md), [bytes per row](embedded-graphics/README.md) |
| Interpretation of inputs | [Ruff cells](editor/README.md), [SUM statistics](query/README.md), [ripgrep paths](../ripgrep/README.md) |

## Method and evidence

The cases pair a specific review observation with the source at that revision and a later behavior-changing commit. A fix inside a PR can differ from the change between base and merge. The strongest evidence is the same test on both revisions. A fragment, device mock or finite grid only supports conclusions within that model.

Each GPT-6 Luna Low session received a single revision per task, with the same prompt within a series. Reviewers saw Rust or textual branches, sometimes with execution observations. We withheld the review discussion, future changes and answer key. Exact answers identified a condition and its observable effect with a reproducible example. Partial answers explained the mechanism without sufficient reproduction.

The retest reused the original cursor and argument cases after errors in the first series, plus an iterator control. Eight sessions covered both revisions, both representations and the presence or absence of eight observations. See the [selection script](retest.py) and [brief](retest-brief.txt). Reuse makes this a diagnostic rather than an independent sample.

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
