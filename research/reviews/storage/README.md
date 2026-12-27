# redb · allocator synchronization across transactions

## Question and source

[PR #1449](https://github.com/cberner/redb/pull/1449) changes transaction startup in multiprocess mode. A [Codex comment](https://github.com/cberner/redb/pull/1449#discussion_r3942934914) identifies a case where rollback during panic unwinding leaves a repair flag although the last durable commit ID is unchanged. The [author confirmed reproduction](https://github.com/cberner/redb/pull/1449#discussion_r3942947161). The fix is in [78d26c8](https://github.com/cberner/redb/commit/78d26c850d132cffddddb2f4b67ac9c12fc65cd5).

The reviewed [ccd3e2e](https://github.com/cberner/redb/commit/ccd3e2e12f9ebc393ef64a2603460cb4dec82243) and fixed revisions belong to the reordered PR history. The former is not an ancestor of the latter. A direct tree comparison changes `src/db.rs` and `src/tree_store/page_store/page_manager.rs` with 39 additions and 11 deletions.

## Reproduce

From the CircuitPR root run

```sh
cargo build -p circuit
python3 research/reviews/storage/run.py --fetch --prove
```

Git, `gh` access to GitHub, Rust supporting edition 2024, the cached libc Cargo package and Z3 for `--prove` are required. `--fetch` obtains the repository in `.tools/pr-lab/storage`. Subsequent `python3 research/reviews/storage/run.py --prove` runs use local sources and offline Cargo. Each revision builds into a separate target directory. The script checks SHA, tracked file cleanliness and the hash of the file containing the condition. It builds with redb's `experimental-multiprocess` feature, two Cargo workers and no debug symbols. Results are in [results.json](results.json). If libc is not cached, obtain that public package before the first offline build.

The public API is exercised by [probe.rs](probe.rs). One process opens two handles to a temporary database in `MultiWriterProcess` mode. The first rolls back a transaction during a panic, then commits another transaction. The second tries to begin a write. On the reviewed revision it gets an error that the last commit did not write allocator state. On the fix it begins and successfully aborts the transaction.

Three controls pass on both revisions. A clean write, ordinary `abort`, and a panic with an intervening commit by the second handle all yield a successful `begin_write`. This uses the real library with two handles in one process. Separate processes and OS crashes are untested. The scenario follows public actions in the [redb regression test](https://github.com/cberner/redb/blob/78d26c850d132cffddddb2f4b67ac9c12fc65cd5/src/db.rs#L2680-L2705). The full upstream test suite was not run. Offline execution lacked the index for redb 2.6's dev dependency.

## Verify the condition against a schema

With `--prove`, the script extracts the early-return condition from `TransactionalMemory::reload_for_write`. IDs and the repair flag become explicit arguments to a small function. The independent schema requires reloading when the ID changes or repair is needed. CircuitPR compares the function with the schema using MIR and checks the found example on compiled Rust.

In the reviewed version, when IDs are equal and `needs_repair = true`, the schema requires reload and the Rust condition returns `false`. The script requires the exact difference set `header_id == durable_id && needs_repair` and checks an additional SMT query. It is unsatisfiable for inputs where that predicate and the actual difference disagree. This establishes both directions for all pairs of `u64` and both flag values. The fixed condition matches the schema over the entire domain. Reports live in `.tools/pr-lab/storage/proof-review.json`, `predicate-review.json` and `proof-fixed.json`.

The local theorem concerns the extracted condition with explicit arguments. It does not establish which ID and flag combinations are reachable in a live database, whether a lock is held or whether allocator state was written. The two-handle experiment establishes reachability of an important case through panic, a subsequent commit and a write attempt by the other handle. The other three scenarios are controls. A full transition model and proof of the transaction invariant remain open.

To inspect syntactic source flow

```sh
target/debug/circuit -C .tools/pr-lab/storage/fixed flow \
  --entry 'src/tree_store/page_store/page_manager.rs#TransactionalMemory::reload_for_write' \
  --entry 'src/db.rs#sync_to_latest_commit' \
  --before-dir "$PWD/.tools/pr-lab/storage/review" \
  --before-entry 'src/tree_store/page_store/page_manager.rs#TransactionalMemory::reload_for_write' \
  --before-entry 'src/db.rs#sync_to_peer_commit'
```

Flow displays source branches and calls. Full correspondence verification for these functions remains open. They perform I/O, locking and state changes, and the method is not yet extracted into a checkable model. `verify` reports OPEN for both helpers.

## Generalization

Commit version and local handle state are distinct conditions. Equal IDs permit skipping a reload only when the local repair flag is absent. A transition model needs at least the durable commit ID, handle ID, repair flag and presence of a written allocator state. Actions include beginning a write, rollback, panic, commit and a write attempt by another handle.

A state class keyed only by ID merges two distinguishable continuations. The short sequence above exposes the difference. Before merging states, check equal observable responses and successor classes for every allowed action. One-step condition checks help localize the issue. Whole-transaction behavior requires an effects model and an invariant across handles. The observed scenario and explanation apply to the specified revisions.

redb uses MIT or Apache 2.0. Local checkouts support reproduction and can be archived with the reports after the research.
