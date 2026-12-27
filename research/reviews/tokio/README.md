# Tokio · PR #8918

## Question and source

This checks a [comment on Runtime::block_on](https://github.com/tokio-rs/tokio/pull/8918#discussion_r4940333387). In the reviewed revision, a ready future can return a value after the runtime shuts down due to a panic. The next commit moves the shutdown check before the first poll. The PR was closed without merging.

* [Base](https://github.com/tokio-rs/tokio/tree/c0187b1b035d88c25f42d1fc3e60011791ad8196)
* [Reviewed revision](https://github.com/tokio-rs/tokio/blob/52b4ac7a93078a1f6de32de5150166e73876d440/tokio/src/runtime/scheduler/multi_thread/mod.rs#L131-L139)
* [Fix in the next commit](https://github.com/tokio-rs/tokio/commit/82a92331abf6e5e40d4b2b8b9f9a88d676626418)
* [Fixed code](https://github.com/tokio-rs/tokio/blob/82a92331abf6e5e40d4b2b8b9f9a88d676626418/tokio/src/runtime/scheduler/multi_thread/mod.rs#L131-L143)

## Reproduce

Run `python3 research/reviews/tokio/run.py` from the root. Requirements are Python 3, Rust 1.85 or newer, `gh` with GitHub access on first run, and the `pin-project-lite 0.2.19` archive in the Cargo cache. The archive is available after `cargo fetch --locked` at the CircuitPR root. Supply its path with `--pin-archive`. Only GitHub archives are saved in `.tools/pr-lab/tokio-native/`. Source hashes are checked against pinned SHA-256 values. Compilation and execution use a separate temporary directory and clean environment, without Cargo build scripts or credentials. Rust compiles the original Tokio sources directly with `rt`, `rt-multi-thread` and `tokio_unstable`. The dependency sources are also compiled directly after archive verification.

The [program](main.rs) creates a multithreaded runtime, triggers a panic in a task and waits for completion. It then checks cancellation of a new task, confirming shutdown is visible. Next it calls `Runtime::block_on` with a ready future that records whether it was polled. The caller's panic is caught. A control run with `UnhandledPanic::Ignore` checks that the future itself works.

## Results and limits

Twelve runs per combination produced

| Revision | Mode | Shutdown visible | Result | Future polled |
|---|---|---|---|---|
| reviewed | ShutdownRuntime | yes | 42 | yes |
| fixed | ShutdownRuntime | yes | panic | no |
| both | Ignore | no | 42 | yes |

This reproduces one event ordering on native Tokio. It does not prove the absence of a race when shutdown occurs during polling. Comparison with the internals uses both source revisions. A diagram needs to expose the first poll and shutdown check in order, even when both versions report shutdown. Archive this directory with the results after review and model validation.
