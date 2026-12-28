# What do reviewers need from AI-assisted development?

These studies motivate the [field test](../reviews/pilot.md). None establishes demand for CircuitPR. The linked preprints report different tasks and populations.

## Pressure on reviewers

In [one enterprise](https://arxiv.org/abs/2607.01904), 802 developers produced 196,212 PRs over the study period. Review load per reviewer doubled under a company mandate. Assignment was observational. Our [public Rust sample](sample.md) measures arrivals and formal reviews. Neither source measures how much time a diagram would save. Waiting for an available owner and understanding a change are different problems.

A [survey of 239 practitioners](https://arxiv.org/abs/2610.11179) found that reviewers wanted clear scope, rationale grounded in the project, validation and someone accountable for the change. Their answers describe preferences. Check whether reviewers actually use a concrete example, a link to the relevant lines and a statement of what remains unknown. A generated description cannot supply missing ownership.

## Where the idea could fail

- **More confidence in a wrong claim.** [86 Python programmers](https://arxiv.org/abs/2607.08885) judged correct generated assertions with about 74% accuracy and incorrect ones with 49% accuracy, with similar confidence. Explanations gave no overall benefit. Test whether an incorrect or incomplete model leads to a mistaken approval even with source available.
- **More control at a higher cost.** In [Waypoint](https://arxiv.org/abs/2611.36197), 16 participants could give more local feedback on structured plans and reported more control, but spent longer reviewing them. This was planning before execution. Include the author's time in a separate test of editing.
- **A second artifact to maintain.** [Interviews with 21 practitioners and analysis of 266 repositories](https://arxiv.org/abs/2608.25202) describe selective use of specifications, planning overhead and drift. A transient review should require no committed model. Test a retained rule after subsequent edits.
- **An agent can supply the evidence directly.** [ADAPT](https://arxiv.org/abs/2611.16114) reports tests that failed before and passed after for 383 of 426 PRs in its best configuration. Such a test can show a behavioral difference without a diagram. It does not establish that the new behavior is desirable. Include a strong agent and replayable tests in the comparison.

## Limits of productivity claims

[METR](https://arxiv.org/abs/2507.09089) measured longer completion times for experienced maintainers on familiar projects in early 2025. A [Google trial](https://arxiv.org/abs/2410.12944) estimated faster work on a different enterprise task. [METR's follow-up](https://metr.org/blog/2026-02-24-uplift-update) discusses selection and time accounting under parallel work. Neither elapsed PR time nor code production rate is a substitute for observing a review decision.
