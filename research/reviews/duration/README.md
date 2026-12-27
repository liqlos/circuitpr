# Chrono · nanosecond boundary

## Question

This small example tests the representation of a numeric condition. It builds three constructor versions and records [results](results.tsv). Archive it with the blind comparison results.

## Sources

* [PR #1337](https://github.com/chronotope/chrono/pull/1337) added `Duration::new`.
* The [comment](https://github.com/chronotope/chrono/pull/1337#discussion_r1475695141) identifies a mismatch between the description and comparison. It was posted on February 2, 2024, after the February 1 merge.
* The [reviewed revision](https://github.com/chronotope/chrono/blob/addcf663c0a6732b06516c43098b675431990ced/src/duration.rs#L81-L94) contains `nanos > 1_000_000_000`. The [fix's immediate parent](https://github.com/chronotope/chrono/blob/f8488762482f1ef01c5bedf20ffaa7f8666bf09e/src/duration.rs#L81-L94) has the same constructor body after visibility changed from `pub(crate)` to `pub`.
* The [fix commit](https://github.com/chronotope/chrono/commit/ae695a412ce8682639b461b3a521579729379e4e) replaces `>` with `>=`.

## Results

With `secs=0` and `nanos=1_000_000_000`, the original returns `Some` with an out-of-range nanosecond value. The fix returns `None`. Results agree for the adjacent values 999 999 999 and 1 000 000 001.

## Reproduce

Run `python3 research/reviews/duration/run.py` from the root. The script uses raw files in `.tools/pr-lab/time/chrono-duration-<SHA>.rs`, fetching missing files via `gh api`. `--fetch` downloads them again. `--output NEW.tsv` creates a new TSV.

The script extracts exact struct, constant and constructor declarations from each version. A wrapper inside the module calls the original constructor with its original visibility and returns the result fields. Rustc compiles three independent modules. The table contains 121 pairs at second and nanosecond boundaries, including type extremes. Six rows differ. Source hashes are checked before extraction.

This executes the original constructor and constants in isolation. It does not test a full Chrono build or other methods. Chrono sources use MIT or Apache 2.0.

## Verify the schema and difference region

Build the CLI and run from the root

```sh
export PATH="$PWD/.tools/bin:$PATH"
export DYLD_LIBRARY_PATH="$(rustc --print sysroot)/lib"
export CIRCUIT_Z3="$PWD/.tools/bin/z3"
cargo build -p circuit
python3 research/reviews/duration/prove.py
```

The script builds an independent schema for the normalized range from millisecond bounds, extracts the wrapper's computation from rustc MIR with `verify --mir --release --native` and compares all `i64 × u32` pairs. Native execution confirms the found input on the compiled wrapper. For the reviewed revision and its immediate parent, the check requires one fully covered difference region with inclusive bounds

* `secs ∈ [-9223372036854776, 9223372036854774]`
* `nanos = 1000000000`

For the fixed revision, results and panic behavior match the schema. Completeness means the SMT check excludes differences outside the rectangle and confirms them at every point inside. This claim applies to the supported extracted computation and specified contract. The full Chrono library and other methods are outside the check.

On an Apple M1 Pro (arm64), rustc 1.100.1 and Z3 4.15.4, one run took 1.81 s after building the CLI, including preparation and compilation of three projects. Verification took 163, 166 and 30 ms with 16, 16 and 3 solver queries respectively. Timing depends on the machine and cache state.
