# Development and review workflows

Which parts of a change can a reviewer trust after the next edit? This collection separates observations about development practice from measurements of CircuitPR. The source review and measurements date to December 2026.

- [Workload and human studies](#observations) explain the motivation.
- [Review updates](#review-revisions) and [agent proposals](#agent-proposals-before-a-pr) test how changes reach a reviewer.
- [Source analysis](#how-often-does-automated-review-produce-a-formal-result) and [compiler measurements](#rustc) compare revisions on a fixed sample.
- [Reproduce the compiler run](#reproduce) or inspect [the effect of composition](#composition-results-and-limits).

## Sources and criteria

- Compare GitHub and GitLab statistics using the same periods and units. Separate opened, merged and closed PRs, commits, authors, review iterations, time to first substantive response and queue time. Aggregate growth does not establish individual workload growth.
- Use public GitHub histories of mature Rust projects and comparable complete windows. Count human reviews separately from automated replies. Do not infer AI authorship from code style.
- Prefer primary experiments, field observations and documented surveys for comprehension, trust and productivity. Separate perceived benefit from quality and time.
- Check official Claude Code, Codex and GitHub documentation for revision binding and review workflows. Search for behavioral diff, executable specification, intent drift, change impact, semantic diff and review since last revision. Product documentation establishes advertised features, not comparative quality.
- Record the observation, limits, product implication and falsifying experiment. Selection effects, repository mix, seasonality, policy changes and off-platform discussion limit generalization.

## Observations

The [GitHub sample](sample.md) covers October 1–14 in 2024, 2025 and 2026 across eight Rust projects. Opened PRs numbered 359, 472 and 1,019, including 328, 414 and 942 from User accounts. Visible authors also grew. [A study of one organization](https://arxiv.org/abs/2607.01904) found roughly twice the reviewer workload under an explicit doubling goal, without randomized assignment. [A 15-hour observation of 11 developers](https://arxiv.org/abs/2610.33588) found that prompting and checking together accounted for 33.4% of time. Neither estimates wasted time or general demand. Formal reviews by another person within seven days occurred in 115/170, 141/184 and 127/216 sampled PRs. This is not a causal estimate of agent usage or an industry-wide trend.

[Platform throughput](throughput.md) distinguishes elapsed time from active review and queue delay. [Human studies](people.md) include observational work, controlled experiments and negative results. Faster comprehension cannot itself resolve a shortage of reviewers or ownership.

## Existing tools

| Task | Documented capabilities | Open question |
| --- | --- | --- |
| Follow updates | [GitHub](https://docs.github.com/en/pull-requests/how-tos/review-pull-requests/reviewing-proposed-changes-in-a-pull-request) resets Viewed on edits. [CodeRabbit](https://docs.coderabbit.ai/guides/code-review-overview) reviews new commits and previous findings. [Copilot](https://docs.github.com/en/copilot/how-tos/copilot-on-github/use-copilot-agents/copilot-code-review) supports configurable re-review. | Can an unchanged property be rechecked when a dependency changes? |
| Understand a diff | [Devin Review](https://docs.devin.ai/work-with-devin/devin-review) groups changes. [Semantic Diff and Change Stack](https://www.coderabbit.ai/blog/introducing-semantic-diff) provide summaries and diagrams. | Can a reader choose an input and inspect both outcomes and subsequent effects? |
| Find issues | [Claude Code](https://code.claude.com/docs/en/code-review) checks findings separately. [Codex](https://developers.openai.com/codex/integrations/github) reads project instructions and reviews PRs. | Can a finding be reproduced against the same source and build profile? |
| Start from intent | [Kiro](https://kiro.dev/docs/specs/) produces requirements, designs and tasks. [Spec Kit](https://github.com/github/spec-kit/blob/571736d35db0f0611f2faf90bc0703f2eb632670/README.md) connects specifications to implementation. | Is drift visible on a later edit? |
| Present evidence | [Verifair](https://github.com/romanzdk/verifair/blob/f6b76d28ae999e04378020ebad85c82708222346/README.md) accepts diagrams, risks, checks and human responses. [Oversight](https://github.com/MatiDegli/oversight/blob/25fd9c124c93574fe52817c98a0981f8f7526a46/README.md) describes behavior comparisons and before/after tests. | Can the evidence be independently recomputed? |

These are documented features. No comparative product trial or claim of market uniqueness follows.

## Research implications

The linked arXiv versions are preprints. Independent replication and peer review are not assumed.

- [Spec-Driven Development as Prescribed and as Practiced](https://arxiv.org/abs/2608.25202) combines interviews with 21 practitioners, 266 active repositories and a broader corpus. Corpus size is not adoption prevalence. Test whether maintained rules reduce later reconciliation effort.
- [SpecPath](https://arxiv.org/abs/2608.09799) found history-sensitive failures in 35/100 complete blocks passing direct prompting. Its five tasks and 14 configurations do not estimate PR defect rates. Compare the current contract with and without obsolete conversation history.
- [Diffs Are Cheap, Show Me the Trajectory](https://arxiv.org/abs/2611.31316) compares 339 implementations of 113 tasks against 882 synthetic findings. Full trajectory recall averaged 25.87% versus 23.03% for diff. Test compact evidence against equally sized plain text.
- [Waypoint](https://arxiv.org/abs/2611.36197) reports better localized feedback with structured plans and increased time. Keep editing optional and expose structure at meaningful decisions.
- A [survey of 239 practitioners](https://arxiv.org/abs/2610.11179) emphasizes ownership and understandable rationale. [Review responses](https://arxiv.org/abs/2607.03316) and [Python review comments](https://arxiv.org/abs/2607.21997) show why rejection or a behavior change cannot automatically be classified as a defect.
- [ADAPT](https://arxiv.org/abs/2611.16114) reports differentiating tests for 383/426 PRs in its best configuration. [ORION](https://arxiv.org/abs/2610.35223) separates preservation from intended change, reporting F1 0.6125 on 154 Python PRs. These metrics are not directly comparable. Humans decide whether a change is desirable.
- [ARCTIC](https://arxiv.org/abs/2607.29516) prioritizes review regions using inferred intent. Agreement with experts does not establish implementation correspondence.

## Proposed human study

Compare ordinary PR review with the usual assistant, concise text of equal size and an interactive model. Rotate comparable tasks across participants. Measure time to predict the first divergent branch and its next step, confidently wrong answers and missed issues. Prefer plain text if quality and time are equal.

For revisions A→B→C, change a dependency, reformat, revert and rebase. Measure stale claims, repeated reading and incorrect carryover. Any false indication of re-verification invalidates the mechanism. Compare live dialogue to the same final request without history, using equal budgets and tests. Measure interventions, behavior differences, verification time and subsequent voluntary use. Observe experienced developers in their own repositories, separating roles and task types. Model reviewer scores alone cannot establish adoption.

## Review revisions

[GitLab](https://docs.gitlab.com/user/project/merge_requests/versions/) compares versions, [Gerrit](https://gerrit.googlesource.com/gerrit.git/+/refs/heads/master/Documentation/user-review-ui.txt) creates patch sets after rebase, and [git range-diff](https://git-scm.com/docs/git-range-diff) uses heuristics unsuitable as a machine protocol. [GitHub comments](https://docs.github.com/en/rest/pulls/comments) expose original and current commits. Compare SHA snapshots, retain provenance and distinguish changes inherited from the base. Missing path matches do not prove resolution. [The recorded review relations](last-review.json) distinguish direct descendants from diverged histories.

[Direct continuations](revisited.json) matched the expected SHA pair in 18/18 cases. Of 514 Git entries, 36 overlapped final paths and 27 were Rust. Median network-inclusive time was 4.62 s. After tuning on these cases, 15 PRs produced local signals and three changed documentation in Rust. This is not held-out recall. The three documentation-only changes were [DataFusion #12799](https://github.com/apache/datafusion/pull/12799), [Ruff #13712](https://github.com/astral-sh/ruff/pull/13712) and [Arrow #6542](https://github.com/apache/arrow-rs/pull/6542).

[Diverged histories](diverged.json) initially yielded 6/10 matches in [the first attempt](diverged-first.json). Absolute depth from each SHA yielded 10/10 without changing heuristics. Median time was 5.87 s. Of 1,357 paths, 63 overlapped final paths and 18 were Rust. Two histories dominate the tail. Further tuning identified a CLI argument change in [Cargo #14631](https://github.com/rust-lang/cargo/pull/14631) and a changed `set_inena` argument in [Embassy #4733](https://github.com/embassy-rs/embassy/pull/4733). These were tuning cases. [Ratatui #2124](https://github.com/ratatui/ratatui/pull/2124) changes an impl lifetime outside the function, [Cargo #14677](https://github.com/rust-lang/cargo/pull/14677) changes Markdown, and [Embassy #4735](https://github.com/embassy-rs/embassy/pull/4735) removes a file outside the final paths. Path overlap does not establish intent or authorship.

## Agent proposals before a PR

[An experiment with 86 programmers](https://arxiv.org/html/2607.08885) found correct postconditions recognized 73.9% of the time and incorrect ones 49.0%. Incomplete descriptions increased confidence to 4.25/5 versus 3.99 without a comment. This Python result needs a separate test for diagrams. Measure confident errors with incomplete explanations and code available.

[How Coding Agents Fail Their Users](https://arxiv.org/html/2605.29442) analyzed 20,574 sessions from 1,639 repositories. Of 16,118 extracted misalignment episodes, only 9.33% had a visible outcome. Of those, 91.49% resolved after user objection. The extraction depends on developer response and cannot estimate the overall error rate. In a [manual sample of 100 agent-code deletions](https://arxiv.org/html/2604.20779), 92 did not appear in the commit, four returned with small edits and four retained similarity. This is not the fraction of all generated code discarded. [Scientific programmers](https://arxiv.org/html/2609.22049) mentioned running code in 52.8% of validation descriptions, automated tests in about 3%, and another person in about 2%. These are free-response mentions in a specific population.

In [Tokio #8600](https://github.com/tokio-rs/tokio/pull/8600#pullrequestreview-5469759950), Luna low missed a removed reserve check when shown only macros. A second isolated run with surrounding actions noticed it. One PR and two runs do not establish an interface effect. A separate Qwen3.5-2B trial confused quota with fees in a Russian request. Name and term matching helped locate the block, but an unchanged formula was still proposed for a stricter fee threshold. In a separate [Ruff #29032](https://github.com/astral-sh/ruff/pull/29032) revision, an `if` exit became `?` with the same operand. [Embassy #7189](https://github.com/embassy-rs/embassy/pull/7189) changed the method with the same receiver and arguments. Independent examples must check the intended behavior before a patch is offered. See the [payout example](../../examples/payouts/README.md).

### New requests without a selected block

[Requests and examples](requests.json) were prepared independently. Six edits, two new functions and two ambiguous requests were sent separately to local Qwen3.5-2B with `inspect --agent`. Expected answers were withheld. A concrete request requires a nonempty patch that passes independent `sync --expect` examples. Ambiguity requires clarification. These examples are partial checks.

The [first run](language-first.json) solved 3/8 concrete tasks, asked three questions, failed once during Rust generation and had one incorrect proposal rejected by examples. One ambiguous request got a question and the other failed generation. After fixing structural replacement and clarifying lost dependencies, the [retest](language-retest.json) still solved 3/8, asked four questions and blocked one wrong proposal. Both ambiguous requests got questions. The million-unit limit remained unsolved.

[Luna low responses](luna-out.json) used one isolated session with all requests and operation descriptions. Eight edits and two clarifications produced 31/31 expected outputs. This setup differs from the local model's separate requests and adapter, so the results do not rank models. The [initial native run](luna-native-initial.json) exposed an open MIR check for `checked_div`. After adding standard `checked_div` and `checked_rem` with `Option::expect`, the [repeat](luna-native.json) matched 26/26 MIR checks and 31 native outputs. Several tasks share the same blocks.

~~~sh
python3 -B pr-lab/workflow/language.py --replies pr-lab/workflow/luna-out.json --native --out .tools/native.json
# Requires mlx-lm and the local model
python3 -B pr-lab/workflow/language.py --out .tools/from-text.json
~~~

Native mode applies each plan in a temporary project and checks compiled outputs against independent examples. Run only trusted code. Replaying replies excludes generation time.

## How often does automated review produce a formal result?

[Measurement](measured.json) covers 16 [revision pairs](sample.md). Run `python3 -B pr-lab/workflow/measure.py --rounds 3 --budget 5s` from the root with the repositories available. Times are medians of three release `review --json` runs, excluding downloads, project builds and browser launch. The range was 41–4,379 ms, with 15 PRs below 382 ms. Parsing and I/O may exceed the verification budget.

There were 1,730 changed paths, 1,432 Rust paths, 2,128 local changes and 2,468 paired functions or methods. These are different units. [Embassy #7248](https://github.com/embassy-rs/embassy/pull/7248) accounts for 2,381 pairs.

| Set | Pairs | Full value checks | Different action graphs | Equal graphs | Graph unresolved |
| --- | ---: | ---: | ---: | ---: | ---: |
| All 16 PRs | 2,468 | 0 | 891 | 112 | 1,465 |
| Other 15 PRs | 87 | 0 | 27 | 1 | 59 |

The [rustc MIR guide](https://rustc-dev-guide.rust-lang.org/mir/index.html) describes the intermediate representation used in later experiments. Source-only graph differences assume corresponding branch outcomes and do not establish reachability. For example, [Tokio #8566](https://github.com/tokio-rs/tokio/pull/8566) moves a wake after a state write, without determining when the scheduler runs the task. [Ratatui #2824](https://github.com/ratatui/ratatui/pull/2824) has equivalent `u16` predicates `width < 1` and `width == 0`.

Of 2,468 pairs, 2,440 have signature or configuration obstacles and 2,285 have several. The remaining 28 have unparsed bodies. These overlapping categories do not predict marginal coverage gains.

## rustc

[Per-PR results](compiler-measured.json) · [Driver](../../compiler/README.md) · [Builds](compiler_build.sh) · [Measurement](compiler_measure.py)

This compares implementations across revisions without independent CircuitPR specifications. It does not measure business correctness or specification compliance.

| Set | Pairs | MIR on both sides | Equal | Different | Open |
| --- | ---: | ---: | ---: | ---: | ---: |
| All 16 | 2,468 | 1,527 | 5 | 1 | 2,462 |
| Embassy #7248 | 2,381 | 1,442 | 5 | 1 | 2,375 |
| Other 15 | 87 | 85 | 0 | 0 | 87 |

The matrix contains 110 successful builds across 55 configurations and two revisions. Ratatui #2808 remains in the PR denominator with zero pairs. Source definitions must match uniquely by file, line and name in a configuration, crate and target. Pairing by review remains an assumption. Thirty-nine pairs have partial data; 902 have no unique definition on either side.

Both sides yielded supported programs for 12 pairs in at least one configuration. Equality requires all found paired configurations to agree. A counterexample in one suffices for difference. Other configurations remain outside the claim.

- Equal functions were `TrngEntCtl::from`, `Resolution::bits`, `PixelFormat::bytes_per_pixel`, `Lsedrv::from` and `SenseKey::from_bits`. The last covers all 256 `u8` values.
- `byte_to_bcd2` returned (1, 16) and (1, 0) for input 10 in five STM32 configurations.
- Four pairs had incomparable domains or types. `Duty::duty` changed variant names. Three of four `to_res` configurations matched. `wait_for_out_packet_memory` is empty on L552 but calls delays on H563.

### Reproduce

**The full build matrix requires macOS and `sandbox-exec`.** There is no Linux host command for it. Linux is a compilation target for Tokio. Use Python 3.12+, authenticated gh, the [release CLI](../../README.md#try-it) and the same active rustc for the driver and all builds. The reference run used rustc 1.100.1 on Apple Silicon. The script checks driver compatibility before compiling upstream crates. Network access is needed for sources and dependencies. Builds execute third-party scripts and procedural macros. Use an isolated machine for untrusted code. The local sandbox-exec restrictions do not provide full isolation.

~~~sh
rustup component add rustc-dev
compiler/build.sh
rustup target add thumbv6m-none-eabi thumbv7em-none-eabihf thumbv8m.main-none-eabihf x86_64-unknown-linux-gnu
lab=pr-lab/workflow
python3 -B "$lab/compiler_sources.py"
mkdir -p .tools/compiler-sample
python3 -B "$lab/compiler_sample.py" --out .tools/compiler-sample/rows.json
export CIRCUIT_LAB="$PWD/.tools/compiler-run-$(date +%s)"
bash "$lab/compiler_build.sh" && python3 -B "$lab/compiler_measure.py" --seconds 5
~~~

Use `bash pr-lab/workflow/compiler_build.sh --list` to inspect the expected base and head builds. The default measurement rejects missing, incomplete or unexpected build directories. Each expected build needs an `ok` marker and at least one nonempty facts file. Every nonempty JSONL file must end in a newline. This checks build slots, not every possible loss of records inside a file.

For archived builds from a different host, pass the original triple to both `--list aarch64-apple-darwin` and the measurement option `--matrix-host aarch64-apple-darwin` (example for Apple Silicon).

**Partial runs.** To investigate a failed build, keep the same exported `CIRCUIT_LAB` and run `python3 -B pr-lab/workflow/compiler_measure.py --allow-partial --out "$CIRCUIT_LAB/partial.json"`. Check `matrix.complete` and the lists `missing`, `incomplete` and `extra` in the report. On PRs with missing or incomplete builds, observed differences count but equality stays open. Partial reports are diagnostic only.

Preserve the original [manifest](pairs.json) and [baseline](composition.json). A complete matrix establishes build coverage only. Verify the compiler version and dependency selections before comparing results.

Separate target directories are required per revision. Some snapshots lack lockfiles and resolve dependencies at execution time. The original run pinned `stm32wb-hci-macros` 0.1.1 for WPAN, used `mcxa256` for MCXA256 and specified `tx-buf-count-4` for nRF91. Five seconds is a per-comparison time budget, with no fixed input count limit. Compact results are tracked, build facts and caches are local.

### Full library experiment

[real_rust.py](real_rust.py) builds `ratatui-core` at [the pinned revision](https://github.com/ratatui/ratatui/blob/b599254609911b51b5a187f0600968c229c613bb/ratatui-core/src/layout/rect.rs#L179-L360) offline from a local clone. It requires cached dependencies, Z3 and built binaries.

~~~sh
python3 -B pr-lab/workflow/real_rust.py --ratatui .tools/pr-lab/graphics/ratatui --html artifacts
~~~

Eight MIR-imported nodes were checked; overloaded `Add<Offset>` remained open. Twelve independently written rectangle rules matched in dev and release, with 96 matching native observations. The [inner example](../../artifacts/rect-inner.html) distinguishes full fields from area: for (0,0,65535,20) and margins (32768,1), Rust returns (32768,1,0,18). The full outputs differ from the experimental rule while area agrees. In the [controlled change](../../artifacts/rect-change.html), wrapping instead of saturating `right` changed it and three callers. Each witness was replayed natively. This was an injected change.

Local performance experiments derive sufficient conditions for equal products and saturating subtraction, checking safety on both sides before using them. Failure to prove the sufficient condition does not imply a difference.

### USB state transitions

The [Embassy USB module](https://github.com/embassy-rs/embassy/blob/52966bdc57dd10d35cc28a9a71c93f2243782652/embassy-stm32/src/usb/double_buffer.rs#L13-L99) was compiled unchanged in a separate library. Its seven methods matched independent rules in both profiles. Native observations matched 72 times after exposing visibility in a copy. Run `real_rust.py` without `--ratatui` for this experiment. The model must respect [operand evaluation order](https://doc.rust-lang.org/reference/expressions.html#evaluation-order-of-operands), [early return](https://doc.rust-lang.org/reference/expressions/operator-expr.html#the-question-mark-operator) and [Future polling](https://doc.rust-lang.org/reference/expressions/await-expr.html). Cancellation, Drop and external effects need separate models.

At `ready=255, head=1, armed=true`, `RxQueue::complete` clears `armed` before panicking in dev, whereas release wraps the counter. This state is unreachable from `new()` under the selected calls. An injected change to `TxQueue::enqueue` preserved the returned value but changed the next buffer. The [report](../../artifacts/buffer.html) shows the shortest path.

The full state walk found six states and 12 transitions per queue. A proved key reduction retained three classes and six transitions. The [resource test](../../tests/resources.rs) adds a call counter and demonstrates why irrelevant fields can cause state explosion. A field is omitted only after checking that varying it preserves correspondence, panic and remaining next-state fields. Representatives retain full state. This is a sufficient condition for the chosen comparison, not general state equivalence.

Calls are sequential without external writes. Panic terminates a path. Interrupts, registers, physical USB and the scheduler are outside the model. The build target is part of the report and cache identity. Cross-target MIR comparison was repeated on Linux; native execution on the Mac was rejected.

### Early return and path growth

[The experiment](real_rust.py) isolates checked arithmetic followed by `?` from [Ratatui](https://github.com/ratatui/ratatui/blob/b599254609911b51b5a187f0600968c229c613bb/ratatui-core/src/buffer/buffer.rs#L349-L357) and [DataFusion](https://github.com/apache/datafusion/blob/30bea7d1d35ca950eac81a83a5eaeb74cb0c1ddf/datafusion/functions/src/datetime/date_trunc.rs#L875-L888). Rules matched MIR over `u16` and `i64` in both profiles, with 28 native observations. This does not cover the full grapheme, calendar or SQL operations.

The translation checks the source `?`, types and transitions in the standard [Option implementation](https://doc.rust-lang.org/src/core/option.rs.html#2865-2894) and [ControlFlow](https://doc.rust-lang.org/src/core/ops/control_flow.rs.html#89-100). Arithmetic assumptions follow [overflow checks](https://doc.rust-lang.org/rustc/codegen-options/index.html#overflow-checks), [integer overflow semantics](https://doc.rust-lang.org/reference/behavior-not-considered-unsafe.html#integer-overflow) and [saturating subtraction](https://doc.rust-lang.org/std/primitive.u16.html#method.saturating_sub). For a synthetic sequence of checked additions and subtractions, merging option presence and payload reduced 10 steps from 13,301 bindings and 9,047,162 JSON bytes to 142 bindings and 38,270 bytes. For 18 and 32 steps it required 254 and 450 bindings. An inductive comparison of intermediate presence and payload let Z3 prove the 32-step comparison in 0.81–0.93 s locally, excluding Cargo. This compares two models of one source, without an independent rule for all steps. Custom Try implementations, unsupported effects and unproved assumptions remain open. [A custom Try control](../../crates/mir/tests/checked_option.rs) shows why printed calls alone cannot identify semantics. [State tests](../../tests/native.rs) detect a write moved across `?` even when both results are `None`. [Proof tests](../../crates/prove/tests/proofs.rs) distinguish an abstract intermediate difference from a reachable witness.

### Composition results and limits

[Composition results](composition.json) cover the same 110 builds. The [reproduction steps](#reproduce) write the new summary to `$CIRCUIT_LAB/summary.json` and individual outcomes to `$CIRCUIT_LAB/summary.details.json`. A custom `--out NAME.json` uses `NAME.details.json` beside it. Use fresh names for both files. The historical reports predate the `matrix` field. Compare the summary with the tracked JSON before updating the baseline.

The original run used `.tools/composed`. Recursive import was introduced during that run. Early builds imported only direct external dependencies. Duplicate parallel artifacts were excluded after checking row equality with multiplicity.

The driver imported 894 dependency definitions across 89 builds, counting repeats across builds. Of 1,218 changed pairs with calls, only two had a supported call program on either side and one had both. In `wait_for_out_packet_memory`, H563 needs the effect of `wait::block_for_ns` while L552 compares empty bodies. No helper-input proof was reused in that pair. The five equal and one different results were reproduced, with zero additional verdicts.

In the previous measurement, 835 pairs with calls had generic parameters or lifetimes. See the [next experiment](../../ROADMAP.md#next-task--find-where-callers-become-unsupported). The 1,083 pairs with such parameters and 168 with Drop overlap other obstacles. Of 304 pairs without calls or Drop, 228 source bodies contain async functions, where constructing a Future does not verify polling or cancellation. Resolve build targets and macro origins for missing definitions, then measure paired definitions and actual closed checks separately. Bind reusable summaries to the resolved instance, build and observable effects. Recheck callers when a dependency changes. Test by changing only a callee and leaving the caller unchanged. Never count matching MIR fingerprints as proofs.

For broader architecture, keep shared branch graphs, model state changes and borrow provenance, and distinguish normal return, panic, cleanup and cancellation. [Aeneas](https://arxiv.org/abs/2206.07185) offers a model for region-aware functional translation. [Partial Contracts Suffice](https://arxiv.org/abs/2607.10291) studies partial contracts in C, whose transfer to Rust needs testing. [Cutpoints](https://dl.acm.org/doi/10.1145/1086228.1086284), [relational verification](https://arxiv.org/abs/1907.03997) and [Kestrel](https://arxiv.org/abs/2404.08106) inform comparisons at shared intermediate values. Such comparisons require an explicit assumption of equal inputs and do not by themselves prove reachability or whole-program equivalence.

### Additional reproduction notes

The [driver example](../watchdog/README.md) illustrates a shared intermediate operand. A local difference under that assumption requires a separate reachability check. The timeout threshold depends on build configuration. [Source checkouts](../physical/README.md) are needed for the checked-arithmetic examples.

~~~sh
python3 -B pr-lab/workflow/real_rust.py --ratatui .tools/pr-lab/graphics/ratatui \
  --datafusion .tools/pr-lab/physical/30bea7d1d35ca950eac81a83a5eaeb74cb0c1ddf
~~~

The [write-back report](../../artifacts/write-back-change.html) illustrates a missing `?` and a divergent action sequence. A matching action graph alone cannot establish values, reachability or cancellation behavior.
