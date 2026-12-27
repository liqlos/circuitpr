# DataFusion: SUM statistics

## Question and method

Material for blind comparison of a SQL aggregate change. `sources/` holds exact snapshots of `datafusion/functions-aggregate/src/sum.rs`. `harness.rs` and `run.py` execute the unmodified extracted `Sum::value_from_stats` method with a small type adapter. `results.tsv` contains inputs, results from both versions and an independent expectation. Archive after comparison, keeping snapshots for reproduction. Licenses and notices are included.

## Independent review contract

The method attempts to replace SUM with a literal using column statistics. It returns a value only when exact information suffices. `None` declines substitution. SQL SUM returns NULL for empty or all-null input. A nonempty set with non-null values can sum to zero.

Selector: `datafusion/functions-aggregate/src/sum.rs#Sum::value_from_stats`.

## Reference and provenance

[PR #28780](https://github.com/apache/datafusion/pull/28780), [inline review](https://github.com/apache/datafusion/pull/28780#discussion_r5062296089). On December 27, 2026, the PR was open. The fix is in PR history, with no confirmed release. [Reviewed version](https://github.com/apache/datafusion/blob/9ebc2891e8028b2ec99147628027cefe7c73abbe/datafusion/functions-aggregate/src/sum.rs), [fix](https://github.com/apache/datafusion/commit/e8a83fa47e19757525c58cc33c02bd9b6f77ab2c). In the reviewed version, `ScalarValue` comparison distinguishes the bits of `-0.0` and `+0.0`. With an unknown non-null count, a statistic of `-0.0` is incorrectly treated as evidence of a value. For `sum_value = Exact(Float64(-0.0))` and unknown `num_rows` and `null_count`, the method returns literal `-0.0` instead of declining substitution. The fix normalizes zero before comparison. With unknown counts it returns `None` and leaves computation to the executor. Proven absence returns `Some` with a typed NULL.

## Reproduce and scope

Run `python3 research/reviews/query/run.py` with Python 3 and Rust supporting edition 2024. To write a new TSV use `python3 research/reviews/query/run.py --output /path/to/new.tsv`. No network or DataFusion build is needed. The script checks snapshot hashes, extracts the method and compiles it with `rustc` in a clean environment. The run covers 278 valid combinations, with 14 reviewed-version differences and zero fixed-version differences against the independent oracle.

This experiment uses manual adapters for `ScalarValue`, expressions, types and `Precision`, including bitwise comparison and zero normalization. Planner integration, statistics from real providers and all DataFusion types are outside the test. Unknown and inexact counts are represented separately, and impossible combinations of exact counts are excluded. Original tests and implementation are available through the links above.
