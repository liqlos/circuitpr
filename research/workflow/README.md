# Development and review workflows

Research on review work, agent proposals and revision tracking. Sources and measurements date to December 2026.

- [Workload and human studies](#observations) explain the motivation.
- [Review updates](#review-revisions) and [agent proposals](#agent-proposals-before-a-pr) test how changes reach a reviewer.
- [Source analysis](#how-often-does-automated-review-produce-a-formal-result) and [compiler measurements](../compiler/README.md) compare revisions on a fixed sample.
- [Reproduce the compiler run](../compiler/README.md#reproduce) or inspect [the effect of composition](../compiler/README.md#composition-results-and-limits).

## Observations

[Cross-module editing in serde_json](handoff/README.md) tests the same three workflows under feature flags, a manual fast path and a partial rollback.

[Editing after handoff](editing/README.md) compares agents working with Rust alone, a rule sheet or an executable schema.

The [Rust sample](sample.md) covers incoming PRs, repeated reviews and differences between the last reviewed commit and head. Public activity cannot measure time spent understanding a change or establish AI authorship. [Developer studies](people.md) cover review pressure, alternatives and the risks of overconfidence and specification drift. [Blind model reviews](../reviews/README.md#results-of-three-series) gave mixed results. No human benefit has been demonstrated.

## Existing tools

| Task | Documented capabilities | Open question |
| --- | --- | --- |
| Follow updates | [GitHub](https://docs.github.com/en/pull-requests/how-tos/review-pull-requests/reviewing-proposed-changes-in-a-pull-request) resets Viewed on edits. [CodeRabbit](https://docs.coderabbit.ai/guides/code-review-overview) reviews new commits and previous findings. [Copilot](https://docs.github.com/en/copilot/how-tos/copilot-on-github/use-copilot-agents/copilot-code-review) supports configurable re-review. | Can an unchanged property be rechecked when a dependency changes? |
| Understand a diff | [Devin Review](https://docs.devin.ai/work-with-devin/devin-review) groups changes. [Semantic Diff and Change Stack](https://www.coderabbit.ai/blog/introducing-semantic-diff) provide summaries and diagrams. | Can a reader choose an input and inspect both outcomes and subsequent effects? |
| Find issues | [Claude Code](https://code.claude.com/docs/en/code-review) checks findings separately. [Codex](https://developers.openai.com/codex/integrations/github) reads project instructions and reviews PRs. | Can a finding be reproduced against the same source and build profile? |
| Start from intent | [Kiro](https://kiro.dev/docs/specs/) produces requirements, designs and tasks. [Spec Kit](https://github.com/github/spec-kit/blob/571736d35db0f0611f2faf90bc0703f2eb632670/README.md) connects specifications to implementation. | Is drift visible on a later edit? |
| Present evidence | [Verifair](https://github.com/romanzdk/verifair/blob/f6b76d28ae999e04378020ebad85c82708222346/README.md) accepts diagrams, risks, checks and human responses. [Oversight](https://github.com/MatiDegli/oversight/blob/25fd9c124c93574fe52817c98a0981f8f7526a46/README.md) describes behavior comparisons and before/after tests. | Can the evidence be independently recomputed? |

These are documented features. No comparative product trial was conducted.

## Research implications

[SpecPath](https://arxiv.org/abs/2608.09799) found history-sensitive failures in 35 of 100 complete blocks passing direct prompting. This motivates checking changes against the current rule independently of chat history. [ORION](https://arxiv.org/abs/2610.35223) separates preservation from intended change. [ARCTIC](https://arxiv.org/abs/2607.29516) prioritizes review regions using inferred intent. Neither inferred intent nor agreement with a reviewer establishes correspondence. See the [evaluation plan](../../docs/design/evaluation.md#experiments).

## Review revisions

[GitLab](https://docs.gitlab.com/user/project/merge_requests/versions/) compares versions, [Gerrit](https://gerrit.googlesource.com/gerrit.git/+/refs/heads/master/Documentation/user-review-ui.txt) creates patch sets after rebase, and [git range-diff](https://git-scm.com/docs/git-range-diff) uses heuristics unsuitable as a machine protocol. [GitHub comments](https://docs.github.com/en/rest/pulls/comments) expose original and current commits. Compare SHA snapshots, retain provenance and distinguish changes inherited from the base. Missing path matches do not prove resolution. [The recorded review relations](last-review.json) distinguish direct descendants from diverged histories.

[Direct continuations](revisited.json) matched the expected SHA pair in 18/18 cases. Of 514 Git entries, 36 overlapped final paths and 27 were Rust. Median network-inclusive time was 4.62 s. After tuning on these cases, 15 PRs produced local signals and three changed documentation in Rust. This is not held-out recall. The three documentation-only changes were [DataFusion #12799](https://github.com/apache/datafusion/pull/12799), [Ruff #13712](https://github.com/astral-sh/ruff/pull/13712) and [Arrow #6542](https://github.com/apache/arrow-rs/pull/6542).

[Diverged histories](diverged.json) initially yielded 6/10 matches in [the first attempt](diverged-first.json). Absolute depth from each SHA yielded 10/10 without changing heuristics. Median time was 5.87 s. Of 1,357 paths, 63 overlapped final paths and 18 were Rust. Two histories dominate the tail. Further tuning identified a CLI argument change in [Cargo #14631](https://github.com/rust-lang/cargo/pull/14631) and a changed `set_inena` argument in [Embassy #4733](https://github.com/embassy-rs/embassy/pull/4733). These were tuning cases. [Ratatui #2124](https://github.com/ratatui/ratatui/pull/2124) changes an impl lifetime outside the function, [Cargo #14677](https://github.com/rust-lang/cargo/pull/14677) changes Markdown, and [Embassy #4735](https://github.com/embassy-rs/embassy/pull/4735) removes a file outside the final paths. Path overlap does not establish intent or authorship.

## Agent proposals before a PR

In [Tokio #8600](https://github.com/tokio-rs/tokio/pull/8600#pullrequestreview-5469759950), Luna low missed a removed reserve check when shown only macros. A second isolated run with surrounding actions noticed it. One PR and two runs do not establish an interface effect. A separate Qwen3.5-2B trial confused quota with fees in a Russian request. Name and term matching helped locate the block, but an unchanged formula was still proposed for a stricter fee threshold. In a separate [Ruff #29032](https://github.com/astral-sh/ruff/pull/29032) revision, an `if` exit became `?` with the same operand. [Embassy #7189](https://github.com/embassy-rs/embassy/pull/7189) changed the method with the same receiver and arguments. Independent examples must check the intended behavior before a patch is offered. See the [payout example](../../examples/payouts/README.md).

### New requests without a selected block

[Requests and examples](requests.json) were prepared independently. Six edits, two new functions and two ambiguous requests were sent separately to local Qwen3.5-2B with `inspect --agent`. Expected answers were withheld. A concrete request requires a nonempty patch that passes independent `sync --expect` examples. Ambiguity requires clarification. These examples are partial checks.

The [first run](language-first.json) solved 3/8 concrete tasks, asked three questions, failed once during Rust generation and had one incorrect proposal rejected by examples. One ambiguous request got a question and the other failed generation. After fixing structural replacement and clarifying lost dependencies, the [retest](language-retest.json) still solved 3/8, asked four questions and blocked one wrong proposal. Both ambiguous requests got questions. The million-unit limit remained unsolved.

[Luna low responses](luna-out.json) used one isolated session with all requests and operation descriptions. Eight edits and two clarifications produced 31/31 expected outputs. This setup differs from the local model's separate requests and adapter, so the results do not rank models. The [initial native run](luna-native-initial.json) exposed an open MIR check for `checked_div`. After adding standard `checked_div` and `checked_rem` with `Option::expect`, the [repeat](luna-native.json) matched 26/26 MIR checks and 31 native outputs. Several tasks share the same blocks.

~~~sh
python3 -B research/workflow/language.py --replies research/workflow/luna-out.json --native --out .tools/native.json
# Requires mlx-lm and the local model
python3 -B research/workflow/language.py --out .tools/from-text.json
~~~

Native mode applies each plan in a temporary project and checks compiled outputs against independent examples. Run only trusted code. Replaying replies excludes generation time.

## How often does automated review produce a formal result?

[Measurement](measured.json) covers 16 [revision pairs](sample.md). Run `python3 -B research/workflow/measure.py --rounds 3 --budget 5s` from the root with the repositories available. Add `--out .tools/review-measure.json` to save a new report. Times are medians of three release `review --json` runs, excluding downloads, project builds and browser launch. The range was 41–4,379 ms, with 15 PRs below 382 ms. Parsing and I/O may exceed the verification budget.

There were 1,730 changed paths, 1,432 Rust paths, 2,128 local changes and 2,468 paired functions or methods. These are different units. [Embassy #7248](https://github.com/embassy-rs/embassy/pull/7248) accounts for 2,381 pairs.

| Set | Pairs | Full value checks | Different action graphs | Equal graphs | Graph unresolved |
| --- | ---: | ---: | ---: | ---: | ---: |
| All 16 PRs | 2,468 | 0 | 891 | 112 | 1,465 |
| Other 15 PRs | 87 | 0 | 27 | 1 | 59 |

The [rustc MIR guide](https://rustc-dev-guide.rust-lang.org/mir/index.html) describes the intermediate representation used in later experiments. Source-only graph differences assume corresponding branch outcomes and do not establish reachability. For example, [Tokio #8566](https://github.com/tokio-rs/tokio/pull/8566) moves a wake after a state write, without determining when the scheduler runs the task. [Ratatui #2824](https://github.com/ratatui/ratatui/pull/2824) has equivalent `u16` predicates `width < 1` and `width == 0`.

Of 2,468 pairs, 2,440 have signature or configuration obstacles and 2,285 have several. The remaining 28 have unparsed bodies. These overlapping categories do not predict marginal coverage gains.

## Full library experiment

[real_rust.py](real_rust.py) builds `ratatui-core` at [the pinned revision](https://github.com/ratatui/ratatui/blob/b599254609911b51b5a187f0600968c229c613bb/ratatui-core/src/layout/rect.rs#L179-L360) offline from a local clone. It requires the pinned Git object in a local Ratatui clone, cached Cargo dependencies, Z3 and built binaries. Clone the repository with `git clone https://github.com/ratatui/ratatui.git .tools/pr-lab/graphics/ratatui` if needed. Fetch dependencies for the pinned revision before the offline run. Set `CIRCUIT_Z3` or put Z3 on PATH.

~~~sh
mkdir -p .tools
run=$(mktemp -d .tools/workflow-XXXXXX)
python3 -B research/workflow/real_rust.py --ratatui .tools/pr-lab/graphics/ratatui --html "$run/html"
~~~

Eight MIR-imported nodes were checked; overloaded `Add<Offset>` remained open. Twelve independently written rectangle rules matched in dev and release, with 96 matching native observations. The [inner example](../../docs/demos/rect-inner.html) distinguishes full fields from area: for (0,0,65535,20) and margins (32768,1), Rust returns (32768,1,0,18). The full outputs differ from the experimental rule while area agrees. In the [controlled change](../../docs/demos/rect-change.html), wrapping instead of saturating `right` changed it and three callers. Each witness was replayed natively. This was an injected change.

Local performance experiments derive sufficient conditions for equal products and saturating subtraction, checking safety on both sides before using them. Failure to prove the sufficient condition does not imply a difference.

## USB state transitions

The [Embassy USB module](https://github.com/embassy-rs/embassy/blob/52966bdc57dd10d35cc28a9a71c93f2243782652/embassy-stm32/src/usb/double_buffer.rs#L13-L99) was compiled unchanged in a separate library. Its seven methods matched independent rules in both profiles. Native observations matched 72 times after exposing visibility in a copy. Run `real_rust.py` without `--ratatui` for this experiment. The model must respect [operand evaluation order](https://doc.rust-lang.org/reference/expressions.html#evaluation-order-of-operands), [early return](https://doc.rust-lang.org/reference/expressions/operator-expr.html#the-question-mark-operator) and [Future polling](https://doc.rust-lang.org/reference/expressions/await-expr.html). Cancellation, Drop and external effects need separate models.

At `ready=255, head=1, armed=true`, `RxQueue::complete` clears `armed` before panicking in dev, whereas release wraps the counter. This state is unreachable from `new()` under the selected calls. An injected change to `TxQueue::enqueue` preserved the returned value but changed the next buffer. The [report](../../docs/demos/buffer.html) shows the shortest path.

The full state walk found six states and 12 transitions per queue. A proved key reduction retained three classes and six transitions. The [resource test](../../apps/circuit/tests/resources.rs) adds a call counter and demonstrates why irrelevant fields can cause state explosion. A field is omitted only after checking that varying it preserves correspondence, panic and remaining next-state fields. Representatives retain full state. This is a sufficient condition for the chosen comparison, not general state equivalence.

Calls are sequential without external writes. Panic terminates a path. Interrupts, registers, physical USB and the scheduler are outside the model. The build target is part of the report and cache identity. Cross-target MIR comparison was repeated on Linux; native execution on the Mac was rejected.

## Early return and path growth

[The experiment](real_rust.py) isolates checked arithmetic followed by `?` from [Ratatui](https://github.com/ratatui/ratatui/blob/b599254609911b51b5a187f0600968c229c613bb/ratatui-core/src/buffer/buffer.rs#L349-L357) and [DataFusion](https://github.com/apache/datafusion/blob/30bea7d1d35ca950eac81a83a5eaeb74cb0c1ddf/datafusion/functions/src/datetime/date_trunc.rs#L875-L888). Rules matched MIR over `u16` and `i64` in both profiles, with 28 native observations. This does not cover the full grapheme, calendar or SQL operations.

The translation checks the source `?`, types and transitions in the standard [Option implementation](https://doc.rust-lang.org/src/core/option.rs.html#2865-2894) and [ControlFlow](https://doc.rust-lang.org/src/core/ops/control_flow.rs.html#89-100). Arithmetic assumptions follow [overflow checks](https://doc.rust-lang.org/rustc/codegen-options/index.html#overflow-checks), [integer overflow semantics](https://doc.rust-lang.org/reference/behavior-not-considered-unsafe.html#integer-overflow) and [saturating subtraction](https://doc.rust-lang.org/std/primitive.u16.html#method.saturating_sub). For a synthetic sequence of checked additions and subtractions, merging option presence and payload reduced 10 steps from 13,301 bindings and 9,047,162 JSON bytes to 142 bindings and 38,270 bytes. For 18 and 32 steps it required 254 and 450 bindings. An inductive comparison of intermediate presence and payload let Z3 prove the 32-step comparison in 0.81–0.93 s locally, excluding Cargo. This compares two models of one source, without an independent rule for all steps. Custom Try implementations, unsupported effects and unproved assumptions remain open. [A custom Try control](../../crates/mir/tests/checked_option.rs) shows why printed calls alone cannot identify semantics. [State tests](../../apps/circuit/tests/native.rs) detect a write moved across `?` even when both results are `None`. [Proof tests](../../crates/prove/tests/proofs.rs) distinguish an abstract intermediate difference from a reachable witness.

### Additional reproduction notes

The [driver example](../reviews/watchdog/README.md) illustrates a shared intermediate operand. A local difference under that assumption requires a separate reachability check. The timeout threshold depends on build configuration. [Source checkouts](../reviews/physical/README.md) are needed for the checked-arithmetic examples.

~~~sh
mkdir -p .tools
run=$(mktemp -d .tools/workflow-XXXXXX)
python3 -B research/workflow/real_rust.py --html "$run/html" --ratatui .tools/pr-lab/graphics/ratatui \
  --datafusion .tools/pr-lab/physical/30bea7d1d35ca950eac81a83a5eaeb74cb0c1ddf
~~~

HTML output must be a new directory. Saved reports in `docs/demos` are updated only by explicitly copying reviewed outputs there. The [write-back report](../../docs/demos/write-back-change.html) illustrates a missing `?` and a divergent action sequence. A matching action graph alone cannot establish values, reachability or cancellation behavior.
