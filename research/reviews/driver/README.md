# SD/MMC · cluster lifecycle

## Question and source

[PR #256](https://github.com/rust-embedded-community/embedded-sdmmc-rs/pull/256) changes FAT-chain management in a real driver. It spans nine files and six commits. The author found leaks on deletion and an incorrect count after truncation. The [discussion](https://github.com/rust-embedded-community/embedded-sdmmc-rs/pull/256#discussion_r4238455013) distinguishes freeing a whole chain from detaching its tail. The [base a124253](https://github.com/rust-embedded-community/embedded-sdmmc-rs/commit/a1242532fc450a5a27a0262dfefffbdb4d4457e4) and [fix e340414](https://github.com/rust-embedded-community/embedded-sdmmc-rs/commit/e340414fd84627ae1b918d629708b359fbd60cf2) represent the PR base and result. They do not represent a single line before and after a comment.

## Reproduce

From the project root run

```sh
python3 research/reviews/driver/run.py --upstream
python3 research/reviews/driver/chain_model.py
```

The first run requires Python 3 with the `tarfile` data filter, Rust 1.87 or newer, `gh`, and access to GitHub and crates.io. Sources are fetched by pinned SHA through `gh api` and tree contents checked with SHA-256. For an offline rerun use `--offline --upstream`. Dependencies are pinned in [Cargo.lock](Cargo.lock). Add `--output PATH` to write the [table](results.json) to a new file. Checkouts, Cargo cache and separate target directories live in `.tools/pr-lab/driver/`. Separate targets prevent Cargo from reusing artifacts of a same-named package from another revision. Builds receive a clean environment without user tokens.

The [probe](probe.rs) builds the full library for each version. It uses the upstream RAM BlockDevice and FAT32 image, writes 8192 bytes, deletes the file, writes again and opens it with truncation. After closing the volume, FSInfo and free FAT entries are checked separately. The fix passes and the base fails. The upstream `truncate_counts_every_freed_cluster` test runs with `--upstream`. The RAM image takes about 512 MiB and versions run sequentially.

In the [table](results.json), after deletion the base retains 81459 free clusters and the fix returns 81461. After truncation the base FAT contains 81458 free clusters while FSInfo reports 81457. In the fix both are 81460. Truncating a two-cluster file preserves the first cluster. This check covers the given image and sequence. It does not test the electrical SD interface, actual write durability or arbitrary damaged volumes.

## Verification architecture

The model state contains the directory root reference, links between allocated clusters and a known or unknown free-cluster count. State transitions and observable effects matter for each operation.

* Deletion removes the directory reference and frees the entire chain.
* Truncation detaches the tail, updates the length and frees the tail. The first cluster remains allocated to the file.
* A chain reachable from the directory contains no free clusters. A known count matches the number of free FAT entries. An unreliable count may be unknown.
* Failure between actions can leave unreachable allocated clusters. Operation order and permitted failure consequences are specified separately. A power-loss durability guarantee requires information about caching, sector atomicity and actual write order.

[chain_model.py](chain_model.py) enumerates finite chains of length 1–4 and failure before each action. It checks reachability and the count over 56 prefixes. In 38 prefixes unreachable allocated clusters remain. These are steps and outcomes of an ordering model. Directory entry length, buffering and interruption between individual sector writes are outside its scope.

## CircuitPR representation

The shared selector is `embedded-sdmmc/src/volume_mgr.rs#VolumeManager::delete_entry_in_dir`. The next method is `embedded-sdmmc/src/fat/volume.rs#FatVolume::truncate_cluster_chain` for the base and `#FatVolume::free_cluster_chain` for the fix. `circuit flow` shows branches and changed lines. Method calls, buffer changes and device writes remain syntactic observations. `inspect --entry` returns zero functions for these generic methods, so an editable scalar schema and correspondence proof remain open.

Sources and image use upstream MIT/Apache-2.0 licenses. Archive this directory with the research when the experiment is no longer needed.
