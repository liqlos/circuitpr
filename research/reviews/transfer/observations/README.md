# Runtime observations

The [packet](observed.json.gz) records repeatable traces from upstream tests on instrumented copies of the ten pinned PR heads in the [transfer study](../README.md). It supplies positive examples for the projected path check. It is not a proof about all inputs or a measurement of PR review quality.

## What is recorded

Each PR has the number of passing tests, suite counts, unstable test names, incomplete trace names, an event inventory and stable nonempty traces. A trace is a sequence of signed event IDs: positive IDs mark function entry or a selected statement; negative IDs mark normal exit from the corresponding entry. The inventory maps each ID to the original file, function and source position. IDs are local to the PR. The `library` suite label means the primary selected harness, which is an integration target for some PRs.

The two runs use the same test selection and one test thread. Tests with different marker streams are excluded; tests with no hits are counted but have no trace. Two streams with unbalanced entry and exit markers are retained as incomplete and must not be treated as complete normal executions. A caught panic can leave such a stream. The collector refuses unknown IDs and unattributed output.

Across the ten heads, 885 tests passed per run. There are 220 stable nonempty streams, including two incomplete streams; five unstable streams were excluded. These counts are test streams, not distinct paths or functions. Most tests did not hit a selected site.

## Scope

The probe selects changed library functions by source file and name, then instruments entries, supported statement positions and normal exits. Name matching can also select another method of the same name in the same file. It skips test modules, const functions and deferred bodies. The source map refers to the original source, while compiler spans in the instrumented MIR refer to rewritten source. The latter is saved alongside each run for alignment.

The instrumentation adds calls, output and a drop guard. It can affect timing, optimization and behavior; these traces are observations of the instrumented build, not a guarantee that every original execution has the same trace. Hidden expressions, macros and unmarked code can make distinct executions share a trace. Aborts and unwinding do not produce normal exits. Tests use selected library configurations on Linux ARM64; no claim is made for other targets or features.

## Reproduce

Use the pinned inputs and cache from the [transfer reproduction](../README.md#reproduce), Docker and the `circuitpr-local-replay` image. Build the probe with Cargo, then use a fresh scratch directory. Review third-party builds before running them. Run from the repository root:

```sh
docker build -t circuitpr-local-replay - < scripts/replay/Dockerfile
cargo build --locked --manifest-path research/reviews/transfer/observations/probe/Cargo.toml --target-dir .tools/transfer-live/probe-target
mkdir -p .tools/transfer-live
cp -R .tools/transfer/cache .tools/transfer-live/cache
python3 -B research/reviews/transfer/observations/prepare.py .tools/transfer .tools/transfer-live .tools/transfer-live/probe-target/debug/probe 603 1158 1384 2098 2197 2207 3177 1274 3626 4214
bash research/reviews/transfer/observations/build.sh "$PWD/.tools/transfer-live" 603 1158 1384 2098 2197 2207 3177 1274 3626 4214
bash research/reviews/transfer/observations/extra.sh "$PWD/.tools/transfer-live" 2207:get_commands 1274:testsuite
bash research/reviews/transfer/observations/link.sh "$PWD/.tools/transfer-live" $(python3 -B -c 'import sys;sys.path.insert(0,"research/reviews/transfer");from ingest import revisions;print(*revisions())')
python3 -B research/reviews/transfer/observations/collect.py .tools/transfer-live .tools/transfer-live/observed.json.gz 603 1158 1384 2098 2197 2207 3177 1274 3626 4214
```

Each scratch case contains `code.mir`, `events.json`, instrumented source overlays and test logs. The build runs offline in a container. Rust 1.100.1 was used; unstable MIR text and dependency resolution can change across versions. Compare the decoded packet and counts if rebuilding in a different environment. The build cache and raw logs are disposable after reproduction.
