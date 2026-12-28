<a id="acceptance"></a>

[Design proposal · v6](CircuitPR-v6.md) · [Working prototype](../GUIDE.md) · [Previous](architecture.md) · [Next](appendix.md)

# 10. Evaluation

<a id="experiments"></a>
<a id="section-10-1"></a>

## 10.1. Test the review workflow first

The immediate question is whether reviewers make better merge decisions with CircuitPR than with their usual tools and a strong AI assistant. The reviewer reads the PR, checks the change against intent, follows relevant source and tests, and approves, requests changes or asks for clarification. A summary is useful only if it improves that work at an acceptable total cost.

Run a small field test now using the [pilot materials and protocol](../../research/reviews/pilot.md). One experienced reviewer and a few unfamiliar changes can expose usability problems before a larger study. Use independent reviewers or distinct PRs to avoid learning the answer from the first condition. Balance order as participants become available. Include an acceptable change, a real defect and a change whose important behavior is outside the model.

### Does the reviewer reach a sound decision?

Compare the usual diff, IDE, tests and strong AI assistance with the same workflow plus the CircuitPR view. Give both conditions equivalent source access, time, model and evidence. Also present the same behavioral explanation, links, examples and limitations as ordinary text to test whether the linked view itself adds value. If CircuitPR has evidence unavailable to the baseline, report that difference and run an evidence-matched comparison before attributing a gain to the interface.

Keep known answers, later fixes, discussions and hidden checks away from both reviewers and assistants. Have an independent scorer assess the final judgment and explanation against the answer key without seeing the interface where feasible. Ask what changed, what evidence supports the decision and what remains unknown. Record incorrect approvals, unwarranted objections, correct decisions and active review time. Note source visits and help requested when they explain the result.

Measure preparation, build and analysis cost, manual correction and reviewer time separately. Include unusable reports and failed builds in the denominator. Report elapsed waiting time separately from human effort. Set the acceptable quality loss and minimum useful gain before seeing results. A quick review that misses an important defect is a failure. Pause or revise the approach if it increases false confidence, or if total effort rises without a meaningful quality gain. Small samples support observations and a decision about further testing, not a population estimate.

**False confidence.** Include a local proof with an unconfirmed production assumption, an unchanged schema with changed implementation behavior, and a fully supported control. Check whether reviewers notice the limit and whether they unnecessarily block the control. Keep limitations alongside the result in both text and linked views.

**Adoption.** After familiarization, leave the tool optional during ordinary work. Count eligible PRs, usable reports, opportunities to return and voluntary uses. Record why people decline. Automatic opening and stated intent alone do not demonstrate retention. Include author and maintainer effort over successive changes.

<a id="section-10-2"></a>

## 10.2. Evaluate editing separately

The ambitious editing track asks whether a bidirectional schema helps authors change real code while preserving manual work. It has separate success criteria and need not delay the review field test.

Use independently developed projects and later tasks withheld during import. Compare ordinary IDE and agent-assisted code edits with schema edits and local patches under the same model and budget. Use the [payment calculation](example.md) and [retry protocol](effects.md) as illustrative cases, then test an unfamiliar project. Include a boundary change, a manual optimization and a second edit from the opposite side. Check builds, hidden behavior tests, unrelated changes and preserved manual bodies. Record clarification, repair and import time. A prepared schema can test editing usability, but its preparation cost and the limits of automatic import remain visible.

<a id="section-10-3"></a>

## 10.3. Check the evidence

Choose claims that matter to project owners before running checks. Compare methods on the same domain, observations, build and budget. Report proved claims, conditional claims, reproduced differences and open work separately. Include unsupported inputs and failed builds. A proof about an internal value cannot establish what was sent after serialization. A retry result conditional on permanent deduplication leaves the production claim open when key lifetime is unknown.

Use correct controls and independent mutations to check extraction, matching, composition and replay. A changed provider can satisfy the same schema, so compare implementations directly. An interrupted or stale check cannot establish a current result.

<a id="section-10-4"></a>

## 10.4. Check repeated use

After a useful first result, test a sequence of real revisions. Measure setup and repair across authors, reviewers and maintainers. Check whether comments and manual code survive changes and whether ordinary tooling still works without CircuitPR. Review, editing and greenfield design can succeed or fail independently.

<a id="section-10-5"></a>

## 10.5. Decide what to pursue

Proceed with review when decision quality meets the agreed limit and the measured benefit survives preparation and maintenance costs. If equivalent text performs as well, prefer the simpler presentation while investigating any distinct navigation benefit. If evidence is incomplete or results vary materially, report the uncertainty and test on new PRs. Expand the editing track only on its own evidence. See [recorded technical checks](appendix.md) for existing measurements and their limits.
