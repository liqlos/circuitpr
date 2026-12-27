# Embassy I3C · STOP and transfer completion ordering

## Question and method

The experiment examines [PR #7248](https://github.com/embassy-rs/embassy/pull/7248). It checks exact revisions, source files, discussions and PR status through `gh api`. It compares the comment's parent and reviewed revision, then the common base and final revision. Sources are treated as data. Primary evidence is the exact handler and caller code and the ordering of flags observed in comments. Hardware questions are checked against primary NXP documentation found through Home Lab Search. Hardware assumptions are identified separately.

Two hypotheses about the same flags and several event orders are tested. The criterion is a distinguishable return value and next transition for the same admissible state. Can STOP belong to the current transfer, and can completion be set at the same time? If code and documentation do not establish admissibility, the case remains a conditional counterexample. A flag model alone cannot establish hardware reachability.

## Run

`python3 research/reviews/i3c/run.py` requires Python 3 and rustc. Results are recorded in [results.json](results.json). The script extracts the real `TxDmaGuard` implementations, status classifier and wait expression from saved sources and compiles them with fake registers and DMA. The successful completion branch is also extracted for reviewed and final versions. Only the receiver and `self.info` accesses are replaced in the old `check_status` method. For the parent, the result branch is moved to a separate function with the same match. The final version's `flush_tx_fifo` is extracted separately. Other environment values, registers, FIFO state and event order are synthetic. The full driver, IRQ handler and DMA do not run on hardware.

Source files live in `.tools/pr-lab/i3c/<SHA>.rs`. Exact versions are the [comment parent](https://github.com/embassy-rs/embassy/blob/d2207f836d6dccfc09bb6f82c3e4c5945d5183a6/embassy-mcxa/src/i3c/target.rs), [reviewed revision](https://github.com/embassy-rs/embassy/blob/7d565ac67545f4533268dc629f99c56045a7a905/embassy-mcxa/src/i3c/target.rs), [common base](https://github.com/embassy-rs/embassy/blob/2436d8e028692f2addb372bee693e3aa76207fb5/embassy-mcxa/src/i3c/target.rs) and [final revision](https://github.com/embassy-rs/embassy/blob/6a0f843cd625fccb3f887d3dfb78dd8be0d2770a/embassy-mcxa/src/i3c/target.rs). To fetch a source again use `gh api "repos/embassy-rs/embassy/contents/embassy-mcxa/src/i3c/target.rs?ref=$SHA" -H 'Accept: application/vnd.github.raw+json' > ".tools/pr-lab/i3c/$SHA.rs"`. The script checks SHA-256 for the three executed versions. Generated files and binaries are also under .tools.

## Changes

The PR closed without merging. The [base-to-final comparison](https://github.com/embassy-rs/embassy/compare/2436d8e028692f2addb372bee693e3aa76207fb5...6a0f843cd625fccb3f887d3dfb78dd8be0d2770a) changes one file, +82/−17. The comment parent left TX FIFO intact on Drop. The reviewed version adds cleanup by default on Drop and disables it on accepted Ok or TERM. The final version retains this policy and flushes TX FIFO before a new transfer after checking idle. The wait still checks any increment of the STOP counter or ERRWARN. It has no transfer identifier.

The [first comment](https://github.com/embassy-rs/embassy/pull/7248#discussion_r4260213339) proposes always flushing on Drop. The [reply](https://github.com/embassy-rs/embassy/pull/7248#discussion_r4264632622) describes a possible unrelated STOP between the snapshot and the end of a directed read. An unconditional flush could discard bytes still needed. The PR does not adopt unconditional cleanup. A separate Drop before complete() checks that alternative.

## Results and boundaries

In `rows`, each version's result follows `columns.version_result`. Normal mode calls complete_dma and the normal branch. force_drop drops the guard before status classification. cancel_before_dma_complete drops it while DMA is active. On cancellation, `result_ok=false` describes harness cancellation, not a driver error return. Status W1C is simplified. Cases include Ok, TERM, fatal and simultaneous TERM+fatal, empty and nonempty FIFO, unchanged and changed counts. Fatal priority comes from the original classifier.

A separate scheduler enumerates orders allowed by the specified dependencies. It assumes nine bytes, an eight-byte FIFO, a foreign write after the idle check, an IBI request during writing and delayed IRQ. `conditional_witness` shows an order where the count has changed, the directed read is unfinished and eight bytes remain in FIFO. The current guard preserves them; hypothetical unconditional Drop flushes them. Later events describe the no-flush scenario. Enumeration counts apply only to this model and do not estimate hardware frequency. With RX DMA disabled, the BBQ branch does not increment the counter. Even with RX DMA enabled, the hardware STOP must be visible and its interrupt enabled and serviced at the relevant time.

Hardware reachability of the full order remains **unproven**. The NXP MCX A153 Rev. 7 [manual](https://www.zlgmcu.com/data/upload/file/Utilitymcu/MCXAP64M96FS3RM.pdf) describes STNOTSTOP in §39.7.4 as bus activity without a transaction identifier. §39.3.1.1 describes waiting for STOP or 200 µs of silence for safe IBI after leaving OFFLINE. This special case cannot automatically be applied to the race. The [LPC86x manual](https://docs.nxp.com/bundle/UM11607/page/lpc86x_UM.I3C.bus.interface/topics/target_status.html) describes related IP, including the possibility of missing fast STOP/START, but does not confirm MCXA behavior. Code comments do not establish that the controller may perform this exact bus sequence.

Final `set_configuration` sets `MATCHSS=false`. The adjacent comment says enabled MATCHSS filters START/STOP by address. This motivates checking unrelated transactions in this configuration. The author's statement is not a hardware measurement.

[NXP SDK documentation](https://mcuxpresso.nxp.com/api_doc/dev/4732/a00032.html) describes `matchSlaveStartStop` as restricting START/STOP to addressed targets. [Felipe Balbi's bring-up report](https://balbi.sh/posts/i3c-target-mcxa-bring-up-gotchas) reports an error on two boards with STOP instead of repeated START after IBI. That is a different event order and cause. It does not confirm the counter race discussed here.

## Architecture implications

Separate queue ownership, DMA completion, transaction completion and event attribution. A STOP counter prevents loss of an already processed flag and cannot by itself associate the event with a specific operation. The cleanup flag protects data on conditional early exit and clears leftovers on cancellation. Entry cleanup removes previous leftovers only when they no longer belong to an active transfer.

The next board test should record the bus, snapshot time, SSTATUS, SERRWARN, stop_seq, RX DMA state and TXCOUNT. Compare writes before and after the snapshot and the real read STOP. Separately check Sr, TERM, cancellation and delayed IRQ. If hardware filters STOP or cannot produce this order, exclude the counterexample for that configuration. For other queues, reuse the method of comparing observations and event ownership, and specify hardware assumptions and completion rules anew.

`mixed_status_injected` separately checks classifier priority. Injected TERM with Underrun is rejected, while TERM with InvalidStart or Overread is accepted as TERM. Hardware coexistence of these flags remains unknown. `counter_wrap_injected` compares an eight-bit counter at 255→0 and 0→0. Equality in the latter case cannot distinguish no events from a full wrap. Reachability of 256 STOPs during the operation is untested.
