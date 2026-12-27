# DataFusion · partition queues and join statistics

## Question and scope

When does a queued batch release its resources, and when can the optimizer replace a query with a constant? This directory contains two reproducible experiments with the standard DataFusion executor. Sources and results refer to pinned revision pairs. Source copies and builds in `.tools/pr-lab/physical` can be archived after validation and retrieved again by SHA.

## Batch lifecycle when the receiver stops

[DataFusion #27896](https://github.com/apache/datafusion/pull/27896#discussion_r4986694933) compares adjacent commits [4be10593](https://github.com/apache/datafusion/commit/4be10593e87e04364389b01bcd756754f0af3640) and [11673761](https://github.com/apache/datafusion/commit/11673761a9e6e06e241e8cb36a6e78f442fb50a6). The fix's test is ported to the earlier revision with the required import and batch constructor. Both versions add identical observations. The standard `CoalescePartitionsExec` executor runs with four partitions. When the queue is full and the consumer does not read, the next send waits.

Of eight created batches, suspended tasks retained four at measurement time before the fix and zero afterward. Five runs per side produced identical values. These observations use weak references. Bytes, peak RSS and throughput were not measured. The order of releasing the last reference relative to `await` matters. Equal return values cannot reveal it.

## When the optimizer replaces a query result

[DataFusion #28730](https://github.com/apache/datafusion/pull/28730#discussion_r5058120743) compares the [common base and result](https://github.com/apache/datafusion/compare/f72a45b370589a349a9c8345db68819f7aeb56b0...30bea7d1d35ca950eac81a83a5eaeb74cb0c1ddf). This comparison is broader than a commit pair around one comment. The [runner](join.rs) creates a `SessionContext` and runs identical data preparation and 13 SELECTs from [joins.slt](https://github.com/apache/datafusion/blob/30bea7d1d35ca950eac81a83a5eaeb74cb0c1ddf/datafusion/sqllogictest/test_files/joins.slt) on both builds. It selects scalar results from the key-statistics block, excluding empty tables and plan-only checks. The run uses SQL and Parquet.

Twelve of 13 queries differ from the expected test result on the base and zero on the final version. When joining on a nonunique key, ten rows each have two matches. The old substitution of constant 10 changes the `SUM` answer. Actual aggregation gives 20. The model needs to distinguish an estimate of distinct values from a claim of an exact result. Old and new plans, SQL and expected and observed values are in [results](results.json).

## Reproduce

From the root run `python3 -B research/reviews/physical/run.py --rounds 5 --output .tools/datafusion-replay.json` with an unused output name. Requirements include `gh`, Cargo, rustc and space for four builds. The [script](run.py) fetches a tarball per SHA, works on copies, runs tests for trusted revisions with `cargo test --locked` and checks expected differences. Downloading and building the project occurs only in this laboratory experiment. Ordinary `circuit review` does not run PR tests.
