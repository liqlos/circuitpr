# Compiler coverage on 16 Rust PRs

[Per-PR results](compiler-measured.json) · [Driver](../../compiler/README.md) · [Builds](compiler_build.sh) · [Measurement](compiler_measure.py)

The [source census](../workflow/README.md#how-often-does-automated-review-produce-a-formal-result) defines the function pairs. The [driver](../../compiler/README.md) emits typed facts. This experiment compares implementations across revisions without independent CircuitPR specifications. It does not measure business correctness or specification compliance.

| Set | Pairs | MIR on both sides | Equal | Different | Open |
| --- | ---: | ---: | ---: | ---: | ---: |
| All 16 | 2,468 | 1,527 | 5 | 1 | 2,462 |
| Embassy #7248 | 2,381 | 1,442 | 5 | 1 | 2,375 |
| Other 15 | 87 | 85 | 0 | 0 | 87 |

The matrix contains 110 successful builds across 55 configurations and two revisions. Ratatui #2808 remains in the PR denominator with zero pairs. Source definitions must match uniquely by file, line and name in a configuration, crate and target. Pairing by review remains an assumption. Thirty-nine pairs have partial data; 902 have no unique definition on either side.

Of 1,218 matched pairs containing calls, two had an imported scalar program containing a call on at least one side. This counts call instructions even if execution never reaches them. Only one pair reached comparison. Across the entire cohort, 12 pairs had supported programs on both sides in at least one configuration. Equality requires all found paired configurations to agree. A counterexample in one suffices for difference. Other configurations remain outside the claim.

- Equal functions were `TrngEntCtl::from`, `Resolution::bits`, `PixelFormat::bytes_per_pixel`, `Lsedrv::from` and `SenseKey::from_bits`. The last covers all 256 `u8` values.
- `byte_to_bcd2` returned (1, 16) and (1, 0) for input 10 in five STM32 configurations.
- Four pairs had incomparable domains or types. `Duty::duty` changed variant names. Three of four `to_res` configurations matched. `wait_for_out_packet_memory` is empty on L552 but calls delays on H563.

## Reproduce

**The full build matrix requires macOS and `sandbox-exec`.** There is no Linux host command for it. Linux is a compilation target for Tokio. Use Python 3.12+, authenticated gh, the [release CLI](../../docs/GUIDE.md#build-the-prototype) and the same active rustc for the driver and all builds. The reference run used rustc 1.100.1 on Apple Silicon. The script checks driver compatibility before compiling upstream crates. Network access is needed for sources and dependencies. Builds execute third-party scripts and procedural macros. Use an isolated machine for untrusted code. The local sandbox-exec restrictions do not provide full isolation.

~~~sh
rustup component add rustc-dev
compiler/build.sh
rustup target add thumbv6m-none-eabi thumbv7em-none-eabihf thumbv8m.main-none-eabihf x86_64-unknown-linux-gnu
lab=research/compiler
python3 -B "$lab/compiler_sources.py"
mkdir -p .tools/compiler-sample
python3 -B "$lab/compiler_sample.py" --out .tools/compiler-sample/rows.json
export CIRCUIT_LAB="$PWD/.tools/compiler-run-$(date +%s)"
bash "$lab/compiler_build.sh" && python3 -B "$lab/compiler_measure.py" --seconds 5
~~~

Use `bash research/compiler/compiler_build.sh --list` to inspect the expected base and head builds. The default measurement rejects missing, incomplete or unexpected build directories. Each expected build needs an `ok` marker and at least one nonempty facts file. Every nonempty JSONL file must end in a newline. This checks build slots, not every possible loss of records inside a file.

**Replay archived facts.** Prepare the pinned sources and census as above. Set `CIRCUIT_LAB` to the archive root containing the numbered PR directories. Use the original host triple, for example on an archive from Apple Silicon:

~~~sh
python3 -B research/compiler/compiler_measure.py --matrix-host aarch64-apple-darwin \
  --out "$(mktemp -d "$PWD/.tools/replay.XXXXXXXX")/summary.json"
~~~

The checkout may move. The reader matches paths below `.tools/compiler-sources/<PR>/<base or head>/` and checks the reviewed text against the local sources. It stops if a build has no facts under the expected prefix. Use the archive that corresponds to the report you are comparing. The initial compiler run and the composition run have different dependency data.

The measurement report includes per-row `diagnostics`, a top-level `first_failures` counter and a descending `failure_operations` ranking. Missing and ambiguous definitions are aggregated by function, side and operation with a `configs` list and `count`; lowering failures retain their configuration, side and MIR location. External failure records are attached to callers by definition hash and configuration, and unmatched rows retain their available lowering diagnostics. The `imports` counters continue to count supported external bodies; failed external records are diagnostics only. This avoids one large dictionary for every missing build while leaving the existing overlapping metrics unchanged. Older archives without driver diagnostics are reported as `legacy`. The details and report files are streamed to new paths; only the current PR's rows are retained in memory.

Add `--shared-cache` for the opt-in cross-build normal-return experiment. The driver must have written the metadata envelopes described in the [compiler guide](../../compiler/README.md#direct-calls-and-reuse); older archives without them remain valid for ordinary replay but have no shared hits. Each comparison then records `cache_hits` for the two build contexts. The cache is keyed by the complete environment and recursive dependency fingerprint, so changed flags, targets, toolchains, drivers or callees do not reuse a stale summary.

**Partial runs.** To investigate a failed build, keep the same exported `CIRCUIT_LAB` and run `python3 -B research/compiler/compiler_measure.py --allow-partial --out "$CIRCUIT_LAB/partial.json"`. Check `matrix.complete` and the lists `missing`, `incomplete` and `extra` in the report. On PRs with missing or incomplete builds, observed differences count but equality stays open. Partial reports are diagnostic only.

Preserve the original [manifest](../workflow/pairs.json) and [baseline](composition.json). A complete matrix establishes build coverage only. Verify the compiler version and dependency selections before comparing results.

Separate target directories are required per revision. Some snapshots lack lockfiles and resolve dependencies at execution time. The original run pinned `stm32wb-hci-macros` 0.1.1 for WPAN, used `mcxa256` for MCXA256 and specified `tx-buf-count-4` for nRF91. Five seconds is a per-comparison time budget, with no fixed input count limit. Compact results are tracked, build facts and caches are local.

## Composition results and limits

[Composition results](composition.json) cover the same 110 builds. The [reproduction steps](#reproduce) write the new summary to `$CIRCUIT_LAB/summary.json` and individual outcomes to `$CIRCUIT_LAB/summary.details.json`. A custom `--out NAME.json` uses `NAME.details.json` beside it. Use fresh names for both files. The historical reports predate the `matrix` field. Compare the summary with the tracked JSON before updating the baseline.

The original run used `.tools/composed`. Recursive import was introduced during that run. Early builds imported only direct external dependencies. Duplicate parallel artifacts were excluded after checking row equality with multiplicity.

The driver imported 894 dependency definitions across 89 builds, counting repeats across builds. In `wait_for_out_packet_memory`, H563 needs the effect of `wait::block_for_ns` while L552 compares empty bodies. No helper-input proof was reused in that pair. The five equal and one different results were reproduced, with zero additional verdicts.

In the previous measurement, 835 pairs with calls had generic parameters or lifetimes. See the [next experiment](../../docs/ROADMAP.md#completed-experiment--find-where-callers-become-unsupported). The 1,083 pairs with such parameters and 168 with Drop overlap other obstacles. Of 304 pairs without calls or Drop, 228 source bodies contain async functions, where constructing a Future does not verify polling or cancellation. Matching MIR fingerprints alone cannot prove equivalence when a callee changes.

For broader architecture, keep shared branch graphs, model state changes and borrow provenance, and distinguish normal return, panic, cleanup and cancellation. [Aeneas](https://arxiv.org/abs/2206.07185) offers a model for region-aware functional translation. [Partial Contracts Suffice](https://arxiv.org/abs/2607.10291) studies partial contracts in C, whose transfer to Rust needs testing. [Cutpoints](https://dl.acm.org/doi/10.1145/1086228.1086284), [relational verification](https://arxiv.org/abs/1907.03997) and [Kestrel](https://arxiv.org/abs/2404.08106) inform comparisons at shared intermediate values. Such comparisons require an explicit assumption of equal inputs and do not by themselves prove reachability or whole-program equivalence.

A local guarded-token replay is preserved in `.tools/caller-matrix-tokens-20261227` and `.tools/caller-matrix-tokens-return-replay.json`. It has 110 accepted builds. After the token-return fix, its totals are 6 equal, 1 different and 2,461 unknown, with `scalar` 15 and `supported_caller` 3. Imports are 968 supported external definitions across 89 builds, versus 960/89 in the preceding lifetime archive; this archive-selection difference is not by itself a verdict change. `Metadata::new` changes from unknown to equal only in the paired `embassy-executor/thumbv7em-none-eabihf-default` configuration, whose token domain has one value; other configurations still have missing definitions. `State::new` has equal evidence in three configurations but remains unknown because H563 and U575 still have unsupported `spi::State` returns. `VrefInt::calibrated_value` remains unknown in the L552 configuration because `stm32_metapac::vrefintcal::Vrefintcal::data` is unavailable. The `byte_to_bcd2(10)` witnesses and H563 `wait::block_for_ns` blocker are unchanged. The tracked `composition.json` baseline is intentionally unchanged.

A second local replay with scalar record shapes is preserved in `.tools/caller-matrix-records-20261227` and `.tools/caller-matrix-records-replay.json`. It also has 110 accepted builds. Its totals are 6 equal, 2 different and 2,460 unknown, with `scalar` 18, `supported_caller` 4 and `composed` 2. Imports are 1,000 supported external definitions across 89 builds, versus 968/89 in the token archive; this is another archive-selection caveat, not a verdict by itself. `RDesInfo::valid` changes from unknown to different in the STM32F407 configuration with witness `[[0, 0]]`, left `1` and right `0`; a native Rust check confirmed `base(0) == true` and `head(0) == false`. `msirange_to_hertz` remains unknown because the record types differ, and `reload_value` remains unknown because of type substitutions and a panic. The earlier `Metadata::new` equality and the `State::new`, `VrefInt::calibrated_value` and H563 blockers remain scoped as described above. The `byte_to_bcd2(10)` witnesses and tracked `composition.json` baseline are unchanged.

A final concrete-generic replay is preserved in `.tools/caller-matrix-generic-records-20261227` and `.tools/caller-matrix-generic-records-replay.json`. It has the same 6 equal, 2 different and 2,460 unknown totals and 1,000/89 imports, but `supported_caller` rises to 5. Only `Flash::new_inner` gains that metric relative to the preceding record replay; it remains unknown because `flash::Config` inputs and `Flash<'_, M>` returns are still unsupported. This extension adds no new equal or different verdict. The earlier token/record results, the `byte_to_bcd2(10)` witnesses and the H563 blocker remain scoped as described above, and the tracked `composition.json` baseline is unchanged.

A final guarded-atomic replay is preserved in `.tools/caller-matrix-atomic-legacy-20261227` and `.tools/caller-matrix-atomic-legacy-replay.json`. It has 110 accepted builds and 2,468 rows, with 4 equal, 2 different and 2,462 unknown. Supported external imports rise to 1,407 definitions across 95 builds versus 1,000/89 in the metadata baseline. The two lost equal verdicts, `TrngEntCtl::from` and `Lsedrv::from`, are fail-closed consequences of changed external PAC revisions and their stable ADT identities, not new atomic verdicts. `RDesInfo::valid` retains its `[[0, 0]]` difference witness, `byte_to_bcd2(10)` retains `(1, 16)` versus `(1, 0)`, and H563 `wait_for_out_packet_memory` remains open on `wait::block_for_ns`. Atomic store/fetch failures remain unsupported at raw-pointer/UnsafeCell projections. The shared-cache replay has zero hits in the six compared contexts; positive independent-build reuse remains covered by the acceptance test. The tracked `composition.json` baseline is unchanged.
