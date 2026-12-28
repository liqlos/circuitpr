# CircuitPR examples

[Public replay screenshot](public-replay.png) shows the direct empty-host call on rust-url #1204. Regenerate it with the [public comparison](../GUIDE.md#compare-public-behavior) and the [recorded revision pair](../../research/reviews/public-replay/cases.json). Chrome viewport 1120 × 780 after fonts load. The README uses the actual report with the reproduction panel collapsed.

Open any HTML report below in a browser. The reports are self-contained snapshots and work offline. To run CircuitPR on a current project or regenerate a report, follow [Run and reproduce](../GUIDE.md).

- [Embassy USB queue](buffer.html) shows an experiment with buffer switching disabled. The call returns the expected answer while the next state differs from the model. The mutation exists only in the control copy.
- [Ratatui inner margins](rect-inner.html) compare unchanged code to a stricter rule. Area agrees on all inputs. Position and dimensions can differ.
- [Ratatui rectangle bounds](rect-change.html) show where replacing saturating addition with wrapping addition changes the local copy. Select the point-inside example.
- [Embassy USB write-back](write-back.html) lets you step through saving and waiting. The [control copy](write-back-change.html) shows the effect of removing `?`. The original PR has no such bug.
- [Tokio and RTC](rust-paths.html) show a real reordering of calls and a change to two integer-function results. Select an example in the header.
- [English preview](quota-review.png) captures the two decision changes in the quota report with translated labels. The inputs, results and warning come from the saved report.
- [Quota check](quota-risk.html) shows decision changes in both directions and an arithmetic panic input.
- [Fee change](proposal.html) shows how a fee boundary affects the next payout.
- [Warehouse dispatch](inventory.html) includes MIR checking of a generated project and four native calls.
- [Embassy STM32 timer](watchdog.html) combines change analysis with a [separate experiment](../../research/reviews/watchdog/README.md).
- [Real changes gallery](pull-requests.html) opens PR analyses with code navigation. Experimenter explanations and original comments are separate from automatic analysis.
