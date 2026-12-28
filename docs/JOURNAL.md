# CircuitPR work journal

Newest checkpoint first. [Recovery instructions](../AGENTS.md) · [Project priorities](ROADMAP.md)

## 2026-12-28 05:45 UTC · Complete · Materialized project layout verified

- Branch `main`, current local commit `1511adfa1fa0ac19e7f6c37d6fee11ba1dea404d`, ahead of `origin/main` by twenty-two and not pushed; UTC is 05:45:41. `scripts/review_pr.py` now places `repository.git`, `base-project` and `head-project` in sibling directories under the temporary run, avoiding Cargo’s bare-parent fingerprint failure while retaining disk accounting. All ten PR-reader tests, 31 compiler tests, nine measurement tests, full workspace tests, root/driver clippy, formatting and diff checks pass. With the required toolchain `LD_LIBRARY_PATH`, stabby #150 produced `.tools/stabby-150-mir-layout-final.html` and `.json`; both engines are `rustc-mir`, and the rendered report was browser-verified. `Layout::concat` remains explicitly open on its unsupported owner and effects. Nearcore #16963 remains running in background PID `12710`; no result is claimed. Changed paths for this checkpoint: `scripts/review_pr.py`, `docs/JOURNAL.md` and ignored `.tools/continuation-progress.md`.
- Next concrete action: save the authorized local commit, then collect the nearcore background result without starting a duplicate job. No push is performed.

## 2026-12-28 05:18 UTC · Active · Materialized project layout fix

- Branch `main`, current local commit `1511adfa1fa0ac19e7f6c37d6fee11ba1dea404d`, ahead of `origin/main` by twenty-two and not pushed; UTC is 05:18:28. Both stabby and nearcore builds failed before MIR because Cargo treated the temporary bare repository as the project’s parent and could not determine build-script fingerprints. The next change places `repository.git`, `base-project` and `head-project` in separate sibling directories under the temporary run, while retaining the same disk budget. Changed paths for this checkpoint: `docs/JOURNAL.md` and ignored `.tools/continuation-progress.md`.
- Next concrete action: update `scripts/review_pr.py`, run its tests, and retry stabby/nearcore to verify that Cargo no longer sees a bare parent repository.

## 2026-12-28 05:17 UTC · Active · nearcore arithmetic experiment

- Branch `main`, current local commit `1511adfa1fa0ac19e7f6c37d6fee11ba1dea404d`, ahead of `origin/main` by twenty-two and not pushed; UTC is 05:17:27. The next independent candidate is `near/nearcore#16963`, base `13eba0a1ffa0f4b2b142c14cd7ddcab32072b935`, head `b99fe2c465229a90602f09c90d61364012bf068c`. Its shared approval-verification change replaces unchecked `prev_block_height + 1` with `checked_add`; custom argument and callee types must remain explicit if MIR cannot model them. Changed paths for this checkpoint: `docs/JOURNAL.md` and ignored `.tools/continuation-progress.md`.
- Next concrete action: run the materialized MIR adapter with the exact shared function and preserve any build or extraction boundary.

## 2026-12-28 05:17 UTC · Complete · Stale lockfile handling verified

- Branch `main`, current local commit `e03dae3555d2b62335ca0085b0a3010882aced6f`, ahead of `origin/main` by twenty-one and not pushed; UTC is 05:17:09. `scripts/review_pr.py` now checks an existing `Cargo.lock` with full locked Cargo metadata, regenerates only when Cargo reports `cannot update the lock file`, and keeps other metadata errors fail-closed. `scripts/test_review_pr.py` covers missing, valid, stale and unrelated-error cases. All ten PR-reader tests, 31 compiler tests and nine measurement tests pass. Retrying slotmap #172 gets past lockfile handling and reaches the already recorded missing shared constructor symbol; it still has no MIR proof. Changed paths for this checkpoint: `scripts/review_pr.py`, `scripts/test_review_pr.py`, `docs/JOURNAL.md` and ignored `.tools/continuation-progress.md`.
- Next concrete action: save the authorized local commit and continue project work through the eight-hour boundary. No push is performed.

## 2026-12-28 05:15 UTC · Active · Owner confirmed open objective

- Branch `main`, current local commit `e03dae3555d2b62335ca0085b0a3010882aced6f`, ahead of `origin/main` by twenty-one and not pushed; UTC at the new user direction is 05:15:10. Aleksei confirmed that the session goal remains open and requires work through the end of this run, with UTC rechecked before every completion claim. The existing eight-hour review remains 11:29:51 UTC; the current timer is still pending. Changed paths for this checkpoint: `docs/JOURNAL.md` and ignored `.tools/continuation-progress.md`.
- Next concrete action: continue project experiments and verification without sending an early completion message; stop the timer before the final response.

## 2026-12-28 05:14 UTC · Active · Boundary preparation

- Branch `main`, current local commit `fdd3834d689d441758fda108b1afbb15b0e8d618`, ahead of `origin/main` by twenty and not pushed; UTC is 05:14:25. Final verification has passed, and a dedicated browser session confirmed that `.tools/embedded-graphics-832-mir-reviewed.html` displays the exact PR link, proved behavior, SMT query and explicit uncovered coverage. The remaining objective is to continue autonomously to 11:29:51 UTC and then recheck the time, Git state and open evidence before the completion assessment. Changed paths for this checkpoint: `docs/JOURNAL.md` and ignored `.tools/continuation-progress.md`.
- Next concrete action: arm a model-free boundary wait, preserve the local state, and perform the final UTC/Git/evidence review when it wakes. No human pilot result is claimed.

## 2026-12-28 05:14 UTC · Blocked · stabby MIR owner boundary

- Branch `main`, current local commit `41e25750269a5b7b682851bb94e94033665066fd`, ahead of `origin/main` by nineteen and not pushed; UTC is 05:14:03. The materialized adapter for `ZettaScaleLabs/stabby#150`, base `8bfa5cbead9c63a8ed9293eed5e5151d72f53733`, head `f9f89acd90bf2fa50a62777fecc5589d833e6d6d`, was stopped by Cargo build-script fingerprinting inside the temporary bare repository. A separate materialized head build succeeded, but `alloc::Layout::concat` remained opaque with `conditional, generated or generic owner is unsupported`. `.tools/stabby-150-head.json` and `.tools/stabby-150-review.html` preserve the diagnostics and source-level review; no before/after MIR proof is claimed. Changed paths for this checkpoint: `research/reviews/pilot.md`, `docs/JOURNAL.md` and ignored `.tools/continuation-progress.md`.
- Next concrete action: continue the remaining objective work through 11:29:51 UTC with the verified pure-PR evidence and explicit open boundaries. No push is performed.

## 2026-12-28 05:12 UTC · Complete · Fresh cohort materials verified

- Branch `main`, current local commit `5045226ddfe4c0236c982c5fc9e5ee08f903bc86`, ahead of `origin/main` by eighteen and not pushed; UTC is 05:12:03. Generated and preserved ordinary source-level reports `.tools/sbtc-2225-review.html`, `.tools/s2n-quic-3480-review.html` and `.tools/slotmap-172-review.html`. Added all three cases to `research/reviews/pilot.md` with exact revisions and their MIR/native boundaries. A dedicated headless browser session verified the rendered titles, changed-function panels and explicit statement that tests, builds, effects and specification correspondence are not checked; the session was closed. These are source-level materials, not human pilot results or Rust schema proofs. Changed paths for this checkpoint: `research/reviews/pilot.md`, `docs/JOURNAL.md` and ignored `.tools/continuation-progress.md`.
- Next concrete action: save the authorized local commit and continue the full objective run through 11:29:51 UTC. No push is performed.

## 2026-12-28 05:10 UTC · Blocked · slotmap MIR cohort case

- Branch `main`, current local commit `524767dcfa2f2a5410630cdef981e64f4c11af92`, ahead of `origin/main` by seventeen and not pushed; UTC is 05:10:50. The materialized adapter for `orlp/slotmap#172`, base `eccedefc5e09746944678ddcb854d1d709abb444`, head `775bd6b2b0ee4a9894ff75e11b2d8b319d6573d7`, stopped before MIR because the archived `Cargo.lock` is stale for the installed Cargo and `--locked` cannot update it. Regenerating the lockfile in a separate materialized copy allowed the Cargo build, but the source index exposed no shared `with_capacity_and_key` symbol; only conditional test symbols were available. `.tools/slotmap-172-inspect.json` preserves that inspection. No before/after MIR proof is claimed, and the loader’s existing missing-lockfile-only contract was not changed. Changed paths for this checkpoint: `docs/JOURNAL.md` and ignored `.tools/continuation-progress.md`.
- Next concrete action: continue with a supported pure correction or an explicit observation model through 11:29:51 UTC. No push is performed.

## 2026-12-28 05:09 UTC · Complete · MIR review fixes verified

- Branch `main`, starting local commit `fd3361445b6253e9f84f7a41198ddf4c9da2f2be`, current local commit `2b34ac61d807383462bf3129c3d44ad57e03b73d`, ahead of `origin/main` by sixteen and not pushed; UTC is 05:09:08. A read-only background review found missing `div_ceil` formula parsing, inconsistent signed validation, broad MIR text replacement, optional solver coverage and target-label-only regression coverage. The implementation now parses free and method `div_ceil` formulas, rejects signed ceiling division during validation, normalizes only MIR type/literal tokens while preserving names such as `usize_helper` and `usize`, and advances the scanner by whole UTF-8 characters. The generation test asserts proved/open outcomes explicitly, and the target regression executes 32-bit increment boundaries. Changed paths: `crates/execute/src/formula.rs`, `crates/execute/src/lib.rs`, `crates/execute/tests/roundtrip.rs`, `crates/mir/src/lib.rs`, `crates/mir/tests/extraction.rs`, `crates/model/src/lib.rs`, `apps/circuit/tests/generation.rs`, `docs/JOURNAL.md` and ignored `.tools/continuation-progress.md`.
- The first full workspace run exposed a UTF-8 slicing panic in the new normalizer through the composition test; the fix and Unicode regression pass. Final verification passed full `cargo test --workspace -- --include-ignored`, root and driver clippy, 31 compiler tests, 9 measurement tests, seven PR-reader tests, focused generation tests with and without Z3, formatting and diff checks.
- Revalidated real evidence with the current code: `.tools/embedded-graphics-832-mir-reviewed.html` and `.json` prove both sides of `bytes_per_row` while retaining `CHANGELOG.md` as uncovered; `.tools/embedded-graphics-832-roundtrip-reviewed/verify.json` proves the generated-helper roundtrip with two matching native panic observations and zero uncovered functions. The s2n-quic experiment remains open on `owner field must be a primitive scalar`, not a proof.
- Next concrete action: save the authorized local commit and continue the full objective run through 11:29:51 UTC. No push is performed.

## 2026-12-28 05:07 UTC · Complete · s2n-quic MIR comparison remains open

- Branch `main`, current local commit `e0384bece3293aafe12cf68d24b95d0346dba803`, ahead of `origin/main` by fifteen and not pushed; UTC is 05:07:22. The materialized comparison of `aws/s2n-quic#3480`, base `a8383ab9d27c7bf5e5612bc7bb4e6e0d9bf33b60`, head `e31517de006592cc523107e1a382fe732511bf7f`, uses the shared entry `s2n_quic_core::time::timestamp::Timestamp::checked_add`. Both engines are `rustc-mir`, but the node remains opaque with `owner field must be a primitive scalar` and is open on external effects. `.tools/s2n-quic-3480-mir-checked.html` and `.json` preserve the report; no proof is claimed. The earlier head-only `try_from_duration_impl` lookup failure was not treated as a comparison result. Changed paths for this checkpoint: `docs/JOURNAL.md` and ignored `.tools/continuation-progress.md`.
- Next concrete action: continue with another supported pure correction or an explicit observation model through 11:29:51 UTC. No push is performed.

## 2026-12-28 04:48 UTC · Complete · Real PR schema roundtrip verified

- Branch `main`, current local commit `fefe09a499555d959cdbcb840eecc8c77b4c14b8`, ahead of `origin/main` by thirteen and not pushed; UTC is 04:48:01. A materialized MIR run of `stacks-sbtc/sbtc#2225` produced `rustc-mir` on both revisions, but `sbtc::idpack::codec::decoder::decode_bitmap` remains open with unsupported input type `&[u8]`; `.tools/sbtc-2225-mir.html` and `.json` preserve that result and no proof is claimed. The next experiment extracted the proved `embedded-graphics#832` schema, made a standalone generated-implementation copy, and ran `compile`, `lift` and `verify --mir --native --strict`. The preserved archive is `.tools/embedded-graphics-832-roundtrip/`; strict MIR verification is proved, native replay has two matching panic observations and no differences, and uncovered functions are zero. This is a focused generated-helper roundtrip, not a full upstream patch or a claim about preserving the upstream manual file. Changed paths for this checkpoint: `docs/JOURNAL.md`, `docs/ROADMAP.md`, `research/reviews/embedded-graphics/README.md`, `research/reviews/pilot.md` and ignored `.tools/continuation-progress.md`.
- Next concrete action: save the authorized local commit and continue the full objective run through 11:29:51 UTC. No push is performed.

## 2026-12-28 04:39 UTC · Complete · Generated review browser verified

- Branch `main`, current local commit `51c52a87a4647524059ffcf56b76989dce1227bf`, ahead of `origin/main` by twelve and not pushed; UTC is 04:39:20. Opened `.tools/embedded-graphics-832-mir-final.html` in a dedicated headless browser session. The rendered review contains the exact PR URL `https://github.com/embedded-graphics/embedded-graphics/pull/832`, the proved behavior panel, SMT-LIB query and explicit coverage fragments, including the unavailable changelog and unmapped source ranges. Temporary browser sessions were closed. Changed paths for this checkpoint: `docs/JOURNAL.md` and ignored `.tools/continuation-progress.md`.
- Next concrete action: save this verification checkpoint and continue the remaining objective work through 11:29:51 UTC. No push is performed.

## 2026-12-28 04:38 UTC · Complete · Fresh PR MIR and 32-bit native evidence verified

- Branch `main`, current local commit `6928313ae5e9aa48a86ce937a25dbd5aec186468`, ahead of `origin/main` by eleven and not pushed; UTC is 04:38:05. Added `research/reviews/embedded-graphics/run.py` and README for the pinned `embedded-graphics#832` correction. The native i686 replay executes six cases with overflow checks and independent expected values: four large-input cases are base panics versus correct head results, while two controls match. Output: `.tools/embedded-graphics-832-native-i686.json`. This is native behavioral evidence, not a MIR proof or full upstream test run. The roadmap and pilot cohort now record the new case and its boundaries. Changed paths for this checkpoint: `research/reviews/embedded-graphics/run.py`, `research/reviews/embedded-graphics/README.md`, `docs/JOURNAL.md`, `docs/ROADMAP.md`, `research/reviews/pilot.md` and ignored `.tools/continuation-progress.md`.
- Existing MIR evidence remains separate: `.tools/embedded-graphics-832-mir-final.html` and `.json` prove the helper on x86_64, while `.tools/embedded-graphics-832-mir-i686.html` and `.json` remain open with `result types differ`.
- Next concrete action: save the authorized local commit and continue the full objective run through 11:29:51 UTC. No push is performed.

## 2026-12-28 04:37 UTC · Active · 32-bit native replay started

- Branch `main`, current local commit `6928313ae5e9aa48a86ce937a25dbd5aec186468`, ahead of `origin/main` by eleven and not pushed; UTC is 04:37:24. The i686 MIR comparison remains open on the changed result types. Project-local 32-bit libc and GCC files now allow a small native executable to link and run through the unpacked loader. The next experiment will replay the exact base/head `bytes_per_row` sources with overflow checks and independent expected values. Changed paths for this checkpoint: `docs/JOURNAL.md` and ignored `.tools/continuation-progress.md`.
- Next concrete action: add a reproducible native replay, preserve its JSON, and keep it distinct from the MIR proof and the unresolved interface comparison.

## 2026-12-28 04:34 UTC · Complete · Div_ceil bidirectional roundtrip verified

- Branch `main`, current local commit `ccfbe388cb30b17d0c846589c9c96a4e2b1b5e71`, ahead of `origin/main` by ten and not pushed; UTC is 04:34:52. Added unsigned `div_ceil` recognition to the source lifter, updated the shared schema format documentation, and added `ceiling_division_roundtrips_through_generated_rust` in `apps/circuit/tests/generation.rs`. The regression generates Rust from a schema, compiles it, reimports it and verifies it with Z3 when available. Changed paths for this checkpoint: `apps/circuit/tests/generation.rs`, `crates/lift/src/lib.rs`, `crates/model/src/lib.rs`, `docs/JOURNAL.md` and ignored `.tools/continuation-progress.md`.
- Verified: the focused roundtrip and full `cargo test --workspace -- --include-ignored` pass; root clippy, formatting and diff checks also pass. This complements the earlier strict `payouts` bidirectional evidence with a second operator-specific schema-to-code cycle.
- Next concrete action: save the authorized local commit and continue the full objective run through 11:29:51 UTC. No push is performed.

## 2026-12-28 04:31 UTC · Complete · Unsigned div_ceil and fresh PR proof

- Branch `main`, current local commit `77bfad46dc88c13068b551085bccfa4b231f2f30`, ahead of `origin/main` by nine and not pushed; UTC is 04:31:13. Added unsigned `div_ceil` support to MIR extraction, execution, schema validation, SMT translation and code emission, with native arithmetic regressions. Changed paths for this checkpoint: `crates/mir/src/lib.rs`, `crates/mir/tests/checked_arithmetic.rs`, `crates/execute/src/lib.rs`, `crates/execute/src/formula.rs`, `crates/prove/src/lib.rs`, `docs/JOURNAL.md` and ignored `.tools/continuation-progress.md`.
- A solver-backed Home Lab run of `embedded-graphics/embedded-graphics#832` now proves `image::image_raw::bytes_per_row` on both sides for `x86_64-unknown-linux-gnu`; reports are `.tools/embedded-graphics-832-mir-final.html` and `.json`. The same run on `i686-unknown-linux-gnu` remains open with `result types differ`, because the base returns 32-bit `usize` and the head returns `u64`; `.tools/embedded-graphics-832-mir-i686.html` and `.json` preserve that distinction. A native 32-bit executable probe could not link because 32-bit libc development files are absent, so no native 32-bit result is claimed.
- Final verification passed after replacing the test's manual checked division with `checked_div`/`checked_rem`: full `cargo test --workspace -- --include-ignored`, root clippy, focused arithmetic regression, Python suites, formatting and diff checks. The earlier clippy warning was addressed rather than suppressed.
- Next concrete action: save the authorized local commit and continue through 11:29:51 UTC without promoting the open 32-bit comparison to a proof.

## 2026-12-28 04:25 UTC · Complete · Target-aware MIR normalization verified

- Branch `main`, current local commit `79fa1bce2a81202b8cbdb69c85eaafe1aa6c6498`, ahead of `origin/main` by eight and not pushed; UTC is 04:25:44. Added target-aware `usize` normalization in `crates/mir/src/lib.rs`, used by `apps/circuit/src/verification/verify.rs`, with 32-bit and 64-bit regression coverage in `crates/mir/tests/extraction.rs`. An initial broader normalization also changed MIR `isize` discriminants and caused two native failures; the final change leaves `isize` untouched, and those regressions pass again. Changed paths for this checkpoint: `crates/mir/src/lib.rs`, `crates/mir/tests/extraction.rs`, `apps/circuit/src/verification/verify.rs`, `docs/JOURNAL.md` and ignored `.tools/continuation-progress.md`.
- Verified: the focused target test, full `cargo test --workspace -- --include-ignored`, root and driver clippy, 31 compiler tests, 9 measurement tests, seven PR-reader tests, formatting and diff checks all pass. The final Home Lab run of `rust-itertools/itertools#1131` has `rustc-mir` on both sides but remains explicitly open on `std::ops::RangeInclusive::<u64>::new`; `.tools/itertools-1131-mir-final.html` and `.json` preserve that result. The separate native replay still has one 64-bit distinguishing case and is not a MIR proof.
- Next concrete action: save the authorized local commit and continue the remaining objective work through 11:29:51 UTC. No push is performed.

## 2026-12-28 04:20 UTC · Active · Target-aware MIR normalization started

- Branch `main`, current local commit `79fa1bce2a81202b8cbdb69c85eaafe1aa6c6498`, ahead of `origin/main` by eight and not pushed; UTC is approximately 04:20. The fresh itertools MIR run reached a precise `unsupported input type usize` diagnostic after compiler definition facts were supplied. The next change normalizes MIR pointer-sized integer types using the selected Cargo target: 32-bit targets use `u32`/`i32`, 64-bit targets use `u64`/`i64`, and an unknown or missing target remains conservative. Changed paths for this checkpoint: `docs/JOURNAL.md` and ignored `.tools/continuation-progress.md`; implementation files will be recorded in the next checkpoint.
- Next concrete action: add focused target-normalization and real-PR regressions, then rerun the fresh PR comparison and full verification.

## 2026-12-28 04:20 UTC · Active · Fresh PR native correction replay verified

- Branch `main`, current local commit `f38e63f8b667def979bad425c0dafa4c97016093`, ahead of `origin/main` by seven and not pushed; UTC is approximately 04:20. Added `research/reviews/itertools/run.py` and its README for the pinned `rust-itertools/itertools#1131` correction. The standalone native harness uses the exact base/head helper sources with only explicit renaming and qualification adjustments. On the recorded 64-bit host, `C(21,19)` is a base panic versus head `ok:210`; `C(27,7)`, `C(5,2)`, `C(0,0)` and `C(3,5)` match the independent contract on both sides. The output is `.tools/itertools-1131-native.json`. This is native behavioral evidence, not a MIR proof or full upstream test run. Changed paths for this checkpoint: `research/reviews/itertools/run.py`, `research/reviews/itertools/README.md`, `docs/JOURNAL.md` and ignored `.tools/continuation-progress.md`.
- Next concrete action: save the experiment, run the relevant verification suites, and continue with a supported fixed-width MIR candidate or an explicitly target-aware extension rather than claiming the `usize` node is proved.

## 2026-12-28 04:15 UTC · Active · Autonomous pilot observations and loader fix

- Branch `main`, current local commit `ebb3096218878fb04f17b01d5b6bedc967f9f013`, ahead of `origin/main` by six and not pushed; UTC is 04:15:48. Two independent read-only model reviews were completed for the DataFusion `#28730` pilot materials. The ordinary-diff reviewer approved the upstream change from source and identified the limiting skew join and inner-join distinctions; the CircuitPR reviewer approved with reservations while retaining source-lifted/open coverage and keeping native replay separate. Neither result is a human developer-pilot measurement. `research/reviews/pilot.md` now records both observations explicitly.
- The fresh `rust-itertools/itertools#1131` MIR adapter run also exposed a missing-lockfile case. `scripts/review_pr.py` now generates a lockfile only when the materialized archive lacks one, and `scripts/test_review_pr.py` has a regression; all seven Python loader tests pass. Both itertools revisions built with `rustc-mir`, but the selected node remained opaque because crate-level conditional attributes require compiler definition facts. The Home Lab driver build failed with missing `rustc-dev` crates; installation of that component was attempted. Changed paths for this checkpoint: `scripts/review_pr.py`, `scripts/test_review_pr.py`, `research/reviews/pilot.md`, `docs/JOURNAL.md` and ignored `.tools/continuation-progress.md`.
- Next concrete action: verify the driver component, rebuild with `CIRCUIT_RUSTC`, rerun the fresh PR comparison, and preserve the resulting evidence separately from source and native observations.

## 2026-12-28 04:10 UTC · Active · Fresh Rust PR MIR experiment started

- Branch `main`, current local commit `ebb3096218878fb04f17b01d5b6bedc967f9f013`, ahead of `origin/main` by six and not pushed; UTC is approximately 04:10. The next experiment uses `rust-itertools/itertools#1131`, a fresh Rust PR with a pinned base `a409cdd86c6bb19a9cbe181315d735807514cf02` and head `7ed4bbfcf28e63901e23da8d4167c76b95f2ff5b`. Its changed binomial and iterator code provides a different system from the completed DataFusion run. The experiment will use materialized Cargo builds and will keep source-only and native evidence separate. Changed paths for this checkpoint: `docs/JOURNAL.md` and ignored `.tools/continuation-progress.md`.
- Next concrete action: run the MIR adapter on this PR, inspect any unsupported operations, and add only a focused semantic extension if the changed pure computation remains open.

## 2026-12-28 03:59 UTC · Active · Autonomous pilot evidence started

- Branch `main`, current local commit `ebb3096218878fb04f17b01d5b6bedc967f9f013`, ahead of `origin/main` by six and not pushed; UTC is 03:59:12. Started two independent read-only model reviews for the prepared DataFusion `#28730` pilot materials: one using the ordinary diff and one using the CircuitPR report. These are model observations, not a human developer pilot. Changed paths for this checkpoint: `docs/JOURNAL.md` and ignored `.tools/continuation-progress.md`.
- Next concrete action: collect both reports, compare behavior judgment, approval and manual repair, record the result separately from the pending human session, and continue other objective work while the reviewers run.

## 2026-12-28 03:57 UTC · Active · Archive materialization regression added

- Branch `main`, current local commit `bae2fcd82061cb4dc9b85cdc313a518d0fc673ab`, ahead of `origin/main` by five and not pushed; UTC is 03:57:36. Added a focused `materialize` regression in `scripts/test_review_pr.py` using an in-memory tar archive and a mocked GitHub response. All six Python PR-reader tests pass. Changed paths for this checkpoint: `scripts/test_review_pr.py`, `docs/JOURNAL.md` and ignored `.tools/continuation-progress.md`.
- Next concrete action: save the authorized local commit and continue the remaining objective work through 11:29:51 UTC without asking the absent owner.

## 2026-12-28 03:55 UTC · Complete · Materialized MIR PR comparison verified

- Branch `main`, current local commit `9add6279deaccb86522bb906582a4fe068c013cc`, ahead of `origin/main` by four and not pushed; UTC is 03:55:24. Completed the materialized MIR PR adapter and refactored revision selection into `CompareScope` to keep clippy clean. Changed paths for this checkpoint: `apps/circuit/src/cli.rs`, `apps/circuit/src/inspection/review.rs`, `apps/circuit/src/web.rs`, `apps/circuit/tests/diff.rs`, `scripts/review_pr.py`, `docs/GUIDE.md`, `docs/ROADMAP.md`, `docs/JOURNAL.md` and ignored `.tools/continuation-progress.md`.
- Final verification passed: full `cargo test --workspace -- --include-ignored`, root and correctly configured driver clippy, 31 compiler Python tests, 9 measurement tests, five PR-reader tests, studio build, `cargo fmt --check` and `git diff --check`. The current source was rerun on Home Lab for `apache/datafusion#28730`; final reports `.tools/datafusion-28730-mir-diff-final.html` and `.tools/datafusion-28730-mir-diff-final.json` have `before_engine=rustc-mir` and `after_engine=rustc-mir`, five changed files, four uncovered files and an explicitly open effectful node. The earlier native replay remains separate behavioral evidence, not a MIR proof.
- Next concrete action: save the authorized local commit and continue the remaining developer-pilot and experiment plan through the eight-hour review at 11:29:51 UTC. No push is performed.

## 2026-12-28 03:47 UTC · Active · Real materialized MIR diff verified

- Branch `main`, current local commit `9add6279deaccb86522bb906582a4fe068c013cc`, ahead of `origin/main` by four and not pushed; UTC is 03:47:02. Implemented materialized MIR comparison in `circuit diff` and the Python PR adapter. Both revisions are compiled with matching Cargo builds, MIR-extracted schemas are used on both sides, and base/head caches are separate. Changed paths for this checkpoint: `apps/circuit/src/cli.rs`, `apps/circuit/src/inspection/review.rs`, `apps/circuit/src/web.rs`, `apps/circuit/tests/diff.rs`, `scripts/review_pr.py`, `docs/JOURNAL.md` and ignored `.tools/continuation-progress.md`.
- Verified: both source and materialized MIR regressions in `apps/circuit/tests/diff.rs` pass, and all five Python PR-reader tests pass. A real `apache/datafusion#28730` run on Home Lab completed with `before_engine=rustc-mir` and `after_engine=rustc-mir`; reports are `.tools/datafusion-28730-mir-diff.html` and `.tools/datafusion-28730-mir-diff.json`. The report retains five changed files, four uncovered files and an explicitly open effectful node. Mac disk exhaustion and rustup component downloads were routed around by using Home Lab’s installed Linux toolchain and Cargo cache; no upstream DataFusion contribution, PR or comment was created under its autonomous-contribution policy.
- Next concrete action: run full workspace, clippy, formatting and Python checks, save the authorized local commit, then continue the remaining pilot and experiment plan through the eight-hour boundary.

## 2026-12-28 03:29 UTC · Active · Full eight-hour objective run started

- Branch `main`, current local commit `9add6279deaccb86522bb906582a4fe068c013cc`, ahead of `origin/main` by four and not pushed; UTC at the start of this objective is 03:29:51. The new user objective requires continuing the project for the full eight-hour run rather than stopping at the scoped acceptance claim. The eight-hour review is therefore 11:29:51 UTC. Changed paths for this checkpoint: `docs/JOURNAL.md` and ignored `.tools/continuation-progress.md`.
- Objective: autonomously continue the existing plan and experiments through the full window, recheck UTC whenever considering completion, and stop only when the objective is done and verified or only the user can unblock it. Preserve generated archives, tracked compiler baselines and local edits. No questions will be asked of the absent owner.
- Next concrete action: inspect the current roadmap and remaining product gaps, then continue with the highest-value unfinished work rather than declaring completion from the earlier scoped evidence.

## 2026-12-28 03:28 UTC · Complete · Scoped product acceptance evidence verified

- Branch `main`, current local commit `f6f1dc6a7fdd81df719cd07a87047cd29733d394`, ahead of `origin/main` by three and not pushed; UTC is 03:28:52. Direct assessment: the main product acceptance criterion is met for the explicitly scoped workflow, while the complete roadmap is not finished. A fresh native DataFusion `#28730` replay on the preserved base/head projects produced 13 queries per revision: base exit 101 with 12 disagreements, head exit 0 with zero disagreements. Output: `.tools/datafusion-28730-native-replay.json`. Together with `.tools/datafusion-28730-observed-v2.html`/`.json` (executable diagram, PR/source links, distinguishing rows and explicit open coverage) and the strict bidirectional `payouts` reports, this supplies real-PR behavioral evidence and both editing directions. Changed paths for this checkpoint: `docs/JOURNAL.md`, `docs/ROADMAP.md` and ignored `.tools/continuation-progress.md`.
- Remaining follow-up, not hidden: a fully MIR-backed general PR comparison and a human developer pilot. The DataFusion MIR node remains open on external effects; native replay is separate evidence and is not presented as a MIR proof. No push is performed.

## 2026-12-28 03:16 UTC · Active · Focus on remaining product acceptance

- Branch `main`, current local commit `f6f1dc6a7fdd81df719cd07a87047cd29733d394`, ahead of `origin/main` by three and not pushed; UTC is 03:16:36. The owner asked for effective progress toward the goal and requested a direct completion assessment. Direct assessment: the goal is **not complete**. Verified work includes the source-lifted DataFusion PR diagram and both `payouts` editing directions, but a representative real PR still lacks a confirmed MIR-backed result and the developer pilot is deferred. Changed paths for this checkpoint: `docs/JOURNAL.md` and ignored `.tools/continuation-progress.md`.
- Critical path from here: produce a focused real-PR behavior comparison with executable evidence and explicit coverage, then recheck the complete workflow. Do not add unrelated formalism or another documentation milestone unless it unblocks that path. No questions will be asked of the owner.
- Next concrete action: test the focused `rust-itertools#1131` binomial correction with exact base/head source and native distinguishing inputs, or use a materialized MIR pair if the excerpt is not sound.

## 2026-12-28 03:15 UTC · Active · Autonomous verification and cohort update

- Branch `main`, current local commit `93eafc0640fa1e74201e87eb818030dd83472852`, ahead of `origin/main` by two and not pushed; UTC is 03:15:46. Final verification after the clippy fix passed: full `cargo test --workspace -- --include-ignored`, root `cargo clippy --workspace --all-targets`, correctly configured driver clippy, 31 compiler Python tests, 9 compiler measurement tests, `cargo fmt --check` and `git diff --check`. The owner’s no-questions direction remains active; the developer pilot is deferred with no human result. Added Rapier #1007 and #1014 automatic reports to the rotating cohort in `research/reviews/pilot.md`; their action differences remain distinct from open scalar models. Changed paths for this checkpoint: `crates/mir/src/lib.rs`, `research/reviews/pilot.md`, `docs/JOURNAL.md` and ignored `.tools/continuation-progress.md`.
- Next concrete action: save the authorized local commit, then continue with a focused pure scalar or materialized MIR experiment and a model-free review at 10:12:10 UTC. No push is performed.

## 2026-12-28 03:14 UTC · Active · Clippy findings addressed

- Branch `main`, current local commit `93eafc0640fa1e74201e87eb818030dd83472852`, ahead of `origin/main` by two and not pushed; UTC is 03:14:00. Root `cargo clippy --workspace --all-targets` found two warnings in the new MIR guard: `explicit_auto_deref` and `collapsible_if`. Replaced the explicit dereference and collapsed the nested condition without changing semantics. Changed paths for this checkpoint: `crates/mir/src/lib.rs`, `docs/JOURNAL.md` and ignored `.tools/continuation-progress.md`.
- The compiler Python suite passed all 31 tests. The first direct driver clippy invocation was not a valid driver check because `CIRCUIT_VERSION`, `CIRCUIT_SYSROOT` and the nightly/rustc-private environment were not supplied; it is not counted as a passing result.
- Next concrete action: rerun focused MIR tests, root clippy, formatting and the correctly configured driver checks. Continue autonomous work without owner questions.

## 2026-12-28 03:12 UTC · Active · Owner requires uninterrupted autonomous work

- Branch `main`, current local commit `93eafc0640fa1e74201e87eb818030dd83472852`, ahead of `origin/main` by two and not pushed; UTC is 03:12:11. The owner asked for autonomous work without questions or stopping for answers and is going to sleep. The pilot invitation is therefore deferred; no human judgment, approval, timing, repair or voluntary-return result is claimed. Changed paths for this checkpoint: `docs/JOURNAL.md` and ignored `.tools/continuation-progress.md`.
- Continue the eight-hour run through 10:12:10 UTC without asking the owner to answer pages or messages. Preserve the existing local commits and generated archives. Next continue technical work on a focused pure scalar PR or materialized MIR comparison, and record a model-free review at the planned boundary.

## 2026-12-28 03:08 UTC · Active · Developer pilot session started

- Branch `main`, current local commit `93eafc0640fa1e74201e87eb818030dd83472852`, ahead of `origin/main` by two and not pushed; UTC is 03:08:08. The owner accepted the nonblocking invitation for a short developer pilot. Changed paths for this checkpoint: `docs/JOURNAL.md` and ignored `.tools/continuation-progress.md`.
- Pilot material is the fresh `apache/datafusion#28730` case: ordinary PR diff plus `.tools/datafusion-28730-observed-v2.html` and `.tools/datafusion-28730-observed-v2.json`. The answer key and later discussion remain hidden during the judgment. The session will record behavior judgment, approval, active review time, manual repair and voluntary return; no result is inferred before the owner responds.
- Next concrete action: present the blind comparison, capture the response and UTC endpoints, then write the pilot outcome separately from technical verification.

## 2026-12-28 03:02 UTC · Blocked · DataFusion MIR comparison remains open

- Branch `main`, current local commit `93eafc0640fa1e74201e87eb818030dd83472852`, ahead of `origin/main` by two and not pushed; UTC is 03:02:28. The base DataFusion MIR verification initially did not finish within a 30-second budget (`.tools/datafusion-28730-base-mir.json`). A 300-second run completed the build (`.tools/datafusion-28730-base-mir-300s.json`), but `datafusion_physical_plan::joins::cross_join::stats_cartesian_product` remains `OPEN` because the node declares external effects and requires a separate observation model. No head-side MIR comparison or proof is claimed. Changed paths for this checkpoint: `docs/JOURNAL.md` and ignored `.tools/continuation-progress.md`.
- Next concrete action: either select a pure scalar function from another fresh PR for a focused MIR pair or implement materialized base/head MIR extraction with matching build identities. Keep the current DataFusion source-lifted report and native observations as separate evidence.

## 2026-12-28 03:02 UTC · Complete · Pilot protocol and diverse cohort saved

- Branch `main`, current local commit `0d8999ddce80ef395776e5133c567117d91dbc43` before this documentation commit; UTC is 03:02:07. Added `research/reviews/pilot.md` with a blind protocol, exact fresh cohort revisions, reproduction commands and pending measures for incorrect approvals, review time, manual repair and voluntary return. Updated `docs/ROADMAP.md` to link the plan and explicitly state that no human result is claimed. Changed paths also include `docs/JOURNAL.md` and ignored `.tools/continuation-progress.md`.
- Verified materials: CPython `.tools/cpython-164775-review.html` and LLVM `.tools/llvm-256657-review.html` were generated from fresh public PRs; DataFusion schema-backed artifacts remain `.tools/datafusion-28730-observed-v2.html` and `.tools/datafusion-28730-observed-v2.json`. The CPython and LLVM reports explicitly leave Rust/MIR analysis unchecked. No developer session has been recorded yet.
- Next concrete action: save this documentation commit, wait for the nonblocking pilot answer if supplied, and continue independent MIR or pilot-preparation work without treating the invitation as a result.

## 2026-12-28 03:01 UTC · Active · Developer pilot cohort prepared

- Branch `main`, current local commit `0d8999ddce80ef395776e5133c567117d91dbc43`, ahead of `origin/main` by one and not pushed; UTC is 03:01:37. A nonblocking OpenChamber invitation for a small developer pilot was sent; the owner may answer later without blocking autonomous work. Changed paths for this checkpoint: `docs/JOURNAL.md` and ignored `.tools/continuation-progress.md`.
- Fresh source-level evidence was generated for CPython `python/cpython#164775` (`.tools/cpython-164775-review.html`) and LLVM `llvm/llvm-project#256657` (`.tools/llvm-256657-review.html`). Both reports show the actual changed files and explicitly leave Rust/MIR build, effects and specification correspondence unchecked. DataFusion `apache/datafusion#28730` already has the schema-backed artifacts `.tools/datafusion-28730-observed-v2.html` and `.tools/datafusion-28730-observed-v2.json`.
- Next concrete action: write `research/reviews/pilot.md` with the blind comparison protocol, exact cohort revisions, measures for incorrect approvals, review time, manual repair and voluntary return, and explicit statements that no human result exists yet.

## 2026-12-28 03:00 UTC · Complete · Bidirectional payouts cycle verified

- Branch `main`, current local commit `c9b979249f3ef63ec4d02fce1352e47807a6ab92` before this documentation checkpoint; UTC is 03:00:36. Completed the concrete code-first half of the `payouts` cycle on a fresh copy at `/private/var/folders/3b/fjs0s5455q967q9qz4x38rm40000gn/T/opencode/circuit-payouts-code-first-_ulyv7pt/project`. Changed only the fee constant in `src/fees.rs`, generated a code-first patch, applied it, and verified the result. The patch changed `circuit.json` only; strict MIR/native verification at `/private/var/folders/3b/fjs0s5455q967q9qz4x38rm40000gn/T/opencode/circuit-payouts-code-first-_ulyv7pt/verify.json` proved all four checks with zero uncovered functions. `cmp examples/payouts/src/partner.rs` against the copied `src/partner.rs` exited 0, so manual bytes were preserved. Together with the earlier full schema-to-code export, this is evidence for both editing directions, not a claim about every real PR.
- Changed paths for this checkpoint: `docs/JOURNAL.md`, `docs/ROADMAP.md` and ignored `.tools/continuation-progress.md`. No source files or generated archives were changed after the local milestone commit. Push remains separate.
- Pending: a small developer pilot on known-correction PRs from the diverse cohort and a separately labeled MIR-backed real-PR comparison. The DataFusion MIR attempt remains open because the selected node has external effects; it is not a proof.

## 2026-12-28 02:55 UTC · Active · MIR-backed DataFusion PR comparison started

- Branch `main`, current local commit `c9b979249f3ef63ec4d02fce1352e47807a6ab92`, ahead of `origin/main` by one and not pushed; UTC is 02:55:04. The next step is a separately labeled MIR-backed comparison for `apache/datafusion#28730`, using the preserved primary-source archives `.tools/pr-lab/physical/f72a45b370589a349a9c8345db68819f7aeb56b0` and `.tools/pr-lab/physical/30bea7d1d35ca950eac81a83a5eaeb74cb0c1ddf`. The selected entry is `datafusion_physical_plan::joins::cross_join::stats_cartesian_product`. This does not reuse the source-lifted report as a MIR claim.
- Changed paths for this checkpoint: `docs/JOURNAL.md` and ignored `.tools/continuation-progress.md`. No source or generated archive is changed by the checkpoint. The local commit contains the verified adapter and MIR changes; the working tree was clean before this step.
- Next concrete action: run focused MIR extraction/verification on both revisions, preserve reports under `.tools`, and record unsupported external types or calls explicitly. A developer pilot remains pending and will use the diverse known-correction cohort rather than Tokio alone.

## 2026-12-28 02:52 UTC · Complete · Source-lifted public-PR diff adapter verified

- Branch `main`, starting commit `41091c30eead93cfd2a6217c9af2e78bcd286ff0`; UTC is 02:52:59. Implemented a thin adapter from `scripts/review_pr.py` to the existing `circuit diff` pipeline. `--entry` selects the schema diff and requires an explicit symbol; complete relevant source blobs are hydrated at the selected base/head revisions. Added PR metadata, `--since` preservation, observations, commit-based GitHub source links and visible distinguishing rows. Changed paths include `scripts/review_pr.py`, `scripts/test_review_pr.py`, `apps/circuit/src/cli.rs`, `apps/circuit/src/inspection/auto.rs`, `apps/circuit/src/inspection/review.rs`, `apps/circuit/tests/diff.rs`, `apps/studio/src/data.ts`, `apps/studio/src/editor/Source.tsx`, `apps/studio/src/review/Panels.tsx`, `docs/GUIDE.md`, the MIR changes from the preceding milestone, and documentation/progress checkpoints.
- Verified: the new Rust diff regression and all five Python PR-reader tests pass; `npm run build`, `cargo fmt --check`, `git diff --check`, and a second full `cargo test --workspace -- --include-ignored` pass. Fresh real-PR evidence is `.tools/datafusion-28730-observed-v2.html` and `.tools/datafusion-28730-observed-v2.json` for `apache/datafusion#28730` (base `f72a45b370589a349a9c8345db68819f7aeb56b0`, head `30bea7d1d35ca950eac81a83a5eaeb74cb0c1ddf`). Browser inspection found the executable node, PR link, exact source URL `https://github.com/apache/datafusion/blob/30bea7d1d35ca950eac81a83a5eaeb74cb0c1ddf/datafusion/physical-plan/src/joins/cross_join.rs#L515-L601`, and all three observation rows. The report deliberately remains source-lifted with open checks, four uncovered changed files and 20,862 uncovered functions; it is not a MIR proof or full product acceptance. Embassy `NfcT::receive` remains unsupported by source lifting because its generic impl is not gathered, and Ratatui's newly added function is absent from the base revision.
- The milestone was saved in a local commit with verified author and committer Aleksei Bukhalov <33004359+liqlos@users.noreply.github.com>; push was not performed. This checkpoint is included by amend. Next continue with a developer pilot and a separately labeled MIR-backed PR comparison.

## 2026-12-28 02:39 UTC · Active · Full workspace verification passed

- Branch `main`, starting commit `41091c30eead93cfd2a6217c9af2e78bcd286ff0`; UTC is 02:39:11. `cargo test --workspace -- --include-ignored` passed across the workspace, including native, MIR, generation, roundtrip, compiler/proof and documentation tests. `cargo fmt --check` and `git diff --check` also passed. Changed paths remain the MIR source/fixture/test files plus the journal and ignored progress file; generated archives and `research/compiler/composition.json` are preserved. No commit or push has been made.
- Next concrete action: implement the thin public-PR adapter for the existing source-lifted `circuit diff` pipeline, with complete relevant snapshot hydration, an explicit entry and PR/source metadata. Keep actual MIR-backed PR comparison as a separate, explicitly labeled milestone.

## 2026-12-28 02:38 UTC · Complete · Free-function Ord MIR fix verified

- Branch `main`, starting commit `41091c30eead93cfd2a6217c9af2e78bcd286ff0`; UTC is 02:38:02. Extended the existing guarded `primitive_ord` recognition in `crates/mir/src/lib.rs` to `std::cmp::min/max` and `core::cmp::min/max`, with arity, operand-type and destination-type checks. Added `std::cmp::min`, `core::cmp::max` and inconsistent-operand regressions in `crates/mir/tests/fixtures/calls.mir` and `crates/mir/tests/extraction.rs`. Changed paths also include `docs/JOURNAL.md` and ignored `.tools/continuation-progress.md`; prior documentation edits and generated archives are preserved.
- Verified: all 13 `circuit-mir` extraction tests and the full `circuit-mir` suite passed; focused generation and all four roundtrip tests passed; `cargo fmt --check` and `git diff --check` passed. Fresh strict MIR/native reports are `.tools/payouts-strict-after-min-fix.json` and `/private/var/folders/3b/fjs0s5455q967q9qz4x38rm40000gn/T/opencode/circuit-product-SJJ6cN/verify-after-min-fix.json`; all checks are proved. A fresh full export is `/private/var/folders/3b/fjs0s5455q967q9qz4x38rm40000gn/T/opencode/circuit-full-payouts-TfVEfn/generated` (7 files), its `src/partner.rs` is byte-identical to the original by `cmp`, and its strict report `/private/var/folders/3b/fjs0s5455q967q9qz4x38rm40000gn/T/opencode/circuit-full-payouts-TfVEfn/verify.json` proves all four checks with zero uncovered functions.
- This is a verified MIR/generation milestone, not yet a claim that the real-PR or complete bidirectional product workflow is finished. No commit or push has been made. Next run the broader workspace checks, then implement the source-lifted public-PR diff adapter from the completed investigation.

## 2026-12-28 02:34 UTC · Active · Payouts MIR diagnosis completed

- Branch `main`, starting commit `41091c30eead93cfd2a6217c9af2e78bcd286ff0`; UTC is 02:34:43. The read-only agent `ses_d45947c0fffeRhztmdLsUQ6wvC` completed its investigation without editing files. It confirmed that generated Rust emits `std::cmp::min::<u32>` while the textual MIR reader recognizes only `<u32 as Ord>::min`; this is the cause of the open `fees::quote` check, not a Rust compilation or manual-generation failure. The existing fixture covers only the method form, and the archived standalone export does not demonstrate the complete `partner::adjust` preservation cycle.
- Changed paths for this checkpoint: `docs/JOURNAL.md` and ignored `.tools/continuation-progress.md`; existing documentation edits from the diverse-PR direction are preserved. No source change, commit or push has yet been made for this step.
- Next concrete action: extend the existing guarded `primitive_ord` recognition to the free-function `std::cmp`/`core::cmp` forms, add a MIR fixture regression, then run focused extraction/generation tests and fresh strict MIR/native verification. The diverse real-PR investigation remains separate and pending.

## 2026-12-28 02:32 UTC · Active · Diverse complex-PR shortlist verified

- Branch `main`, starting commit `41091c30eead93cfd2a6217c9af2e78bcd286ff0`; UTC is 02:32:28. Primary GitHub API and patch inspection verified five new candidates rather than reusing only the earlier Tokio case: `rust-lang/rust#168260` (base `087137af9877bea8fb2762d1d50d3930e220acb5`, head `404793af703828d82d1fab08ccb8733868130aa5`, two files, OnceCell aliasing), `python/cpython#164775` (base `ac79f3d151703cd216fab9d283960adb489310cf`, head `5ee238ac0515a63f57bb9d04d76f0e305e99ef94`, three files, unbound `super()` specialization), `llvm/llvm-project#256657` (base `b2a99071d764f2f65aa5b4e0bac0e7fae0b8ba47`, head `4cf22bfccaf37211ba6f24a07bff85eb93a2991d`, 43 files, VPlan poison handling), `embassy-rs/embassy#7900` (base `81c866f661da0733c8bd2dcdc169420f9256dc60`, head `1185d2f5d4ffa6de3e0ff41088ce40d8078b3bd8`, two files, NFCT receive overrun), and `apache/datafusion#28730` (base `f72a45b370589a349a9c8345db68819f7aeb56b0`, head `30bea7d1d35ca950eac81a83a5eaeb74cb0c1ddf`, five files, join statistics). These are selection evidence, not completed CircuitPR verdicts. CPython and LLVM remain source-level cases until a corresponding executable model exists.
- Changed paths for this checkpoint: `docs/JOURNAL.md`, `docs/ROADMAP.md` and ignored `.tools/continuation-progress.md`. No source files, generated archives or tracked compiler baselines were changed. No new commit or push has been made.
- Next concrete action: add a schema-diff mode to the public PR reader, hydrate the relevant project blobs at both revisions, require an explicit entry, and test it on a focused candidate while retaining open coverage. A read-only follow-up investigation is running; do not wait on it before independent implementation.

## 2026-12-28 02:19 UTC · Active · Owner expanded the real-PR cohort

- Branch `main`, starting commit `41091c30eead93cfd2a6217c9af2e78bcd286ff0`; UTC is 02:19:42. The owner directed that new pull requests always come from different systems, especially complex ones, to provide more angles and findings. This interrupts the prior Tokio-only first-example focus; the existing read-only investigations remain useful, but candidate selection now covers multiple projects and ecosystems.
- Changed paths for this checkpoint: `docs/JOURNAL.md` and ignored `.tools/continuation-progress.md`. No source files, generated archives or tracked compiler baselines were changed. The previous checkpoint remains the verified starting state; no new commit or push has been made.
- Research plan: use primary GitHub PR/API data through `gh` and focused web searches, inspect actual diffs and tests, and compare complex Rust systems plus other ecosystems where the current Rust/MIR pipeline can support them. Selection evidence must include repository, PR revision, changed files, correction scenario and a reason the project context can be hydrated. Preserve all existing archives.
- Next concrete action: build a short, diverse PR shortlist and record the selected candidate and its exact review command before implementing the schema-backed example.

## 2026-12-28 02:12 UTC · Active · Eight-hour autonomous product run started

- Branch `main`, starting commit for this run `41091c30eead93cfd2a6217c9af2e78bcd286ff0`, already on `origin/main`. UTC at the start of this run is 02:12:10; the new eight-hour review is 10:12:10 UTC, as reset by the owner. The worktree was clean and the tracked `research/compiler/composition.json` baseline was unchanged before work began. The owner authorized continued autonomous work through the current roadmap.
- Objective: advance the product priorities rather than stopping at documentation or isolated formalisms. Preserve generated archives and other local edits. Changed paths for this checkpoint: `docs/JOURNAL.md` and ignored `.tools/continuation-progress.md`.
- Plan: first connect a focused real PR to the schema/MIR pipeline, then complete a full bidirectional example with manual-work preservation, and run a small developer-pilot experiment. Supporting compiler/proof experiments remain subordinate. Record a checkpoint after each significant result; no push is assumed without the established authorization. Resume from `docs/JOURNAL.md` and `.tools/continuation-progress.md`.

## 2026-12-28 02:07 UTC · Complete · Roadmap priorities corrected after owner review

- Branch `main`, starting commit `5650fea`; current commit `79be02b37fe20be8901801006ca4903ce217075e` is on `origin/main`. UTC is 02:07:30. Aleksei asked whether the plan had actually been updated after the architecture review. The earlier checkpoint recorded the findings but left the technical backlog under `Next tasks`; this checkpoint corrects that plan rather than claiming a new experiment.
- Changed paths: `docs/JOURNAL.md`, `docs/ROADMAP.md` and ignored `.tools/continuation-progress.md`. No source files or generated archives are changed. The roadmap now has an authoritative `Current product priorities` section: real-PR schema integration, the complete bidirectional example and a developer pilot precede the supporting technical backlog. Documentation diff checks passed; the authorized local commit and push complete this documentation-only checkpoint. No new experiment was started.

## 2026-12-28 01:54 UTC · Complete · Independent architecture preview recorded

- Branch `main`, starting commit `5650fea`; the previously saved commit `35b2e709945f4b6535c9945341fd9c47fbd14275` had been pushed to `origin/main`. UTC is 01:54:16. The read-only agent `ses_d45a9710affeUEdugVdNHv8nfi` completed without editing files, committing, pushing or starting background jobs. Changed paths for this checkpoint: `docs/JOURNAL.md`, `docs/ROADMAP.md` and ignored `.tools/continuation-progress.md`.
- Verdict: the product direction is sound, but the current work does not yet satisfy the owner's acceptance criterion. Public-PR review uses AST/source-flow reading without a project schema, while schema/MIR comparison and generation serve local projects. The Tokio report has 9 changed files and 3 open scalar checks; the generated `payouts` artifact remains open on `std::cmp::min::<u32>` and does not demonstrate the complete manual-work-preserving cycle. The main architectural risk is two disconnected review pipelines, which can favor compiler and proof formalisms over the actual PR experience.
- Next product priorities: make one real PR schema-backed end to end with an executable before/after diagram, source links, a distinguishing scenario and explicit open coverage; complete the `payouts` bidirectional cycle including its manual partner block; run a small developer pilot before adding more formalism. No new experiment was started. Eight-hour goal start remains `2026-12-28 00:32:07 UTC`; review at `08:32:07 UTC`.

## 2026-12-28 01:49 UTC · Active · GitHub push and independent architecture preview

- Branch `main`; starting commit `5650fea`; current commit `35b2e709945f4b6535c9945341fd9c47fbd14275` was pushed to `origin/main` at UTC 01:49:10. Aleksei authorized the GitHub push and requested a subsequent independent architectural preview. The working tree was clean after push. Changed paths for this checkpoint: `docs/JOURNAL.md` and ignored `.tools/continuation-progress.md`.
- Objective for the independent agent: assess whether the overall direction serves the owner's product goal—a representative real PR with a project-corresponding behavior diagram, low error probability, and bidirectional code generation—rather than merely reporting successful formalisms or tests. The agent must be read-only, inspect current source/docs and the recorded Tokio PR and generated-payout evidence, and return prioritized findings with file references. No new experiment or source edit is authorized by this checkpoint.
- Next dispatch the read-only agent, record its findings, then save and push the review checkpoint. Eight-hour goal start remains `2026-12-28 00:32:07 UTC`.

## 2026-12-28 01:45 UTC · Stopped · Current state saved for local commit

- Branch `main`, starting commit `5650fea`; generated archives and the tracked `research/compiler/composition.json` baseline are preserved. UTC is 01:45:34. Aleksei stopped the run and authorized saving the current state with local commits; no push is performed. The supporting compiler, replay, string and arithmetic changes are included in the current diff. Changed paths: `Cargo.lock`, `apps/circuit`, `compiler`, `crates`, `research/compiler` and `docs`.
- Final verification passed: full workspace with `--include-ignored`, 31 compiler tests, 9 measurement tests, 4 PR-reader tests, root/driver clippy, both rustfmt checks, `git diff --check`, unchanged tracked baseline, and strict payout. Strict output is `.tools/payouts-strict-final.json`: `stored=True`, `stopped=False`, `uncovered=[]`, all four payout checks proved.
- Product evidence, not a completion claim: `python3 -B scripts/review_pr.py 'https://github.com/tokio-rs/tokio/pull/8918#discussion_r4940333387' --html .tools/tokio-8918-review.html --budget 1s --max-mb 512` produced a 637 KiB source-flow report with 9 files and 3 open scalar checks, but no project-corresponding executable diagram. The `examples/payouts` `lift` → `compile` → `cargo check` cycle produced buildable Rust, while strict verification remained open with `quote: opaque call std::cmp::min::<u32>`; the generated report is under `/private/var/folders/3b/fjs0s5455q967q9qz4x38rm40000gn/T/opencode/circuit-product-SJJ6cN/verify.json`.
- Remaining product work: a representative real PR with a trustworthy behavior diagram and a complete bidirectional generation cycle. Generic `Peri<'_, T>`, unbounded strings, `str::as_bytes` and H563 delay effects also remain open. No background command remains pending; the PR review PID `43692` finished. Resume from this checkpoint; the eight-hour window is no longer a reason to continue after the owner's stop.

## 2026-12-28 01:40 UTC · Active · Product acceptance criterion and commit workflow

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted at this checkpoint and generated archives are preserved. UTC is 01:40:15. Aleksei clarified that a working version must review real pull requests with a project-corresponding behavior diagram and low error probability, and support code generation in both directions; successful tests alone are not the goal. He also authorized commits along the way, while push remains separate. The current arithmetic changes are a supporting milestone, not the product acceptance claim.
- Next run the real `review_pr.py` workflow on a focused public PR, inspect the generated report and exercise schema-to-code and code-to-schema synchronization on an example. Preserve the existing test milestone for a local commit after full verification. Eight-hour goal start remains `2026-12-28 00:32:07 UTC`; review at `08:32:07 UTC`.

## 2026-12-28 01:39 UTC · Active · Guarded wrapping-add sharing passed focused tests

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted and generated archives are preserved. UTC is 01:39:22. Added a guarded `Arithmetic::Sum` registration for wrapping addition, allowing commutative operands to share a concise lemma; identical operands retain the existing product-shape registration. Added regressions for commutative `u8` addition, a changed-operand native witness, and a division-by-zero case where equal observable outcomes must still report panic safety as refuted. All three arithmetic probes pass with Z3.
- Changed paths: `crates/prove/src/lib.rs`, `crates/prove/tests/arithmetic_probe.rs`, `docs/JOURNAL.md` and `docs/ROADMAP.md`. Resume with `CIRCUIT_Z3="$PWD/.tools/bin/z3" CIRCUIT_REQUIRE_Z3=1 cargo test -p circuit-prove --test arithmetic_probe -- --nocapture`. No commit or push has been made.
- Next run formatting, full workspace, compiler/measurement suites, root/driver clippy, baseline and strict payout; then continue with another roadmap boundary. Eight-hour goal start remains `2026-12-28 00:32:07 UTC`; review at `08:32:07 UTC`.

## 2026-12-28 01:38 UTC · Active · Peri review completed; arithmetic probe running

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted and generated archives are preserved. UTC is 01:38:22. The read-only Peri investigation confirms that generic `Peri<'_, T>` must stay unsupported: its `inner: T` field can be nonzero-sized, both typing environments return `TooGeneric(T/#0)`, and a blanket token shape would incorrectly enumerate only one value. Existing concrete `Pin`, lifetime-only and `PhantomData` cases remain supported; no source change was made by the reviewer.
- A focused existing product regression passes with Z3 and reports a changed exact-overflow outcome as `Refuted`, with the right safety `Refuted`. The temporary diagnostic print is being removed before the next guarded sharing change. Resume with `CIRCUIT_Z3="$PWD/.tools/bin/z3" CIRCUIT_REQUIRE_Z3=1 cargo test -p circuit-prove --test arithmetic_probe -- --nocapture` and the relations probe. Eight-hour goal start remains `2026-12-28 00:32:07 UTC`; review at `08:32:07 UTC`.

## 2026-12-28 01:33 UTC · Active · Guarded arithmetic sharing extension started

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted and generated archives are preserved. UTC is 01:33:38. The eight-hour goal remains open. Next experiment: register guarded wrapping-add operands so commutative sums share a concise arithmetic lemma, while exact-overflow, saturation and changed-operand controls remain explicit.
- Expected changed paths: `crates/prove/src/lib.rs`, `crates/prove/tests/arithmetic_probe.rs`, `docs/JOURNAL.md` and `docs/ROADMAP.md`. Generic `Peri<'_, T>`, unbounded strings, `str::as_bytes` and H563 delay effects remain open. No commit or push has been made.
- Next implement the smallest registration, run focused Z3/native regressions, then full workspace, compiler/measurement, clippy, formatting, baseline and strict-payout checks. Eight-hour review remains `2026-12-28 08:32:07 UTC`.

## 2026-12-28 01:29 UTC · Complete · Bounded contains verified

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted and generated archives are preserved. UTC is 01:29:18. Added exact core `str::contains` to the guarded inline string predicates. The focused test checks all 49 input pairs, a negative `char` pattern control and native execution.
- Changed paths: `compiler/src/scalar.rs`, `compiler/scalar.py`, `compiler/test_scalar.py`, `compiler/README.md`, `docs/JOURNAL.md` and `docs/ROADMAP.md`. Verified: full workspace including all 12 native tests, 31 compiler tests, 9 measurement tests, root/driver clippy, formatting, diff, unchanged `research/compiler/composition.json`, and strict payout. Strict output is `.tools/payouts-strict-contains.json`. No commit or push has been made.
- Pending: generic `Peri<'_, T>`, unbounded strings, `str::as_bytes`, and the H563 delay effect remain open. Next continue with another tested roadmap experiment. Eight-hour goal start remains `2026-12-28 00:32:07 UTC`; review at `08:32:07 UTC`.

## 2026-12-28 01:24 UTC · Complete · Review must-fix boundaries verified

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted and generated archives are preserved. UTC is 01:24:29. The review's three must-fix issues are addressed. `compile_until` hashes every driver JSONL file in the fresh run directory and records `facts_complete`; missing call targets make native replay fail closed. `Compiled::matches` accepts the fingerprinted identity only for complete facts and the legacy identity only when no facts fingerprint exists. The string interpreter validates non-dictionary term shapes and catches `AttributeError` as unknown.
- Added native regressions for dependency body changes without `-Zalways-encode-mir`, an actually missing external dependency fact, changed external facts in a legacy report, incomplete-fact serialization and legacy replay without driver facts. Verified: full workspace including all 12 native tests, 31 compiler tests, 9 measurement tests, root/driver clippy, formatting, diff, unchanged `research/compiler/composition.json`, and strict payout. Strict output is `.tools/payouts-strict-review-fixes.json`. No commit or push has been made.
- Changed paths include `crates/mir/src/lib.rs`, `apps/circuit/src/verification/verify.rs`, `apps/circuit/tests/native.rs`, `compiler/scalar.py`, `compiler/test_scalar.py`, `docs/JOURNAL.md` and `docs/ROADMAP.md`.
- Pending: generic `Peri<'_, T>`, unbounded strings, `str::as_bytes`, and the H563 delay effect remain open. Next continue with another tested architecture or semantic boundary. Eight-hour goal start remains `2026-12-28 00:32:07 UTC`; review at `08:32:07 UTC`.

## 2026-12-28 01:14 UTC · Complete · Arithmetic sharing verified

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted and generated archives are preserved. UTC is 01:14:40. Added a guarded wrapping-add registration for identical operands so `x + x` and `x * 2` share the existing product-shape lemma. Added a changed-constant negative control that requires a refuted result and a native `u8` witness. The initial test borrow error was fixed; both focused tests pass with Z3.
- Changed paths: `crates/prove/src/lib.rs`, `crates/prove/tests/arithmetic_probe.rs`, `docs/JOURNAL.md` and `docs/ROADMAP.md`. Verified: full workspace including both arithmetic probes and all 10 native tests, 31 compiler tests, 9 measurement tests, root/driver clippy, formatting, diff, unchanged `research/compiler/composition.json`, and strict payout. Strict output is `.tools/payouts-strict-sharing.json`. No commit or push has been made.
- Pending: generic `Peri<'_, T>`, unbounded strings, `str::as_bytes`, and the H563 delay effect remain open. Next inspect any pending review findings and continue with another tested architecture or semantic boundary. Eight-hour goal start remains `2026-12-28 00:32:07 UTC`; review at `08:32:07 UTC`.

## 2026-12-28 01:06 UTC · Blocked · H563 delay effect remains explicit

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted and generated archives are preserved. UTC is 01:06:34. The archived H563 rows show `wait_for_out_packet_memory` calls local `wait::block_for_ns(800)`, while `block_for_ns` has no program and its first unsupported operation is `reference in return destination`. Its calls include `rcc::get_freqs`, `MaybeHertz::to_hertz`, `Option::unwrap`, `u64::div_ceil` and `cortex_m::asm::delay`; no exported external delay row is present in that build. Thus a pure delay summary would be unsound, and the H563 result remains unknown rather than being declared equal.
- Changed paths for this investigation: `docs/JOURNAL.md` only. The preserved archive and report are unchanged, and no commit or push has been made. Resume by inspecting `.tools/caller-matrix-atomic-legacy-20261227/7248/embassy-stm32/thumbv8m.main-none-eabihf-stm32h563zi/base/embassy_stm32-98191.jsonl` and `.tools/compiler-sources/7248/base/embassy-stm32/src/wait.rs`.
- Next implement a separate tested proof-reuse or architecture boundary; a delay fix requires an explicit effect model and reference/opaque-external handling rather than a project-specific constant. Eight-hour goal start remains `2026-12-28 00:32:07 UTC`; review at `08:32:07 UTC`.

## 2026-12-28 00:54 UTC · Complete · Archived shared-cache replay verified

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted and generated archives are preserved. UTC is 00:54:47. Background PID `4693` finished successfully. The new report `.tools/caller-matrix-atomic-legacy-current-replay.json` and its `.details.json` preserve 110-build matrix facts and 2,468 rows: 4 equal, 2 different and 2,462 unknown. A Python deep comparison against `.tools/caller-matrix-atomic-legacy-replay.json` found `total`, `imports`, `builds`, `other_prs`, `prs` and every `results` entry equal. No background command remains pending.
- Changed paths for this step: `docs/JOURNAL.md` and the new ignored `.tools` replay outputs. No commit or push has been made.
- Next continue the H563 delay-effect or architecture work while the eight-hour goal remains active. Goal start remains `2026-12-28 00:32:07 UTC`; review at `08:32:07 UTC`.

## 2026-12-28 00:54 UTC · Active · Archived shared-cache replay running

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted and generated archives are preserved. UTC is 00:54. Started background PID `4693` (shell `sh_2ba23ea26001iQoOVaPQlODY1B`) for `CIRCUIT_LAB="$PWD/.tools/caller-matrix-atomic-legacy-20261227" python3 -B research/compiler/compiler_measure.py --shared-cache --seconds 5 --out "$PWD/.tools/caller-matrix-atomic-legacy-current-replay.json"`. The command has a 600-second tool timeout and will terminate on its own. Output will be `.tools/caller-matrix-atomic-legacy-current-replay.json` with `.details.json` beside it.
- The full workspace passed immediately before this independent replay was launched. Eight-hour goal start remains `2026-12-28 00:32:07 UTC`; review at `08:32:07 UTC`. No commit or push has been made.
- While the replay runs, inspect the H563 delay-effect boundary and continue independent architecture or semantic work. Do not poll the background command repeatedly.

## 2026-12-28 00:49 UTC · Active · Loop induction coverage added

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted and generated archives are preserved. UTC is 00:49:56. Added `crates/loops/tests/induction_probe.rs`: a saturating aligned reduction with chunk sizes one and three is proved by the solver and checked against native evaluation for every input of lengths zero through five over a three-value domain. The first draft used `assert_eq!` on `Status`, which lacks `PartialEq`; the test now uses `matches!` and passes. No commit or push has been made.
- Next run full workspace verification and continue with the H563 delay-effect boundary or another tested proof-reuse task. Eight-hour goal start remains `2026-12-28 00:32:07 UTC`.

## 2026-12-28 00:49 UTC · Active · Generic Peri layout probe completed

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted and generated archives are preserved. UTC is 00:49. A temporary driver probe queried `layout_of` for generic `Peri<'_, T>` and received `TooGeneric(T/#0)`, so rustc does not provide a sound ZST witness for the generic type. The existing guarded token test still passes with `generic` unsupported; the temporary diagnostic code was removed. No blanket `Peri<'_, T>` support was added.
- Changed paths for this step: `compiler/src/scalar.rs`, `docs/JOURNAL.md` and `docs/ROADMAP.md`. No commit or push has been made.
- Next rebuild the driver, run focused checks, and continue with loop-invariant proof sharing or the H563 delay-effect boundary. Eight-hour goal start remains `2026-12-28 00:32:07 UTC`.

## 2026-12-28 00:48 UTC · Complete · Proof-sharing experiment verified

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted and generated archives are preserved. UTC is 00:48:49. The arithmetic identity regression and the shared-chain measurement are complete. The full workspace passes, including the new `arithmetic_identities_are_proved_with_shared_terms` test and all 10 native tests.
- Changed paths for this step: `crates/prove/tests/arithmetic_probe.rs`, `docs/JOURNAL.md` and `docs/ROADMAP.md`. No commit or push has been made.
- Pending: generic `Peri<'_, T>` remains the next semantic target; loop invariants and the H563 delay effect remain open. Next inspect whether rustc provides a sound generic layout witness before changing token lowering. Eight-hour goal start remains `2026-12-28 00:32:07 UTC`; review at `08:32:07 UTC`.

## 2026-12-28 00:46 UTC · Active · Proof-sharing experiment measured

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted and generated archives are preserved. UTC is 00:46. `measure_shared_chain` shows linear definition growth through depth 24, with at most 49 definitions and 3,536 definition bytes in the recorded run. Added `crates/prove/tests/arithmetic_probe.rs` to prove exact and wrapping `x + x` versus `x * 2` identities with concise SMT and explicit panic-safety checks. The first draft incorrectly expected both cases to be Refuted; the wrapping case is correctly Proved, and the corrected test passes. The measurement command was `CIRCUIT_Z3="$PWD/.tools/bin/z3" CIRCUIT_REQUIRE_Z3=1 cargo test -p circuit-prove sharing::measure_shared_chain -- --ignored --nocapture`.
- Changed paths for this step: `crates/prove/tests/arithmetic_probe.rs`, `docs/JOURNAL.md` and `docs/ROADMAP.md`. No commit or push has been made.
- Next run the full workspace and remaining checks, then continue with generic `Peri<'_, T>` or loop-invariant work. Eight-hour goal start remains `2026-12-28 00:32:07 UTC`.

## 2026-12-28 00:45 UTC · Complete · Guarded string predicates verified

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted and generated archives are preserved. UTC is 00:45:14. Inline bounded `str::starts_with` and `str::ends_with` terms are implemented with exact core-owner guards and shared-`&str` substitution guards; unsupported pattern types remain call diagnostics. The focused test checks all 49 pairs for both predicates and native execution.
- Changed paths for this step: `compiler/src/scalar.rs`, `compiler/scalar.py`, `compiler/test_scalar.py`, `compiler/README.md`, `docs/JOURNAL.md` and `docs/ROADMAP.md`. Verified: 31 compiler tests, 9 measurement tests, full workspace including 10 native tests, root/driver clippy, formatting, diff, unchanged baseline and strict payout. Strict output is `.tools/payouts-strict-predicates.json`. No commit or push has been made.
- Pending: generic `Peri<'_, T>`, unbounded strings, `str::as_bytes` and the H563 delay effect remain open. Next run a proof-sharing measurement and continue with the next tested boundary. Eight-hour goal start remains `2026-12-28 00:32:07 UTC`; review at `08:32:07 UTC`.

## 2026-12-28 00:42 UTC · Active · Guarded string predicates implemented

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted and generated archives are preserved. UTC is 00:42. Added inline bounded terms for exact core `str::starts_with` and `str::ends_with`. Generic external `Pattern` bodies were not treated as pure summaries; the inline route avoids claiming their external effects. Non-lifetime substitutions are accepted only for shared `&str`, while a `char` pattern remains a call diagnostic.
- Changed paths for this step: `compiler/src/scalar.rs`, `compiler/scalar.py`, `compiler/test_scalar.py`, `compiler/README.md`, `docs/JOURNAL.md` and `docs/ROADMAP.md`. The focused test evaluates all 49 input pairs for both predicates, checks the negative substitution control and passes native execution. No commit or push has been made.
- Next run full compiler/measurement/workspace/driver checks and strict payout, then continue with another tested boundary. Eight-hour goal start remains `2026-12-28 00:32:07 UTC`.

## 2026-12-28 00:39 UTC · Active · Next guarded string predicates started

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted and generated archives are preserved. Eight-hour goal start is `2026-12-28 00:32:07 UTC`; current UTC is 00:39. The next tested semantic boundary is exact core `str::starts_with` and `str::ends_with` over the existing bounded string domain. These two-argument pure predicates will use guarded identity summaries and focused interpreter/native/cache coverage rather than broadening unsupported string operations.
- Expected changed paths: `compiler/src/main.rs`, `compiler/src/scalar.rs`, `compiler/test_scalar.py`, `compiler/README.md`, `docs/JOURNAL.md` and `docs/ROADMAP.md`. No commit or push has been made.
- Next implement the summaries, run focused tests, then full verification and recheck UTC before claiming completion.

## 2026-12-28 00:38 UTC · Complete · String summaries and external replay verified

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted and generated archives are preserved. UTC is 00:38:37. Exact core `str::len` and `str::is_empty` summaries, bounded string interpretation, shared-cache acceptance and the driver-backed two-crate external revision replay are complete. An initial rustfmt check found formatting differences; rustfmt was applied and all checks were rerun successfully.
- Changed paths for these steps include `compiler/src/main.rs`, `compiler/src/scalar.rs`, `compiler/scalar.py`, `compiler/test_scalar.py`, `apps/circuit/tests/native.rs`, `compiler/README.md`, `docs/JOURNAL.md` and `docs/ROADMAP.md`. Verified: 30 compiler tests, 9 measurement tests, full workspace including 10 native tests, root/driver clippy, formatting, diff, unchanged baseline and strict payout. Strict output is `.tools/payouts-strict-string-summaries.json`. No commit or push has been made.
- Pending: generic `Peri<'_, T>` remains unsupported because `T` is not known to be ZST; `str::as_bytes`, unbounded strings and the H563 delay effect remain open. Next continue with a tested generic-token or proof-sharing boundary. Eight-hour goal start remains `2026-12-28 00:32:07 UTC`; review at `08:32:07 UTC`.

## 2026-12-28 00:35 UTC · Active · Guarded string summaries and reuse passed

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted and generated archives are preserved. UTC is 00:35. Added exact core `str::len` and `str::is_empty` identity summaries over the bounded seven-string domain. The summaries require the core `str` owner and exact signatures, preserve explicit empty effects, and participate in opt-in shared reuse after environment/dependency checks. `str::as_bytes` remains unsupported. Focused tests verify summary values, a different witness, malformed-shape failure, native execution and a positive cross-build cache hit.
- Changed paths for this step: `compiler/src/main.rs`, `compiler/src/scalar.rs`, `compiler/scalar.py`, `compiler/test_scalar.py`, `compiler/README.md`, `docs/JOURNAL.md` and `docs/ROADMAP.md`. The driver-backed two-crate replay regression from 00:33 also passes all 10 native tests. No commit or push has been made.
- Next run full compiler/measurement/workspace/driver checks and strict payout, then continue with generic `Peri<'_, T>` or another tested proof-reuse boundary. Eight-hour goal start remains `2026-12-28 00:32:07 UTC`.

## 2026-12-28 00:33 UTC · Active · Driver-backed external replay regression passed

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted and generated archives are preserved. UTC is 00:33. Added `driver_external_revision_changes_replay_identity` in `apps/circuit/tests/native.rs`. The two-crate fixture uses Cargo config to MIR-encode dependencies and sets `RUSTC_BOOTSTRAP`; it verifies that the driver produces a facts fingerprint, that changing only the alpha dependency body changes `Compiled::mir_id`, and that native replay rejects the old report.
- The focused test passes. Next run the complete native/workspace checks and continue with the next guarded semantic or proof-reuse boundary. Eight-hour goal start remains `2026-12-28 00:32:07 UTC`; no commit or push has been made.

## 2026-12-28 00:32 UTC · Active · Eight-hour continuation goal started

- Goal start UTC: `2026-12-28 00:32:07`; eight-hour review time: `2026-12-28 08:32:07`. Branch `main`, starting commit `5650fea`. Preserve all local uncommitted changes, generated archives and the tracked `research/compiler/composition.json` baseline. Do not commit or push without the user's authorization.
- Objective: continue the CircuitPR caller-diagnostics, guarded semantic extensions, proof-reuse and architecture work until the eight-hour review, rechecking UTC before every completion claim. Current verified state is the bounded string extension and all checks recorded at 00:31.
- Changed paths for this goal are recorded in subsequent checkpoints. Next complete the driver-backed two-crate external-body replay regression, then continue the next tested semantic or proof-reuse boundary. No background command is pending at the start of this goal.

## 2026-12-28 00:31 UTC · Complete · Bounded string extension verified

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted and generated archives are preserved. UTC is 00:31:37. The guarded shared-`&str` extension is complete for the bounded experiment: seven strings over `a`/`b` with length at most two are enumerated by both driver shape and interpreter, malformed shapes fail closed, and unsupported external string bodies remain outside shared proof reuse.
- Changed paths for this step: `compiler/src/scalar.rs`, `compiler/scalar.py`, `compiler/test_scalar.py`, `compiler/README.md`, `docs/JOURNAL.md` and `docs/ROADMAP.md`. Verified: 29 compiler tests, 9 measurement tests, full workspace including 9 native tests, root/driver clippy, formatting, diff, unchanged tracked baseline and strict payout. Strict output is `.tools/payouts-strict-string.json`; the focused test also passes native execution. No commit or push has been made.
- Pending: generic `Peri<'_, T>` remains unsupported because `T` is not known to be ZST; general external string operations and the H563 delay effect remain open. Next continue the driver-backed two-crate replay regression or the next guarded semantic extension. Preserve `.tools/caller-matrix-atomic-legacy-20261227` and all earlier archives.

## 2026-12-28 00:29 UTC · Active · Bounded string extension implemented

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted and generated archives are preserved. UTC is 00:29. Added a guarded shared-`&str` shape with an explicit alphabet `a`/`b` and maximum length two. The Python interpreter enumerates the seven logical strings, validates malformed shapes, and keeps unsupported external string bodies out of shared reuse. The focused test checks equal/different constant functions, an unsupported `str::len` callee, legacy shape failure and native execution; it passes.
- Changed paths for this step: `compiler/src/scalar.rs`, `compiler/scalar.py`, `compiler/test_scalar.py`, `compiler/README.md`, `docs/JOURNAL.md` and `docs/ROADMAP.md`. The driver was rebuilt successfully. No commit or push has been made.
- Next run the complete compiler and measurement suites, workspace/native checks, driver clippy, formatting, strict payout and baseline checks; then record final UTC and pending work.

## 2026-12-28 00:26 UTC · Active · Next guarded semantic extension started

- Branch `main`, starting commit `5650fea`; all prior changes remain local and uncommitted and generated archives are preserved. UTC is 00:26. The scheduled task resumes the CircuitPR caller-diagnostics and proof-reuse work. The next guarded semantic target is external `&str`, which remains unsupported until its domain and effects are explicit. This step will inspect the existing shape guards and add focused native/interpreter coverage rather than rebuilding the preserved matrix or changing `research/compiler/composition.json`.
- Changed paths for this step are expected to be `compiler/src/scalar.rs`, `compiler/scalar.py`, `compiler/test_scalar.py`, `docs/JOURNAL.md` and `docs/ROADMAP.md`. Prior verified state remains the complete workspace/compiler/measurement/clippy/strict-payout result recorded at 00:25. No commit or push has been made.
- Next inspect the reference and string lowering paths, implement the smallest fail-closed extension with explicit effects, run focused compiler tests and relevant native/workspace checks, then record the result and recheck UTC.

## 2026-12-28 00:25 UTC · Complete · Window boundary and replay compatibility verified

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. The continuation window ended at 00:22:37 UTC; final UTC is 00:25:26. The final review found that adding the fingerprint to `Compiled::mir_id` invalidated old saved reports. `Compiled::from_build` now preserves the legacy hash when no fingerprint is present, and `Compiled::matches` accepts either the current or legacy identity; native replay uses it. `crates/mir` still hashes every driver JSONL row, including external rows, and `bind_at` remains fail-closed.
- This step changed `apps/circuit/src/cli.rs`, `apps/circuit/src/verification/verify.rs`, `apps/circuit/tests/native.rs`, `docs/JOURNAL.md` and `docs/ROADMAP.md`. Added legacy Build deserialization/identity coverage and a driver-backed native replay regression. The full workspace, including 9 native tests, 12 MIR extraction tests, 28 compiler tests, 9 measurement tests, root/driver clippy, formatting, diff, strict payout and the unchanged baseline all pass. Strict output is `.tools/payouts-strict-window.json`.
- Pending: add a driver-backed two-crate external-body replay regression and continue the remaining definition/instance identity, proof evidence and source mapping work. No commit or push has been made; preserved matrix archives and `research/compiler/composition.json` remain unchanged.

## 2026-12-28 00:10 UTC · Active · Final architecture review pending

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. UTC is 00:10, within the continuation window ending 00:22:37. The external-facts fingerprint, missing-source-mapping guard, effect-presence migration and their tests pass the recorded checks. A final read-only review of the fingerprint and `bind_at` changes is running; no matrix archive or tracked baseline is being changed. No commit or push has been made.
- Next apply any must-fix review finding, rerun affected checks, and record the window-boundary result before 00:22:37 UTC.

## 2026-12-28 00:03 UTC · Active · Architecture boundaries verified

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. UTC is 00:03. The review's two gaps are addressed: `circuit_mir::fingerprint_facts` deterministically hashes all driver JSONL rows, `Build.facts_fingerprint` is included in `Compiled::mir_id`, and `bind_at` returns no schema with a diagnostic for a missing reachable source mapping. Added tests for external-body sensitivity/order independence, build identity, and missing source mapping. Full workspace, 8 native tests, 12 mir extraction tests, 28 compiler tests, 9 measurement tests, root/driver clippy, formatting, diff, strict payout and unchanged baseline checks pass. `Cargo.lock` records the new `blake3` dependency for `circuit-mir`.
- Next record the window-boundary checkpoint at 00:22 UTC and leave all changes local and uncommitted. Preserve every archive and the tracked `research/compiler/composition.json` baseline.

## 2026-12-27 23:57 UTC · Active · Architecture review found two boundary gaps

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. UTC is 23:57, within the continuation window ending 00:22:37. The read-only review found that external dependency rows are discarded from `Build`, so an external-only revision can leave `Compiled` identity unchanged; `bind_at` also silently skips a reachable MIR node with no source candidate and can return a partial schema without diagnostics.
- Next implement the smallest safe boundary migration: preserve a deterministic fingerprint of all driver facts, including external `def`, `body`, `calls` and `effects`, in `Build`/`Compiled`; make missing reachable source mappings fail closed in `bind_at`. Add focused external-revision and missing-mapping regressions, then run affected native/mir/workspace checks before the window ends. Preserve all archives and the tracked baseline.

## 2026-12-27 23:40 UTC · Active · Serialized null effect boundary verified

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. UTC is 23:40. `Node.effects` now uses a custom deserializer: a missing field remains `None`, while explicit JSON `null` becomes `Some(Null)` and is fail-closed. The model tests cover direct and serialized null round-trips; the prove regression confirms serialized null produces `Open` with `declares effects`. Focused tests, full workspace, native tests, root clippy, formatting and strict payout pass. The final atomic archive and tracked baseline remain unchanged.
- Next run final compiler/measurement/driver-clippy/diff checks, recheck UTC, and continue with the next architecture boundary if time remains. No commit or push has been made.

## 2026-12-27 23:36 UTC · Active · Serialized null effect gap found

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. UTC is 23:36. The effect-boundary review found that serde deserializes wire-format `effects: null` as `None`, bypassing the new fail-closed `has_effects` guard even though direct `Some(Null)` is rejected by `circuit_prove`. All relevant call sites otherwise consistently use `has_effects`.
- Next preserve explicit null during `Node.effects` deserialization while keeping missing fields as `None`, and add a round-trip plus `circuit_prove` regression test. Then rerun focused and full verification. The final atomic matrix archive and tracked baseline remain unchanged.

## 2026-12-27 23:30 UTC · Active · Effect presence boundary verified

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. UTC is 23:30. `circuit_model::Node::has_effects` now provides one conservative presence check (`is_some()`), and the affected execute, prove, verification, editing and inspection call sites use it. The new `crates/model/tests/effects.rs` covers absent, null and object effects. Focused model/outcome tests, the full workspace, native tests, root/driver clippy, formatting and strict payout all pass. The final atomic archive and tracked baseline were not changed.
- Next run the final compiler/measurement/format/diff checks, recheck UTC, and continue with instance identity, proof evidence or source mapping if time remains. No commit or push has been made.

## 2026-12-27 23:27 UTC · Active · Effect presence boundary started

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. UTC is 23:27. The final atomic replay and all prior checks are complete. The next narrow architecture boundary is effect handling: `circuit_execute` treats any present `Node.effects` value as impure, while `circuit_prove` ignores `Some(Null)`. Centralize presence in `Node::has_effects` using conservative `is_some()` semantics, migrate the affected call sites, and add a focused null/object/absent test. Do not change the final matrix archive or tracked baseline.
- Next run focused model/execute/prove tests, then native/workspace/clippy/formatting/strict verification and record the result.

## 2026-12-27 23:25 UTC · Active · Final verification and external coverage completed

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. UTC is 23:25. The final replay/comparison and documentation are complete. A permanent external custom-`core` dependency test now asserts unsupported callers and an unsupported exported `load` row with empty effects; all 28 compiler tests and 9 measurement tests pass. Native/workspace tests, root/driver clippy, formatting, diff, strict payout and the unchanged tracked baseline check also pass. Free disk space is about 8.5 GiB.
- The preserved final evidence is `.tools/caller-matrix-atomic-legacy-replay.json`, `.tools/caller-matrix-atomic-legacy-replay.details.json` and `.tools/caller-matrix-atomic-legacy-comparison.json`. No commit or push has been made.
- Next continue the next tested architecture boundary while the window remains active, or record the completed experiment at the window boundary. Keep all stopped archives and the tracked baseline.

## 2026-12-27 23:22 UTC · Active · Guarded atomic replay measured

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. UTC is 23:22. The final matrix and shared-cache replay are complete: 110 accepted builds, 2,468 rows, 4 equal, 2 different and 2,462 unknown. Supported external imports are 1,407 definitions across 95 builds versus 1,000/89 in the metadata baseline. Metrics are unchanged; diagnostics differ in 96 rows, primarily the expected atomic input-shape to raw-pointer/UnsafeCell projection changes. All six compared cache-hit pairs are zero.
- The two baseline equal verdicts that became unknown are `TrngEntCtl::from` and `Lsedrv::from`; their external PAC revisions changed (`nxp-pac` `2bfe368…` to `bc8d8f3…`, and `stm32-metapac` tag `37a22f3…` to `c4bec50…`), so stable external ADT identities correctly fail closed. `RDesInfo::valid` retains witness `[[0, 0]]`, `byte_to_bcd2(10)` retains `(1, 16)` versus `(1, 0)`, and H563 `wait_for_out_packet_memory` remains unknown on `wait::block_for_ns`.
- Preserved outputs: `.tools/caller-matrix-atomic-legacy-replay.json`, `.tools/caller-matrix-atomic-legacy-replay.details.json`, and `.tools/caller-matrix-atomic-legacy-comparison.json`. `docs/ROADMAP.md` and `research/compiler/README.md` now record the bounded result. The tracked `research/compiler/composition.json` baseline is unchanged.
- Next run final focused/workspace/formatting/diff verification, recheck UTC, and continue with the next architecture boundary if the window remains active. No commit or push has been made.

## 2026-12-27 23:20 UTC · Active · Complete legacy matrix collected

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. UTC is 23:20. The legacy-compatibility matrix completed with exit 0. `inspect_matrix` verified 110 expected and accepted builds with no missing, incomplete or extra configurations; 110 `ok` markers remain. Only generated `target-*` caches were removed, reducing the archive from 9.0 GB to 1.3 GB and increasing free space to about 8.6 GiB.
- Run the shared-cache replay into new paths `.tools/caller-matrix-atomic-legacy-replay.json` and `.tools/caller-matrix-atomic-legacy-replay.details.json`. Resume command: `CIRCUIT_LAB="$PWD/.tools/caller-matrix-atomic-legacy-20261227" timeout 900 python3 -B research/compiler/compiler_measure.py --matrix-host aarch64-apple-darwin --shared-cache --out "$PWD/.tools/caller-matrix-atomic-legacy-replay.json"`.
- Compare statuses, metrics, diagnostics, evidence and cache hits with `.tools/caller-matrix-metadata-replay-final.json`; preserve the tracked baseline.

## 2026-12-27 23:04 UTC · Active · Legacy compatibility review passed

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. UTC is 23:04. The follow-up read-only review found no must-fix soundness issues. It confirmed current PhantomData support, fail-closed legacy rows, changed token definition detection, core guards and ordering/effects; all 27 scalar tests pass. The matrix in `.tools/caller-matrix-atomic-legacy-20261227` (PID `43194`) is still running and was not inspected by the reviewer. `compiler/README.md` now explicitly documents the legacy incomplete-shape result.
- Next collect the matrix, verify all 110 builds and run the fresh shared-cache replay into new output paths. Preserve all archives and the tracked baseline.

## 2026-12-27 23:02 UTC · Active · Legacy compatibility driver verified

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. UTC is 23:02, with about 9.9 GiB free. All 27 compiler tests, 9 measurement tests, 7 native tests, full workspace, root/driver clippy, formatting, diff and strict payout pass after the missing-token-field fail-closed fix and explicit PhantomData field marker. The stopped token archive retains 51 `ok` markers and is 114 MB after generated-cache cleanup.
- Start a fresh fixed-driver matrix in `.tools/caller-matrix-atomic-legacy-20261227` with `timeout 1200`. Do not edit or rebuild the driver until its replay is complete. Resume command: `CIRCUIT_LAB="$PWD/.tools/caller-matrix-atomic-legacy-20261227" timeout 1200 bash research/compiler/compiler_build.sh > .tools/caller-matrix-atomic-legacy-20261227.log 2>&1`.

## 2026-12-27 23:00 UTC · Active · Legacy token compatibility fixed

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. UTC is 23:00. The review found that legacy token rows without `fields` could still compare equal. `scalar.type_key` now rejects missing field evidence and `compare` returns `unknown: incomplete token shape`; the exporter explicitly emits an empty field list for `PhantomData` so current rows remain supported. A legacy/legacy, legacy/legacy and legacy/new regression test passes, and all 27 compiler tests pass. The token matrix was stopped after 51 of 110 builds while the driver was rebuilt; its archive is diagnostic only.
- Next clean only generated target caches, rerun measurement/native/workspace/clippy/strict checks, and start a fresh fixed-driver matrix with enough disk space. Preserve all archives and the tracked baseline.

## 2026-12-27 22:57 UTC · Active · Final token driver verified

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. UTC is 22:57. Native/workspace tests, root/driver clippy, formatting, diff and strict payout pass after the token field-identity fix. The stopped revision archive was reduced from 2.1 GB to 126 MB by removing only its 16 generated `target-*` caches; all 54 `ok` markers and evidence remain preserved. About 9.1 GiB is free.
- Start a fresh fixed-driver matrix in `.tools/caller-matrix-atomic-token-20261227` with `timeout 1200`. Do not edit or rebuild the driver until its replay is complete. Resume command: `CIRCUIT_LAB="$PWD/.tools/caller-matrix-atomic-token-20261227" timeout 1200 bash research/compiler/compiler_build.sh > .tools/caller-matrix-atomic-token-20261227.log 2>&1`.

## 2026-12-27 22:53 UTC · Active · Local token definition fixed

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. UTC is 22:53. `token_shape` now exports recursively checked field shapes, and `scalar.type_key` includes those fields while remaining compatible with older token rows that lack them. The revision regression test now also covers `Marker` versus `Marker(PhantomData<u8>)` and requires `different types`; unchanged local token, record and enum comparisons still pass. All 26 compiler tests, 9 measurement tests, formatting and diff checks pass.
- Next run native/workspace/clippy/strict verification, then start a new fixed-driver matrix and replay. The stopped revision archive remains diagnostic only.

## 2026-12-27 22:53 UTC · Active · Review found local token definition gap

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. UTC is 22:53. The revision-safe review found that local token identity still collapses `Marker` and `Marker(PhantomData<u8>)` because `token_shape` recursively validates fields but emits only the outer identity. The matrix was stopped after 53 of 110 builds; its archive will be preserved and is not a final result.
- Next include token field identities in the exported shape/type key, add a changed-definition negative control while retaining the unchanged-revision test, rebuild and rerun checks before a fresh matrix. Preserve all stopped archives and the tracked baseline.

## 2026-12-27 22:49 UTC · Active · Revision-safe driver verified

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. UTC is 22:49, with about 9.2 GiB free. The new local-ADT regression test and all 26 compiler tests, 9 measurement tests, 7 native tests, full workspace, root/driver clippy, formatting, diff and strict payout pass with the rebuilt driver. Stable identity remains used for external ADTs; local ADTs retain source identity across revisions.
- Start a fresh fixed-driver matrix in `.tools/caller-matrix-atomic-revision-20261227` with `timeout 1200`. Do not edit or rebuild the driver until its replay is complete. Resume command: `CIRCUIT_LAB="$PWD/.tools/caller-matrix-atomic-revision-20261227" timeout 1200 bash research/compiler/compiler_build.sh > .tools/caller-matrix-atomic-revision-20261227.log 2>&1`.

## 2026-12-27 22:47 UTC · Active · Atomic replay exposed revision identity regression

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. UTC is 22:47. The completed diagnostic-identity replay preserved 110 builds and 2,468 rows, but changed the baseline from 6 equal / 2 different / 2,460 unknown to 0 equal / 1 different / 2,467 unknown. Seven rows lost status because stable crate IDs for local ADTs differ between base and head; `Metadata::new`, `TrngEntCtl::from`, `Resolution::bits`, `RDesInfo::valid`, `PixelFormat::bytes_per_pixel`, `Lsedrv::from` and `SenseKey::from_bits` became `unknown` with `different types`. Imports also rose from 1000/89 to 1407/95 supported external definitions/builds. The replay archive is preserved as diagnostic evidence, not accepted as a final result.
- The driver now uses stable crate/definition identities for external ADTs while retaining crate/ADT paths for local ADTs. A new focused test covers local token, record and enum comparisons across changed revisions; all 26 compiler tests and 9 measurement tests pass. Next rerun native/workspace/clippy/strict checks, start a fresh matrix in `.tools/caller-matrix-atomic-revision-20261227`, and replay it without editing the driver.

## 2026-12-27 22:46 UTC · Active · Complete atomic matrix collected

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. UTC is 22:46. The diagnostic-identity matrix completed with exit 0. `inspect_matrix` verified 110 expected builds, 110 accepted builds, no missing, incomplete or extra configurations, and 110 `ok` markers. Only the 30 generated `target-*` caches were removed; the retained archive is 1.3 GB with all JSONL facts and envelopes preserved, and about 9.2 GiB is free.
- Run the long shared-cache replay into new paths `.tools/caller-matrix-atomic-diagnostic-replay.json` and `.tools/caller-matrix-atomic-diagnostic-replay.details.json`. Resume command: `CIRCUIT_LAB="$PWD/.tools/caller-matrix-atomic-diagnostic-20261227" python3 -B research/compiler/compiler_measure.py --matrix-host aarch64-apple-darwin --shared-cache --out "$PWD/.tools/caller-matrix-atomic-diagnostic-replay.json"`.
- After replay, compare statuses, metrics, diagnostics, evidence and cache hits with `.tools/caller-matrix-metadata-replay-final.json`; preserve the tracked `research/compiler/composition.json` baseline.

## 2026-12-27 22:31 UTC · Active · Diagnostic identity review passed

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. UTC is 22:31. The follow-up read-only review found no must-fix correctness issues. It confirmed rejection of custom crates named `core`, stable ADT identities, ordering panic/effect behavior, and documentation alignment; its independent external-crate probe also produced an unsupported custom load row. A non-blocking coverage note suggests a permanent assertion for that external row. The fixed-driver matrix in `.tools/caller-matrix-atomic-diagnostic-20261227` (PID `43209`) was dispatched and was not awaited or inspected by the reviewer.
- Next collect the matrix result, verify all 110 builds, run the fresh shared-cache replay and compare it with `.tools/caller-matrix-metadata-replay-final.json`. Preserve the stopped archives and tracked baseline.

## 2026-12-27 22:28 UTC · Active · Core DefId identity verified

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. UTC is 22:28. The driver now uses rustc diagnostic-item `DefId` equality for core `Atomic` and `Ordering`, checks the actual inherent impl for atomic methods, and includes stable crate/definition hashes in ADT type identities. A custom crate named `core` is covered by a negative control and fails closed at input shape instead of receiving a hard-coded atomic summary. All 25 compiler tests, 9 measurement tests, 7 native tests, the full workspace suite, root/driver clippy, formatting, diff checks and strict payout pass with the rebuilt driver.
- Start a fresh fixed-driver matrix in `.tools/caller-matrix-atomic-diagnostic-20261227` with `timeout 1200`. Do not edit or rebuild the driver until its replay is complete. Resume command: `CIRCUIT_LAB="$PWD/.tools/caller-matrix-atomic-diagnostic-20261227" timeout 1200 bash research/compiler/compiler_build.sh > .tools/caller-matrix-atomic-diagnostic-20261227.log 2>&1`.

## 2026-12-27 22:24 UTC · Active · Final review requires core DefId identity

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. UTC is 22:24. The final read-only review found that crate-name/path guards can accept a user-defined crate named `core`; its custom `Atomic<bool>::load` can differ for `Acquire` while the identity summary reports equality. The matrix was stopped after 80 of 110 builds, and only its generated `target-*` caches were removed; the 731 MB evidence archive remains preserved.
- Next replace the name/path checks with rustc diagnostic-item identity for `Atomic` and `Ordering`, include stable definition identity in atomic type keys, add a custom-core negative control, rebuild, and rerun focused and full checks before starting a new matrix. Do not treat the stopped matrix as a final result.

## 2026-12-27 22:16 UTC · Active · Resume fixed-driver atomic verification

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. UTC is 22:16. The newest checkpoint and Git state were checked before continuing. The fixed-driver matrix in `.tools/caller-matrix-atomic-core-20261227` (PID `80111`, bounded by `timeout 1200`) and its read-only review are still running; no driver edit or rebuild is needed for this resume step.
- Next inspect only non-overlapping measurement evidence while those jobs run. After their results arrive, verify all 110 builds, replay with a shared cache into fresh atomic-specific outputs, compare against `.tools/caller-matrix-metadata-replay-final.json`, and rerun affected checks after any required fix. Preserve every archive and the tracked `research/compiler/composition.json` baseline.

## 2026-12-27 22:11 UTC · Active · Core atomic path fixed

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. UTC is 22:11. A partial real-matrix inspection exposed another fail-closed case: direct `no_std` core exports use a different `DefPath` identity from `std` reexports, so the first ordering guard rejected valid loads. The driver now validates the actual core `Ordering` `Ty`/ADT instead of relying on one string path, while retaining exact arity, shape, variant and discriminant checks. A dedicated `#![no_std]` acceptance test passes; all 24 compiler tests, 9 measurement tests, 7 native tests, full workspace, both clippy checks, formatting, diff and strict payout pass with the rebuilt driver. The stopped final archive's generated target caches were removed; its evidence is preserved.
- Start a new fixed-driver matrix in `.tools/caller-matrix-atomic-core-20261227` with `timeout 1200`. No driver edit or rebuild is allowed until its replay is complete.

## 2026-12-27 22:06 UTC · Active · Final atomic driver verification

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. UTC is 22:06, with about 11 GiB free after generated-cache cleanup. All final pre-matrix checks pass: 23 compiler tests, 9 measurement tests, 7 native tests, the full workspace suite with local Z3 and `--include-ignored`, root and driver clippy, both formatting checks, `git diff --check`, and strict payout verification using a freshly built release binary.
- Start the final fixed-driver matrix in `.tools/caller-matrix-atomic-final-20261227` with `timeout 1200`. Do not rebuild or edit the driver while it runs; preserve all earlier diagnostic archives and the tracked baseline. Resume command: `CIRCUIT_LAB="$PWD/.tools/caller-matrix-atomic-final-20261227" timeout 1200 bash research/compiler/compiler_build.sh > .tools/caller-matrix-atomic-final-20261227.log 2>&1`.

## 2026-12-27 22:03 UTC · Active · Atomic review gaps addressed

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. UTC is 22:03. The second read-only review confirmed the ordering switch and exact signature guards, and noted that synthesized load panics were missing from effect metadata. The driver now exports `["external", "panic"]` for supported atomic loads. Tests additionally cover exhaustive `AtomicU8` and `AtomicI8` loads, representative `AtomicU32`/`AtomicI32` values, a same-result/different-atomic-input negative control, invalid-load cache non-storage, and native `Release`/`AcqRel` panics. The earlier ordering matrix was stopped after a clippy bool-comparison error; its generated target caches were removed while its 49 `ok` markers and evidence archive were preserved. All 23 focused compiler tests pass after the fixes.
- Next run the complete compiler/measurement/native/workspace/clippy/formatting/strict checks with this final driver, then start one fresh matrix and do not change the driver until its replay is complete.

## 2026-12-27 21:57 UTC · Active · Atomic ordering fix verified

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. UTC is 21:57. The stopped archive was reduced from 7.0 GB to 753 MB by removing only its generated `target-*` caches; all 82 `ok` markers and JSONL/envelope evidence remain. The driver now validates exact atomic signatures and emits an ordering switch: `Relaxed`, `Acquire` and `SeqCst` return the atomic value, while `Release` and `AcqRel` panic. Driver-backed tests cover variable/fixed invalid orderings, `AtomicBool`, `AtomicU8`, `AtomicU32`, signed `AtomicI8`/`AtomicI32`, different atomic identities, native panic checks, and explicit new/load/store/fetch cache behavior. All 23 compiler tests and 9 measurement tests pass; formatting and diff checks pass.
- Start a fresh fixed-driver matrix in `.tools/caller-matrix-atomic-ordering-20261227` with `timeout 1200`; preserve the stopped diagnostic archive and every earlier archive. Resume command: `CIRCUIT_LAB="$PWD/.tools/caller-matrix-atomic-ordering-20261227" timeout 1200 bash research/compiler/compiler_build.sh > .tools/caller-matrix-atomic-ordering-20261227.log 2>&1`.

## 2026-12-27 21:54 UTC · Active · Atomic review found a panic gap

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. UTC is 21:54. The read-only atomic review found that the hard-coded `Atomic::load` identity summary ignores the `Ordering` argument: variable `Release` and `AcqRel` orderings panic natively but can be reported equal by the interpreter. The full workspace suite and native tests passed for the independent shared-difference refactor. The fixed-driver atomic matrix was stopped with SIGTERM after 81 of 110 builds; its archive is preserved and will not be treated as a valid final result.
- Next make the identity summary fail closed on unexpected signatures and model the valid/invalid ordering cases, add driver-backed variable-ordering, width, signed, type-identity and cache-effect tests, then rebuild and start a fresh matrix. The earlier matrix remains diagnostic only.

## 2026-12-27 21:50 UTC · Active · Shared observable-difference boundary implemented

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. UTC is 21:50. `crates/execute` now owns both `same_result_kind` and `outcome_difference`; `apps/circuit/src/verification/verify.rs` re-exports the latter as `difference`, preserving existing callers while removing its duplicate `flat`/match implementation. The focused outcome suite passes both tests, all 7 native tests pass, and formatting/whitespace checks pass. The atomic matrix is still running; no driver source or archive was changed by this step.
- Next run the full workspace and clippy checks, then wait for the atomic matrix/review and perform its replay comparison. Preserve all archives and the tracked baseline.

## 2026-12-27 21:48 UTC · Active · Shared observable-difference boundary started

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. UTC is 21:48, within the continuation window. While the fixed-driver atomic matrix runs and the read-only atomic review is pending, this step independently centralizes the second observable-outcome comparison: `verify::difference` currently duplicates open/panic/returned behavior and tuple flattening. Move that exact behavior behind `circuit_execute`, preserve the existing `verify::difference` call sites through a re-export, and extend the focused outcome tests. Do not edit the driver or matrix archive in this step.
- Next add the shared function and tests, run focused and workspace verification, then record the result. The atomic matrix and review remain separate background work.

## 2026-12-27 21:43 UTC · Active · Atomic driver verification

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. UTC is 21:43. With the atomic driver, all 22 compiler tests, 9 measurement tests, 7 native tests, the full workspace suite with local Z3 and `--include-ignored`, root and driver clippy, both formatting checks and `git diff --check` pass. `compiler/README.md` and the roadmap now describe the guarded load/new scope and remaining store/fetch effects.
- Fresh atomic matrix PID `76198` is still running; 47 of 110 `ok` markers were present at this checkpoint. Next perform a read-only soundness review while it finishes, then replay into new atomic-specific output paths and compare verdicts, diagnostics and cache behavior with the metadata baseline. Preserve all archives.

## 2026-12-27 21:40 UTC · Active · Atomic shape probe and matrix started

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. UTC is 21:40. The guarded atomic shape now preserves crate/ADT identity and uses the finite domain of its scalar value. Driver-written identity programs cover only `Atomic::load` and `Atomic::new`; `store` and fetch operations remain unsupported because their MIR has raw-pointer/UnsafeCell projections and explicit effects. The acceptance test proves `AtomicBool` load orderings and constructors equal over both inputs, keeps store/fetch open, and runs a native Rust program covering load, store, fetch_add and bool operations. All 22 compiler tests and 9 measurement tests pass.
- Start a fresh fixed-driver matrix in `.tools/caller-matrix-atomic-20261227` as a bounded background job with `timeout 1200`; preserve every earlier archive and the tracked baseline. Resume command: `CIRCUIT_LAB="$PWD/.tools/caller-matrix-atomic-20261227" timeout 1200 bash research/compiler/compiler_build.sh > .tools/caller-matrix-atomic-20261227.log 2>&1`.

## 2026-12-27 21:37 UTC · Active · Guarded atomic experiment started

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. UTC is 21:37, and the eight-hour window is still active. The next experiment targets the ranked `Atomic<bool>`/`Atomic<u32>` input class rather than starting another broad matrix. The chosen scope is a guarded shared-reference atomic shape with a finite underlying scalar domain and preserved crate/ADT identity; atomic calls and effects will be added only after the shape probe identifies the next blocker. Existing token, record, reference and cache guards remain unchanged.
- Next implement the shape in `compiler/src/scalar.rs` and its finite-domain handling in `compiler/scalar.py`, compile small `load`/`store`/`fetch_add` fixtures, and inspect the resulting diagnostics. Preserve all archives and the tracked baseline.

## 2026-12-27 21:35 UTC · Active · Outcome boundary verified

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. UTC is 21:35, within the continuation window ending 2026-12-28 00:22:37 UTC. The shared `circuit_execute::same_result_kind` boundary and its new test pass. The full workspace suite with local Z3, the driver and `--include-ignored`, all 7 native tests, root and driver clippy, strict payout verification, both formatting checks and `git diff --check` pass. Free disk space remains about 12 GiB after removal of the 30 generated target caches.
- The metadata matrix and replay archives are preserved; no commit or push was made. Next work is another narrow semantic or architecture boundary, with the remaining instance identity, effect handling, proof evidence and source mapping issues kept in `docs/ROADMAP.md`. A one-time resume remains scheduled for 2026-12-28 00:22 UTC as OpenChamber task `58db197e-cd4c-4449-83b7-d5f5a9bb5612`.

## 2026-12-27 21:32 UTC · Active · Outcome semantics boundary implemented

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. UTC is 21:32. `crates/execute/src/lib.rs` now owns `same_result_kind`, and `apps/circuit/src/verification/verify.rs` uses that shared function instead of a duplicate private implementation. Added `crates/execute/tests/outcomes.rs` covering returned non-boolean values, boolean mismatches, arity, panic messages and open outcomes. The first focused run found a closure type-inference error and rustfmt differences; both are fixed. The focused test and all 7 native tests pass. Next run the full workspace, clippy and final formatting checks, then record the remaining architecture work.

## 2026-12-27 21:32 UTC · Active · Architecture boundary step started

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. UTC is 21:32. The metadata cache step is complete and `docs/ROADMAP.md` records its bounded matrix result. This step starts the first narrow architecture migration: move the observable outcome comparison from `apps/circuit/src/verification/verify.rs` into `crates/execute`, preserving its exact panic, return, boolean and arity semantics behind a tested public boundary. No driver or matrix archive will be changed in this step.
- Next add the shared function and focused outcome tests, update the CLI import, then run native, workspace and formatting checks. Remaining duplicated instance identity, effect handling and source mapping stay visible in the roadmap.

## 2026-12-27 21:31 UTC · Active · Metadata cache step verified

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. UTC is 21:31. The final metadata replay and all verification pass: 21 compiler tests, 9 measurement tests, 7 native tests, the full workspace suite with local Z3 and `--include-ignored`, root and driver clippy, both formatting checks, `git diff --check` and strict payout verification. The generated target caches remain removed; the retained metadata archive is 1.3 GB and free disk space is about 12 GiB.
- The validated replay has the same verdicts as the earlier metadata replay and the generic-records baseline; only diagnostic fields differ. Positive cross-build reuse is established by the identical-independent-build acceptance test, while the real matrix's six compared contexts have zero hits. `docs/ROADMAP.md` will record this bounded result. Next migrate one duplicated MIR semantics boundary behind a tested interface rather than starting another driver-changing matrix.

## 2026-12-27 21:28 UTC · Active · Validated replay and positive reuse probe

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. UTC is 21:28. `.tools/caller-matrix-metadata-replay-final.json` and `.details.json` are complete: 110 builds, 2,468 rows, 6 equal, 2 different and 2,460 unknown. Compared with `.tools/caller-matrix-metadata-replay.json`, there are no changes; compared with the generic-records baseline, only 59 diagnostic fields differ. The six compared contexts still have zero shared hits, so the matrix demonstrates fail-closed behavior but no positive matrix reuse.
- A separate compiled probe of identical independent builds loaded both driver envelopes and produced 256 warm shared hits on the second context with an equal result. The acceptance test now includes that positive cross-build case; all 21 compiler tests still pass. Next run native, full workspace, clippy, formatting and strict payout checks, then update the roadmap with this bounded result.

## 2026-12-27 21:28 UTC · Active · Cache acceptance coverage completed

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. UTC is 21:28. The driver now fails compilation if it cannot read its own executable for the metadata envelope instead of silently omitting it. Added compiled checks that overflow panics and timeouts are not cached, direct checks for missing/mismatched/canonical envelopes and every explicit environment field, and a measurement-reader test proving that `--shared-cache` is opt-in and reports hits only when enabled. All 21 compiler tests and 9 measurement tests pass; both formatting checks and `git diff --check` pass.
- Next run a fresh replay into `.tools/caller-matrix-metadata-replay-final.json` and `.details.json` using the validated cache code, compare it with the earlier replay, then run native, workspace, clippy and strict verification. Preserve the earlier replay and all archives.

## 2026-12-27 21:26 UTC · Active · Fail-closed cache validation fixed

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. UTC is 21:26. `compiler/composition.py` now validates explicit environments with the same complete schema as loaded metadata, associates each local JSONL compilation with its matching envelope by filename, rejects missing or mismatched envelopes, and canonicalizes envelope order before fingerprinting. The first test run exposed a list-versus-string schema mismatch in the aggregated environment; after making the environment fields consistently list-valued, all 20 compiler tests pass, including new missing-envelope, canonical-order, wrong-type and external-effect checks.
- Next add coverage that panics and timeouts are not cached, make driver envelope writing fail rather than silently skip an unreadable executable, and add a focused matrix-reader cache test. Then rerun the metadata replay and full verification.

## 2026-12-27 21:23 UTC · Active · Metadata replay and review findings

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. UTC is 21:23. The retained metadata archive produced `.tools/caller-matrix-metadata-replay.json` and `.details.json` with `complete: true`, 110 builds, 2,468 rows and the same 6 equal, 2 different and 2,460 unknown verdicts as the generic-records replay. Only 59 diagnostic fields changed; all compared statuses, metrics, configurations, dependencies and evidence match after removing `cache_hits`. The opt-in matrix path recorded zero shared hits in its six compared contexts, so it does not by itself demonstrate a positive cross-build hit.
- Read-only subagent `ses_d46a8b16effehzQCWyZrcnkt1N` reviewed the cache changes. It found that explicit environments bypass full validation, duplicate same-crate envelopes can be masked or ordered differently, and negative external-effect/replay cases need coverage. A filename probe confirmed that each local JSONL file in the archive has exactly one matching `circuit-environment-<crate>-<pid>.json` envelope; 538 local JSONL files matched, with no missing or mismatched envelope.
- Next implement fail-closed environment validation and one-to-one JSONL/envelope association, add negative acceptance tests, rerun the focused suites and replay. Preserve all archives and the tracked baseline.

## 2026-12-27 21:17 UTC · Active · Disk cleanup verified

- Branch `main`, starting commit `5650fea`; all source changes remain local and uncommitted. UTC is 21:17. Removed exactly 30 generated `target-*` directories from `.tools/caller-matrix-metadata-20261227`; the retained archive is now 1.3 GB instead of 9.0 GB. Free space increased from 4.6 GiB to 13 GiB. The archive still has all 110 `ok` markers and 543 environment envelopes including the preflight fixture; no tracked baseline or source file was deleted.
- Next run the shared-cache replay into `.tools/caller-matrix-metadata-replay.json` and `.details.json`, then compare verdicts and cache hits with the preserved generic-records replay. Resume command: `CIRCUIT_LAB="$PWD/.tools/caller-matrix-metadata-20261227" python3 -B research/compiler/compiler_measure.py --matrix-host aarch64-apple-darwin --shared-cache --out "$PWD/.tools/caller-matrix-metadata-replay.json"`.

## 2026-12-27 21:16 UTC · Active · Disk-space cleanup

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. The completed metadata matrix used about 9.0 GB, including generated `target-*` build caches, while only 4.6 GiB was free. The user asked about the disk usage. This interrupts the pending replay briefly; the archive itself is preserved.
- Next remove only the generated `target-*` directories directly inside `.tools/caller-matrix-metadata-20261227`, then verify free space and run the planned shared-cache replay from the retained JSONL facts. No source archive, replay output or tracked baseline is deleted.

## 2026-12-27 21:14 UTC · Active · Metadata matrix completed

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. UTC is about 21:14, within the window ending 2026-12-28 00:22:37 UTC. Background PID `72893` finished with exit code 0; `.tools/caller-matrix-metadata-20261227` has all 110 expected builds, 110 `ok` markers, 542 driver environment envelopes and `complete: true`, with no missing, incomplete or extra builds.
- Next run the long shared-cache replay into new paths `.tools/caller-matrix-metadata-replay.json` and `.details.json`, compare it with `.tools/caller-matrix-generic-records-replay.json`, and inspect actual cache hits and verdict changes. Preserve this archive and the tracked baseline. Resume command: `CIRCUIT_LAB="$PWD/.tools/caller-matrix-metadata-20261227" python3 -B research/compiler/compiler_measure.py --matrix-host aarch64-apple-darwin --shared-cache --out "$PWD/.tools/caller-matrix-metadata-replay.json"`.

## 2026-12-27 21:10 UTC · Active · Compact environment fingerprint

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. `compiler/composition.py` now caches a SHA-256 fingerprint of the canonical environment JSON instead of repeatedly embedding the full multi-crate envelope in every proof key. The environment is still validated in full before reuse; dependency fingerprints and fail-closed behavior are unchanged. All 19 compiler tests pass, including automatic changed-dependency invalidation and option-fingerprint invalidation. The fresh matrix remains active; next verify its completion and replay with the compact keys.

## 2026-12-27 21:09 UTC · Active · Actual cfg envelope probe

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. A temporary two-build probe compiled the same fixture with `feature="alpha"` and `feature="beta"`. Each driver-written envelope contained the corresponding `features` and `feature=...` cfg entries while the tracked-option hash stayed unchanged, confirming that cfg metadata independently invalidates shared reuse. The probe used a fresh temporary directory and did not alter project sources or archives.
- The metadata matrix is continuing normally; 77 of 110 `ok` markers were present at this checkpoint. Next complete the matrix and its shared-cache replay.

## 2026-12-27 21:09 UTC · Active · String extension probe rejected

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. The ranked details confirm that the largest remaining `&str` class is not a small local scalar extension: callers also require external `std::fmt::Arguments` and `std::fmt::Arguments::from_str` bodies, while a general string domain has no fixed finite bound. No driver or evaluator change was made for this probe.
- Decision: keep `&str` and its reference-containing destinations unsupported rather than introducing an unbounded or project-specific string model. The fresh metadata matrix remains the current driver-changing step; after its replay, the next candidate is an explicitly guarded effect/domain extension or the architecture boundary migration.

## 2026-12-27 21:08 UTC · Active · Legacy shared-cache replay verified

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. A new `--shared-cache` replay of `.tools/caller-matrix-generic-records-20261227` is preserved as `.tools/caller-matrix-generic-records-shared-old-replay.json` and `.details.json`. It has the same 2,468 rows and 6 equal, 2 different, 2,460 unknown results as the preceding replay; all statuses, metrics, configurations, dependencies, diagnostics and evidence match after removing the new `cache_hits` fields. All 12 compared contexts have zero shared hits because the legacy archive has no driver envelopes, so the opt-in path fails closed without changing the tracked baseline.
- The fresh metadata matrix PID `72893` is still building; 70 of 110 `ok` markers were present at this checkpoint. Next wait for its own completion, then run the corresponding shared-cache replay and inspect actual hits and verdict changes.

## 2026-12-27 21:06 UTC · Active · Full verification and architecture trace

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. The full workspace suite with `CIRCUIT_REQUIRE_Z3=1`, local Z3, the driver and `--include-ignored` passes, including the exhaustive proof matrix and local ripgrep/payout fixtures. `scripts/test_review_pr.py` passes 4 tests and the VS Code suite passes 5. The first studio run failed all 20 tests because `CIRCUIT_BIN` resolved to `apps/studio/target/release/circuit`; rerunning with the absolute root binary `target/release/circuit` passes all 20. No source change was needed for that invocation error.
- Read-only architecture trace: the driver exports typed JSONL; `crates/mir::Build` reads local definitions and the separate human-readable `library.mir`; `apps/circuit/src/verification/verify.rs::pair` calls `circuit_prove::compare`; the Python `compiler/scalar.py` and `composition.py` evaluator is used by the PR matrix, not by the ordinary CLI. Instance identity, effect handling and source mapping therefore have duplicated semantics across the typed and textual paths. The next migration should give one module ownership of those semantics behind a tested boundary rather than reorganizing crates wholesale.
- The fresh metadata matrix PID `72893` remains active. Next verify its completion and replay before starting another driver-changing experiment.

## 2026-12-27 21:02 UTC · Active · Symbolic sharing experiment verified

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. The independent recommendation was implemented as `crates/prove/src/sharing.rs::shared_equivalent_calls_match_exhaustive`: two exact-`inc` calls versus one shared call, all 256 `u8` inputs, the overflow at 255, SMT replay, and a changed-result negative control with a concrete witness. The first run without Z3 on PATH failed the required-solver assertion; `.tools/bin/z3` is the available executable and the rerun with `CIRCUIT_Z3` passed.
- The focused test, all non-ignored `circuit-prove` tests with `CIRCUIT_REQUIRE_Z3=1`, and both ignored proof tests (including the 86-second exhaustive differential matrix) pass. The 19 compiler tests, 8 measurement tests, 7 native tests, full workspace tests, root and driver clippy, both formatting checks, `git diff --check` and strict payout verification also pass. Compiler and research README files now document the metadata envelope, external effects and `--shared-cache`.
- The fresh metadata matrix PID `72893` is still running; its archive and log are preserved. Next verify its completion and shared-cache replay, then update the roadmap with measured results rather than claiming the matrix step complete prematurely.

## 2026-12-27 20:56 UTC · Active · Fresh metadata matrix started

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. The new fixed-driver matrix is running in `.tools/caller-matrix-metadata-20261227` as background PID `72893`, shell `sh_2b94a41a7001Gsowq3QEFKLnB9`, with `timeout 1200`; log `.tools/caller-matrix-metadata-20261227.log`.
- The driver metadata envelope and explicit external effects are implemented, and 19 compiler tests plus 8 measurement tests pass. The matrix will provide the first end-to-end test of opt-in shared proof reuse; no tracked baseline or earlier archive is changed. Next verify completion, run replay with `--shared-cache`, compare verdicts and cache hits, then continue with the independent symbolic-vs-exhaustive experiment.

## 2026-12-27 20:55 UTC · Active · Driver metadata and external effects implemented

- Branch `main`, starting commit `5650fea`; all earlier changes remain local and uncommitted. The eight-hour window started at 16:22 UTC and ends at 00:22:37 UTC on 2026-12-28; UTC is about 20:55, so work continues.
- `compiler/src/main.rs` now writes one validated `circuit-environment-*.json` envelope per compilation with schema, crate, Cargo features, language features, full cfg, target, rustc, executable fingerprint and tracked-option fingerprint. External rows now carry body, input/result, calls, drops and explicit effects. `compiler/composition.py` loads envelopes only when shared caching is requested, requires metadata for every local crate, and disables reuse for missing metadata or external effects.
- Compiled acceptance coverage verifies a pure `u8::abs_diff` external summary across clean and warm contexts, missing-envelope fail-closed behavior and an unavailable external body. The driver rebuild and all 19 compiler tests pass. Next run measurement, native, workspace, clippy and formatting checks, then use the envelope in an opt-in matrix replay if the checks remain clean. Preserve all archives and the tracked baseline.

## 2026-12-27 20:43 UTC · Active · Synthetic cross-build proof reuse

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. This step changed `compiler/composition.py`, `compiler/test_scalar.py`, `compiler/README.md` and `docs/ROADMAP.md`, preserving the earlier driver and matrix work.
- Added an opt-in shared cache for supported local normal-return summaries. A shared key includes an explicit environment with features, cfg, target, rustc and driver plus a recursive fingerprint of exported programs and local callees. Missing metadata, external bodies, drops, async results, missing or indirect dependencies and unsupported programs disable shared reuse. Panics and failed executions are not stored; the existing per-build `reused` behavior remains unchanged.
- The compiled acceptance test covers clean and warm runs, direct and nested dependency changes with witnesses, feature/cfg/target/toolchain/driver changes and missing metadata. All 19 scalar tests, 8 measurement tests, 7 native tests, the full workspace suite, clippy, formatting, `git diff --check` and strict payout verification pass.
- The roadmap now records the remaining complete metadata envelope and explicit external-effect work. No commit or push was authorized. Next continue with that integration or the next guarded semantic extension while preserving all archives and local edits.
- Scheduled a one-time resume for `2026-12-28 00:22 UTC` in this session as OpenChamber task `58db197e-cd4c-4449-83b7-d5f5a9bb5612`; the continuation window had not ended when this checkpoint was written.

## 2026-12-27 20:37 UTC · Active · Proof-reuse review launched

- Branch `main`, starting commit `5650fea`; all prior changes remain local and uncommitted. The final concrete-generic replay and all verification checks are complete. This step made no source or documentation changes beyond this checkpoint.
- Started read-only subagent `ses_d46cab9e5ffe43OqeIYqx3DSu9` to assess the smallest useful cross-build proof-reuse acceptance experiment, including dependency changes, build flags, target/toolchain checks and an adversarial nested-helper change. It is reviewing `compiler/composition.py`, `compiler/test_scalar.py` and `research/compiler/README.md` without inspecting matrix archives.
- Next: incorporate the recommendation, then implement only a narrow, tested reuse experiment if the evidence supports it. Preserve all generated archives and local edits.

## 2026-12-27 20:33 UTC · Active · Final verification and roadmap status

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. Final verification passes with the concrete-generic driver: 18 scalar tests, 8 measurement tests, 7 native tests, full workspace tests, clippy, both formatting checks, `git diff --check` and strict payout verification.
- `docs/ROADMAP.md` now records the final concrete-generic replay, its 110-build coverage and remaining blockers. `research/compiler/README.md` preserves the token, record and concrete-generic replay scopes; `research/compiler/composition.json` is unchanged. No commit or push was authorized.
- The eight-hour continuation window is still active. Remaining work is the next guarded semantic extension or proof-reuse task; all generated archives and local edits must be preserved.

## 2026-12-27 20:31 UTC · Active · Concrete generic replay result

- Branch `main`, starting commit `5650fea`; changes remain local and uncommitted. `.tools/caller-matrix-generic-records-20261227` completed with 110 accepted builds and `complete: true`; target caches were removed. `.tools/caller-matrix-generic-records-replay.json`, `.details.json` and `.tools/caller-ranked-generic-records.json` preserve the final replay and ranking.
- Final totals remain 6 equal, 2 different and 2,460 unknown, with `scalar` 18, `supported_caller` 5, `composed` 2 and imports 1000/89. Relative to the preceding record replay, only `Flash::new_inner` gains the `supported_caller` metric; it remains unknown because `flash::Config` inputs and `Flash<'_, M>` returns are unsupported. No new equal/different verdict was added by concrete generic records. All 33 tracked `composition.json` result rows still match; `byte_to_bcd2(10)` and H563 blockers are unchanged.
- The 18 scalar tests, 8 measurement tests, 7 native tests, workspace tests, clippy and formatting pass. Next run final verification and record the completed experiment state.

## 2026-12-27 20:12 UTC · Active · Concrete generic record extension

- Branch `main`, starting commit `5650fea`; changes remain local and uncommitted. The atomic probe showed that simply allowing concrete generic arguments is useful only with the layout guard, not as a blanket atomic model. The record guard now accepts monomorphic structs with concrete generic arguments after lifetime erasure and a no-niche layout check; unresolved parameterized types remain unsupported. Aggregate lowering instantiates the actual generic arguments, so concrete generic record construction is covered too. Non-ZST `Peri<'static, Byte>` is consequently supported as a record, while generic `Peri<'_, T>` and uninhabited records remain unsupported.
- Updated acceptance fixtures for concrete generic records, aggregates and the non-ZST record case; all 18 scalar tests pass. Start a new fixed-driver matrix in `.tools/caller-matrix-generic-records-20261227` as background PID `86307`, shell `sh_2b922853b00155cTxkGwsQQvvN`, with `timeout 1200`; preserve the earlier record archive and baseline. Native, workspace, clippy and measurement checks pass during the run.

## 2026-12-27 20:10 UTC · Active · Atomic extension probe rejected

- Branch `main`, starting commit `5650fea`; changes remain local and uncommitted. The next ranked external class is `&Atomic<bool>`/`&Atomic<u32>`, but the ranked failures are external atomic bodies with input-shape or return-shape failures and no modeled atomic effects. A temporary relaxation allowing concrete generic record arguments still left atomic inputs unsupported; the probe also required `AtomicBool`/`AtomicU32` aliases to avoid ambiguity.
- Decision: keep the verified monomorphic, no-generic-argument record guard rather than broadening it without evidence. Restored the exact record driver used by `.tools/caller-matrix-records-20261227`; all 18 scalar tests pass again. Atomic shapes remain an explicit future blocker, not a new verdict.

## 2026-12-27 20:09 UTC · Active · Roadmap updated after verified extensions

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. Final checks pass: 18 scalar tests, 8 measurement tests, 7 native tests with the fixed driver, full workspace tests, clippy, formatting, `git diff --check` and strict payout verification.
- `docs/ROADMAP.md` now marks the caller-diagnostics experiment complete, records the final replay scope and remaining blockers, and moves the next priority to guarded real-call extensions. `research/compiler/README.md` documents both local token and record replays without changing the tracked baseline. No push or commit was authorized.
- Remaining work is the next semantic extension or proof-reuse task after the UTC window; preserve all generated archives and local changes.

## 2026-12-27 20:07 UTC · Active · Record matrix replay result

- Branch `main`, starting commit `5650fea`; changes remain local and uncommitted. `.tools/caller-matrix-records-20261227` completed with 110 accepted builds and `complete: true`; generated target caches were removed. `.tools/caller-matrix-records-replay.json` and `.details.json` preserve the replay, and `.tools/caller-ranked-records.json` preserves the final ranking.
- Final totals are 6 equal, 2 different and 2,460 unknown, with `scalar` 18, `supported_caller` 4, `composed` 2 and imports 1000/89. Compared with the token replay, `RDesInfo::valid` changes from unknown to different in STM32F407 with witness `[[0, 0]]`, left `1`, right `0`; a native Rust executable confirmed `base(0) == true` and `head(0) == false`. `msirange_to_hertz` remains unknown with `different types`; `reload_value` remains unknown with type substitutions and panic evidence. All 33 tracked `composition.json` result rows still match, and the `byte_to_bcd2(10)` witnesses and H563 `wait::block_for_ns` blocker remain unchanged.
- The record acceptance suite has 18 passing scalar tests; measurement, native, workspace, clippy and formatting checks pass. Next run final verification and update the roadmap with the remaining blockers.

## 2026-12-27 19:48 UTC · Active · Scalar record extension

- Branch `main`, starting commit `5650fea`; changes remain local and uncommitted. After the token replay, the next investigation covered `&str` and then the larger simple-record class. `&str` remains a poor first extension because its ranked failures are external `fmt::Arguments` bodies with reference-containing results and no finite string domain. `compiler/src/scalar.rs` now instead supports monomorphic, destructor-free struct records with no generic arguments, a successful rustc layout without a niche, and recursively supported fields. `compiler/scalar.py` represents records as field lists with a product domain; generic records remain unsupported and large domains retain the existing timeout behavior.
- Added compiled tests for record inputs, aggregates, field reads, shared references, distinct record identities and generic rejection; all 18 scalar tests pass. A native Rust executable confirmed `Byte`/`Hertz` layouts and field behavior. The measurement suite, 7 native tests, full workspace tests and clippy also pass. Start a fresh fixed-driver matrix in `.tools/caller-matrix-records-20261227` as background PID `9662`, shell `sh_2b90c236e001a1cki8ov2vABTH`, with `timeout 1200`; preserve the token archive and tracked baseline.

## 2026-12-27 19:45 UTC · Active · Final checks and next ranked class

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. Final verification passes: 17 scalar tests, 8 measurement tests, 7 native tests with the fixed driver, the full workspace suite, clippy, both formatting checks, `git diff --check` and strict payout verification with `CIRCUIT_RUSTC`.
- The final token replay and ranking are preserved. The next ranked actionable class is `argument 0: &str` (183 records across 49 callers), after the still-unsupported generic `Peri<'_, T>` class (740 records across 194 callers). Investigate whether a bounded or otherwise explicit string domain can be sound without changing the tracked baseline.

## 2026-12-27 19:44 UTC · Active · Token matrix replay result

- Branch `main`, starting commit `5650fea`; changes remain local and uncommitted. `.tools/caller-matrix-tokens-20261227` completed with 110 accepted builds and `complete: true`; generated target caches were removed. `.tools/caller-matrix-tokens-replay.json` preserves the first replay, and `.tools/caller-matrix-tokens-return-replay.json` plus `.details.json` preserve the final replay after fixing singleton token returns in `compiler/scalar.py`.
- The final replay has 6 equal, 1 different and 2,461 unknown results, `scalar` 15 and `supported_caller` 3; imports are 968/89. Compared with the lifetime replay, only `Metadata::new` changes status (unknown to equal in the single paired embassy-executor default configuration), while `State::new` gains equal evidence in three configurations but remains unknown due H563/U575 return-shape blockers. `VrefInt::calibrated_value` remains unknown because `stm32_metapac::vrefintcal::Vrefintcal::data` is unavailable. All 33 tracked `composition.json` result rows still match; the tracked baseline was not edited. The `byte_to_bcd2(10)` witnesses and H563 `wait::block_for_ns` blocker remain unchanged.
- Added direct token-return acceptance fixtures; all 17 scalar tests pass after the fix. Native Rust checks confirmed zero-sized singleton `Metadata`/`State` returns and the earlier Peri layouts. `.tools/caller-ranked-tokens.json` preserves the final diagnostic ranking. Next run final regression checks and record the remaining blockers.

## 2026-12-27 19:23 UTC · Active · Fresh token matrix

- Branch `main`, starting commit `5650fea`; changes remain local and uncommitted. External discovery now uses the same substitution, MIR availability, intrinsic and resolved-item checks as call lowering through `supported_call`, addressing the independent review's parity caveat. All 17 scalar tests, 8 measurement tests, 7 native tests, the full workspace suite, clippy and formatting pass after rustfmt.
- Start a new absolute `CIRCUIT_LAB="$PWD/.tools/caller-matrix-tokens-20261227"` with one fixed driver and `timeout 1200`; background PID `39776`, shell `sh_2b8f4e1c3001LCUlZBbufa8Vu2`. Preserve all prior archives and `research/compiler/composition.json`; next verify 110 builds, generate a replay and compare verdicts/diagnostics with the lifetime baseline.

## 2026-12-27 19:21 UTC · Active · Guarded token shape implemented

- Branch `main`, starting commit `5650fea`; changes remain local and uncommitted. `compiler/src/scalar.rs` now recognizes only destructor-free struct tokens with recursively inhabited fields, checks zero-sized layouts for monomorphic types, handles `PhantomData<T>` structurally and preserves crate/ADT/type-argument identity after lifetime erasure. `compiler/scalar.py` gives tokens a one-value domain and tagged identities. Generic `Peri<'_, T>`, non-ZST `Peri<'static, Byte>` and uninhabited `WithVoid` remain unsupported; concrete ZST `Peri` and generic `Marker<T>` are supported.
- Added compiled acceptance coverage for singleton evaluation, lifetime erasure, distinct type arguments and negative cases. All 17 scalar/composition tests pass. A native Rust executable confirmed `Marker<Pin>` and `Peri<'static, Pin>` are zero-sized, `Peri<'static, Byte>` is one byte, and the token/non-ZST functions return the expected values. The first native probe needed an explicit `Pin` type annotation.
- Next align external discovery with call instance validation, run the remaining regression checks and replay a fresh fixed-driver matrix.

## 2026-12-27 19:18 UTC · Active · Guarded token design review

- Branch `main`, starting commit `5650fea`; changes remain local and uncommitted. The independent Peri review recommends a guarded, tagged singleton-ZST/token shape rather than blanket support for `Peri<'_, T>`. Upstream `Peri` contains `inner: T` plus `PhantomData<&'a mut T>`, and `PeripheralType` does not guarantee `T` is ZST; generic layout queries fail closed.
- Decision: preserve ADT and type-argument identity while erasing lifetimes, require a provably inhabited destructor-free singleton/ZST shape, and leave generic/non-ZST/uninhabited inputs unsupported. Token aggregate and field-projection lowering remain separate work.
- Next probe rustc layout behavior for generic `PhantomData` markers and concrete `Peri`, then implement the smallest evaluator and driver changes with native acceptance fixtures.

## 2026-12-27 19:15 UTC · Active · Native reader compatibility fixed

- Branch `main`, starting commit `5650fea`; changes remain local and uncommitted. `crates/mir/src/lib.rs` now skips rows marked `external` before deserializing local `Definition` records. This fixes the four native failures caused by missing local source fields without changing driver output or matrix archives.
- Verified all 7 native tests with `CIRCUIT_RUSTC`, the full workspace suite, clippy, both formatting checks and `git diff --check`. Strict payout verification remains proved. The independent Peri design review is still pending; next incorporate its recommendation and implement only a sound narrow extension.

## 2026-12-27 19:13 UTC · Active · Native reader exposed external rows

- Branch `main`, starting commit `5650fea`; changes remain local and uncommitted. Workspace tests, clippy and both formatting checks pass, and strict payout verification is proved. The native suite with `CIRCUIT_RUSTC` has four failures: the Rust MIR reader tries to deserialize external dependency records as local `Definition` values and reports missing `file` (or EOF). This is a compatibility failure in `crates/mir/src/lib.rs`, not a native behavior result.
- Next skip external records when reading local source definitions, add/retain regression coverage, and rerun the native suite before the Peri extension.

## 2026-12-27 19:10 UTC · Active · Regression verification and semantic review

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. The lifetime matrix and replays are preserved. The latest driver and measurement suites pass: 16 scalar/composition tests and 8 measurement tests; `git diff --check` is clean. An independent read-only review of the Peri token extension is running as subagent `ses_d47195e4fffeIY1VBa9a3InaFJ`.
- Next run the workspace checks without rebuilding the driver, then incorporate the review before choosing the narrow semantic extension.

## 2026-12-27 19:06 UTC · Active · Lifetime replay and review acceptance

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. `.tools/caller-matrix-lifetimes-20261227` completed with 110 accepted builds and `complete: true`; `.tools/caller-matrix-lifetimes-replay.json` and `.tools/caller-matrix-lifetimes-replay.details.json` are preserved. After diagnostic-order normalization, all 2,468 row statuses, metrics, configurations, dependencies and evidence match the reviewed replay; only diagnostics changed in 59 rows. Equal/different/unknown totals, the `byte_to_bcd2(10)` witnesses and the H563 `wait::block_for_ns` blocker remain unchanged. Imports remain 960/89.
- The independent review found no blocking lifetime-only correctness issue. It noted that initial external discovery can enqueue a definition that later fails instance resolution, affecting exported diagnostics rather than supported execution. Added the requested acceptance checks: exact lifetime-only call arguments, isolated cross-crate type/const/mixed-substitution failures, no imported external bodies and unknown callers. All 16 scalar tests pass.
- `.tools/caller-ranked-lifetimes.json` preserves the new ranking. Lifetime-only calls did not produce a new full-matrix verdict; the next candidate remains the largest actionable `Peri` input class, subject to a sound finite-domain design.
- Next implement and natively verify a narrow token or struct extension, then rerun the regression suites and a fresh fixed-driver matrix if the driver changes.

## 2026-12-27 18:54 UTC · Active · Next ranked class investigated

- Branch `main`, starting commit `5650fea`; the lifetime-only matrix remains running as PID `53177`. The reviewed ranking still identifies `Peri<'_, T>` as the largest actionable exact input operation after missing definitions. A corrected temporary fixture with a `Copy` peripheral marker compiles under the current driver and reports `input shape`; a native executable confirms that the analogous `Peri` token has size zero and alignment one.
- Decision: keep this as the next candidate only after the lifetime replay is complete; do not rebuild the driver during the active matrix. The first fixture attempt needed `Copy` on the marker and edition 2024 for the native executable; the corrected checks pass.
- Next inspect the lifetime matrix completion and replay, then implement or explicitly reject the token extension with native acceptance checks.

## 2026-12-27 18:47 UTC · Active · Lifetime substitutions verified

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. Lifetime-only substitutions are now accepted by scalar lowering and external-body discovery; type and const substitutions still produce distinct call diagnostics.
- Verified 15 driver tests, including local and cross-crate lifetime-only calls, 8 measurement tests and 4 PR-reader tests. The local caller compares equal to identity on all 256 inputs, and a native Rust executable passed the same 256 checks. Full workspace tests, clippy, formatting and `git diff --check` pass.
- The fresh matrix is running as background PID `53177` with `CIRCUIT_LAB="$PWD/.tools/caller-matrix-lifetimes-20261227"` and shell `timeout 1200`. Strict payout verification also passes with all required nodes proved and no uncovered nodes. Preserve the reviewed archive, replay and tracked baseline; do not rebuild the driver during the run.
- Next wait for the completion notification, verify all 110 builds, then generate and compare a fresh replay.

## 2026-12-27 18:45 UTC · Active · Lifetime-only substitutions

- Branch `main`, starting commit `5650fea`; the continuation window remains active. The reviewed ranking and a compiled fixture show a narrow next extension: a helper with only lifetime substitutions already has a supported program, while its caller is rejected only at the call boundary.
- Decision: allow lifetime-only substitutions in scalar lowering and external-body discovery, while retaining diagnostics for type and const substitutions. This keeps value semantics separate from lifetime erasure and avoids treating generic type instantiations as identical.
- Next update `compiler/src/scalar.rs`, `compiler/src/main.rs`, `compiler/test_scalar.py` and `compiler/README.md`; verify the caller against identity on all 256 inputs and run the regression suites.

## 2026-12-27 18:44 UTC · Active · Reviewed matrix replay

- Branch `main`, starting commit `5650fea`; the eight-hour window remains active. `.tools/caller-matrix-reviewed-20261227` is complete with 110 accepted builds and no missing/incomplete/extra outputs. `.tools/caller-matrix-reviewed-replay.json` and `.tools/caller-matrix-reviewed-replay.details.json` were generated with the reviewed driver.
- All 33 tracked baseline result rows match `research/compiler/composition.json` in status, metrics, configs, dependencies and evidence; `builds` and `other_prs` also match. Equal/different/unknown totals and the `byte_to_bcd2(10)` witness and H563 missing-`wait::block_for_ns` blocker are preserved. The scalar metric rises from 12 to 13 because `ChipId::eq` now reaches comparison but stays unknown with `different types` after head adds `C43455`; the tracked baseline was not changed.
- `imports` is 960/89 versus the historical 894/89 because the fresh raw archive selects more supported external dependency bodies; this is an explicit artifact-selection caveat, not a new verdict. `.tools/caller-ranked-reviewed.json` contains the new ranking. Input shape remains largest at 5,401 records across 1,420 callers; `Peri<'_, T>` remains the leading exact operation with 740 records across 194 callers.
- Next choose the next narrow semantic extension from that ranking, test it on compiled/native fixtures, and keep the final diff and all prior archives local and uncommitted.

## 2026-12-27 18:25 UTC · Active · Review fixes verified

- Branch `main`, starting commit `5650fea`; all changes remain local and uncommitted. Shared references now use recursive `reference` wrappers, so `&Mode` and `&&Mode` no longer compare as the same type. Reference returns and reference-containing call destinations are rejected because alias provenance is not modeled; mutable reference destinations also fail at `return destination`.
- Verified 14 driver tests, 8 measurement tests, 4 PR-reader tests, the full workspace suite, clippy, formatting, `git diff --check` and strict payout verification. The native alias fixture reports `ptr::eq == false`; both reference-return programs now have `return shape` diagnostics, and the caller has a `return destination` diagnostic.
- The fresh matrix is running as background PID `85113` with `CIRCUIT_LAB="$PWD/.tools/caller-matrix-reviewed-20261227"` and shell `timeout 1200`. Do not rebuild the driver during the run; preserve all prior archives and `research/compiler/composition.json`.
- Next wait for the completion notification, verify all 110 builds, then write a fresh replay and compare verdicts and diagnostics with the preserved baselines.

## 2026-12-27 18:22 UTC · Active · Reference review findings

- Branch `main`, starting commit `5650fea`; the continuation window remains active. The read-only review completed without editing files or the matrix. It found nested enum references losing type depth, value-only reference returns without alias provenance, and mutable reference call destinations exported as supported.
- Verified the nested enum fixture: `&Mode` and `&&Mode` both exported the same legacy shape and compared equal. An ignored call returning `&'static mut u8` also exported a caller program while the callee had a return-shape diagnostic.
- Decision: use uniform recursive `reference` wrappers for shared references and reject reference returns, including call destinations, rather than claiming alias-safe equality. Keep mutable references unsupported and leave the tracked matrix baseline unchanged.
- Next update `compiler/src/scalar.rs`, `compiler/scalar.py` if needed, `compiler/test_scalar.py` and `compiler/README.md`; run the compiled fixtures and all regression checks. A follow-up review request is retrieving the exact alias fixture.

## 2026-12-27 18:15 UTC · Active · Final regression checks

- Branch `main`, starting commit `5650fea`; the continuation window remains active until `2026-12-28 00:22:37 UTC`. Current uncommitted paths are `compiler/README.md`, `compiler/scalar.py`, `compiler/src/main.rs`, `compiler/src/scalar.rs`, `compiler/test_scalar.py`, `docs/JOURNAL.md`, `research/compiler/README.md`, `research/compiler/compiler_measure.py` and `research/compiler/test_compiler_measure.py`.
- Verified 12 driver tests, 8 measurement tests, the full workspace test suite including native tests, Rust formatting and `git diff --check`. The fresh returns matrix remains complete with 110 builds; `.tools/caller-matrix-returns-replay.json` and `.tools/caller-matrix-returns-replay.details.json` preserve the semantically identical replay and required regressions.
- Pending: an independent read-only review of the shared-reference implementation is running in subagent `ses_d474db6c7ffeHHZjmqQJ0mX1KM`. No commit or push has been made.
- Next: wait for that review, address any findings, then choose the next semantic extension only after verifying the final diff. Resume with the report paths above and `docs/JOURNAL.md`.

## 2026-12-27 18:10 UTC · Active · Returns replay verified

- UTC 18:10; the continuation window remains active. `.tools/caller-matrix-returns-20261227` is complete with 110 builds. `.tools/caller-matrix-returns-replay.json` preserves all verdict totals and required regressions. After normalizing diagnostic ordering, the report is semantically identical to `.tools/caller-matrix-references-replay.json`; shared reference returns did not produce a new full-matrix verdict.
- The raw details differ only in diagnostic ordering from external traversal. Driver tests pass 12, measurement tests pass 8, clippy/formatting and strict payout verification pass. All changes remain local and uncommitted.
- Next inspect the next ranked lowering class and perform an independent read-only review of the current reference implementation before deciding whether to extend it further.

## 2026-12-27 18:09 UTC · Active · Returns matrix complete

- UTC 18:09; the continuation window remains active. `.tools/caller-matrix-returns-20261227` has 110 accepted builds and `complete: true`, with no missing, incomplete or extra outputs. The reference-return driver was not rebuilt during this run.
- Next run `CIRCUIT_LAB="$PWD/.tools/caller-matrix-returns-20261227" python3 -B research/compiler/compiler_measure.py --matrix-host aarch64-apple-darwin --out "$PWD/.tools/caller-matrix-returns-replay.json"`, then compare statuses, evidence and diagnostics with the previous reference replay and tracked baseline.

## 2026-12-27 17:52 UTC · Active · Reference-return matrix

- UTC 17:52; the continuation window remains active. Shared reference returns are now supported by the driver and Python evaluator. Driver tests pass 12, measurement tests pass 8, clippy/formatting pass, and native identity/caller checks pass all 256 inputs.
- The fresh matrix is running as background PID 10092 with `CIRCUIT_LAB="$PWD/.tools/caller-matrix-returns-20261227"` and shell `timeout 1200`; the driver will not be rebuilt during this run. `python3 -B scripts/test_review_pr.py` passes 4 tests, and strict payout verification reports all required nodes proved with no uncovered nodes.
- Next wait for the matrix notification, verify completeness, and measure any new end-to-end verdicts while preserving prior archives and the tracked baseline.

## 2026-12-27 17:51 UTC · Active · Reference return extension

- UTC 17:51:27; the continuation window remains active. The reference matrix found no new full-matrix verdict, so the next smallest ranked extension is shared reference returns. The existing transparent shared-read representation and Python `output` support make this a narrow change; mutable references remain unsupported.
- Next remove the shared-reference return rejection, add identity/caller fixtures with native checks, and only then decide whether another full matrix rebuild is justified.

## 2026-12-27 17:51 UTC · Active · Reference replay result

- UTC 17:51; the continuation window remains active. `.tools/caller-matrix-references-20261227` is complete with 110 builds. The replay in `.tools/caller-matrix-references-replay.json` preserves the equal/different/unknown totals and required `byte_to_bcd2(10)` and H563 regressions. Only `ChipId::eq` changed metrics/evidence: shared references now produce programs, but comparison remains unknown with `different types` because head adds enum variant `C43455`.
- `.tools/caller-ranked-references.json` records the new ranking. Input-shape records decreased from 5,403 to 5,401 and unique callers from 1,421 to 1,420; no full-matrix verdict became equal or different. Imports increased to 960/89 because the extension supports more external bodies.
- The fixture-level caller/identity equality on all 256 inputs is the new end-to-end evidence; the matrix blocker is explicitly the changed `ChipId` variant set. All changes remain local and uncommitted. Next perform final regression checks and continue with the next semantic extension or another independent verification.

## 2026-12-27 17:50 UTC · Active · Reference matrix complete

- UTC 17:50; the continuation window remains active. `.tools/caller-matrix-references-20261227` has 110 accepted builds and `complete: true`, with no missing, incomplete or extra outputs. The shared-reference driver was not rebuilt during this run.
- Next run `CIRCUIT_LAB="$PWD/.tools/caller-matrix-references-20261227" python3 -B research/compiler/compiler_measure.py --matrix-host aarch64-apple-darwin --out "$PWD/.tools/caller-matrix-references-replay.json"`, then compare verdicts and diagnostics with `.tools/caller-matrix-final-replay.json` and the tracked baseline.

## 2026-12-27 17:33 UTC · Active · Reference matrix running

- UTC 17:33; the continuation window remains active. The fresh matrix for the shared-reference driver is running as background PID 43131 with `CIRCUIT_LAB="$PWD/.tools/caller-matrix-references-20261227"` and shell `timeout 1200`. The driver will not be rebuilt during this run.
- `cargo test --locked --workspace --no-fail-fast` passes, including all 7 native tests; driver tests pass 11 and measurement tests pass 8. Reference returns remain explicitly unsupported and covered by the driver suite.
- Next wait for the matrix notification, verify completeness, run the measurement to a fresh report, and compare any new verdict with the preserved diagnostics baseline.

## 2026-12-27 17:31 UTC · Active · Shared references verified

- UTC 17:31; the continuation window remains active. Added shared primitive reference shapes, shared dereference lowering and transparent shared-read evaluation in `compiler/src/scalar.rs` and `compiler/scalar.py`. Mutable references and reference returns remain unsupported; the exact unsupported fixtures still pass.
- Driver tests pass 11 and measurement tests pass 8. Rust formatting, clippy and `git diff --check` pass. The compiled caller `call(x: u8) -> u8 { helper(&x) }` compares equal to identity on all 256 inputs; a native Rust executable also passed all 256 checks.
- The previous final matrix archive predates this extension and is retained only as the diagnostics baseline. Next rebuild a fresh matrix with the new driver, then measure whether this extension produces a new end-to-end verdict without changing the tracked baseline.

## 2026-12-27 17:29 UTC · Active · Shared-reference extension

- UTC 17:29; the continuation window remains active. The final ranked report identifies input shape as the largest lowering class. Starting the roadmap's smallest semantic extension: shared references to already supported values, evaluated as transparent shared reads. Mutable references and reference return values remain unsupported.
- Planned paths are `compiler/src/scalar.rs`, `compiler/scalar.py` and `compiler/test_scalar.py`; the final matrix archive and tracked baseline will not be rebuilt or changed during this edit. Next implement lowering/evaluation, then test the `call(x: u8) -> u8 { helper(&x) }` fixture against identity on all 256 inputs.

## 2026-12-27 17:28 UTC · Active · Final matrix breakdown

- UTC 17:28; the eight-hour window remains active. The clean one-driver matrix `.tools/caller-matrix-final2-20261227` and final replay `.tools/caller-matrix-final-replay.json` are complete: 110 builds, no missing/incomplete/extra outputs. `builds`, `total`, `other_prs`, `prs` and every baseline row's status/metrics/configs/dependencies/evidence match `research/compiler/composition.json`.
- Required regressions are preserved: `byte_to_bcd2(10)` remains different with witness `[10]`, and H563 `wait_for_out_packet_memory` remains unknown because `wait::block_for_ns` is absent. `imports` is 902/89 versus baseline 894/89; the +8 supported external definitions are confined to PRs 2824 and 29146 and reflect the documented different artifact/dependency selection between the initial and composed archives. This remains an explicit comparison caveat, not a changed verdict.
- `.tools/caller-ranked-final.json` contains the ranked breakdown. Missing definitions account for 151,843 side/configuration records; among lowering failures, input shape is largest: 5,403 records across 1,421 unique callers. The leading exact operation is `argument 0: embassy_hal_internal::Peri<'_, T>` with 740 records across 194 callers. A compiled `Peri<'_, T>` fixture verifies the exact input-shape diagnostic; driver tests pass 10.
- Next continue the roadmap's semantic-extension work for the largest actionable class without rebuilding the driver during an active matrix run. All current changes remain uncommitted.

## 2026-12-27 17:25 UTC · Active · Clean matrix complete

- UTC 17:25; the continuation window remains active. `.tools/caller-matrix-final2-20261227` has 110 accepted builds and `complete: true`, with no missing, incomplete or extra outputs. The final driver was not rebuilt during this run.
- Next run `CIRCUIT_LAB="$PWD/.tools/caller-matrix-final2-20261227" python3 -B research/compiler/compiler_measure.py --matrix-host aarch64-apple-darwin --out "$PWD/.tools/caller-matrix-final-replay.json"`, then compare all tracked baseline fields, required regressions and `failure_operations`.

## 2026-12-27 17:06 UTC · Active · Clean matrix timeout

- UTC 17:06; the eight-hour window remains active. The clean one-driver matrix was stopped by the tool's 600-second timeout with exit 143, not by a compiler failure. The partial archive has 68 accepted builds and one incomplete build; no final measurement was run on it.
- Preserved it as `.tools/caller-matrix-final-partial-20261227`, removed only its generated `target-*` caches, and started the retry as background PID 78168 into `.tools/caller-matrix-final2-20261227` with shell `timeout 1200` so the job has a realistic upper bound without the tool's 600-second cutoff.
- Next verify all 110 builds with the unchanged final driver, then run the ranked measurement and baseline comparison.

## 2026-12-27 16:57 UTC · Active · First-location fixture verified

- UTC 16:57; the continuation window remains active. Added a compiled fixture asserting exact first unsupported locations: reference input fails at `input shape` / `argument 0: &u8`, while the caller fails first at `projection` / `destination type &u8`, block 0 statement 0. Driver tests now pass 10; the driver binary was not rebuilt during the clean matrix run.
- The clean matrix remains background PID 42706. Next wait for its completion notification, verify 110 builds, and run the ranked measurement into a fresh output path.

## 2026-12-27 16:56 UTC · Active · Ranked failure operations

- UTC 16:56; the continuation window remains active. Added a descending `failure_operations` report ranking keyed by side, stage and exact operation, while retaining `first_failures` and all existing metrics. Measurement tests pass 8.
- The mixed archive analysis showed missing definitions dominate the raw count, while unsupported input shapes are the largest lowering class; `Peri<'_, T>` is the leading exact operation. A clean one-driver matrix is running in the background as PID 42706 with `CIRCUIT_LAB="$PWD/.tools/caller-matrix-final-20261227"`.
- Next verify the clean matrix, measure it with the ranked report, and select a reproducible fixture for the largest actionable class without rebuilding the driver during that run.

## 2026-12-27 16:55 UTC · Active · Mixed-driver matrix detected

- UTC 16:55:44; the continuation window remains active. The fresh archive's supported external counts differ from the tracked archive in PRs 2824 and 29146. The matrix started before the external-export driver rebuild and later builds used the rebuilt binary, so it is not a one-driver acceptance run despite complete build coverage.
- Preserve `.tools/caller-matrix-20261227` facts and reports, remove only its 30 generated `target-*` caches to free about 7.7 GB, and rebuild into a new absolute `CIRCUIT_LAB` with the final driver. No tracked baseline has been changed.
- Next run `CIRCUIT_LAB="$PWD/.tools/caller-matrix-final-20261227" bash research/compiler/compiler_build.sh` in the background, then measure and compare the clean archive.

## 2026-12-27 16:55 UTC · Active · Fresh replay comparison

- UTC 16:55; the continuation window remains active. The fresh measurement completed with all 110 builds. `total`, `other_prs` and `prs` match the tracked baseline, and the required `byte_to_bcd2(10)` difference remains present. H563 `wait_for_out_packet_memory` remains unknown because `wait::block_for_ns` is absent.
- The first fresh report changed `imports` from 894/89 to 2949/91 because newly exported failed external rows were counted as imported supported bodies. Updated the counter to retain the old supported-body semantics; failed external rows remain in diagnostics. Next rerun the fresh measurement to a new output path and verify imports and all other fields.

## 2026-12-27 16:54 UTC · Active · Fresh matrix complete

- UTC 16:54; the eight-hour window remains active. The fresh matrix at `.tools/caller-matrix-20261227` has 110 accepted builds and `complete: true`, with no missing, incomplete or extra outputs. It occupies about 9 GB; 15 GiB remained free at inspection.
- Next run `CIRCUIT_LAB="$PWD/.tools/caller-matrix-20261227" python3 -B research/compiler/compiler_measure.py --matrix-host aarch64-apple-darwin --out "$PWD/.tools/caller-matrix-replay.json"` with streaming output, then compare coverage, verdicts, resource use and the required regressions without modifying the tracked baseline.

## 2026-12-27 16:51 UTC · Active · Streaming report verified

- UTC 16:51; the continuation window remains active. Replaced the global `details` list and whole-report string serialization with streaming writes to new output paths. The current PR's rows are the only row collection retained in memory.
- `.tools/caller-old-replay-streaming.json` and its details exactly match the preceding review replay as parsed JSON, and all tracked baseline fields still match `research/compiler/composition.json`. Compact output is about 10.5 MB per file. Measurement tests pass 8, driver tests pass 9, Rust formatting, clippy and `git diff --check` pass.
- Changed paths remain local and uncommitted. Next inspect the fresh-matrix background result, run the new archive measurement, and produce the ranked lost-caller breakdown with a reproducible largest-class example.

## 2026-12-27 16:50 UTC · Active · Review fixes verified

- UTC 16:50; the eight-hour window remains active. Fixed unmatched-row diagnostics and external failure export. The measurement suite passes 8 tests and the driver suite passes 9 tests. A compiled cross-crate fixture now shows a supported caller with an unsupported external helper and its `unavailable body` diagnostic.
- A fresh old-archive replay in `.tools/caller-old-replay-review.json` matches `builds`, `imports`, `total`, `other_prs` and `prs` in `research/compiler/composition.json`; the matrix remains complete. The new `first_failures` also includes diagnostics from one-sided rows. Reports remain about 14 MB.
- Changed paths additionally include the two compiler READMEs and the measurement/driver tests. All experiment changes remain uncommitted. Next reduce end-to-end report memory and finish the fresh-matrix acceptance replay.

## 2026-12-27 16:47 UTC · Active · Review findings

- UTC 16:47; the continuation window remains active. The read-only review completed without tracked file changes. It found that unmatched rows can lose lowering diagnostics and that external rows are exported only for supported programs. It also noted that the measurement script still retains and serializes all details in memory.
- Next fix unmatched-row diagnostics and external failure export with fixtures, then reduce end-to-end report memory. The full-matrix retry remains independent and running; no tracked baseline or commit/push has changed.

## 2026-12-27 16:43 UTC · Active · Continuation checkpoint

- On `main` at local commit `5650fea`; the eight-hour window started at 16:22:37 UTC and remains active. The old-archive replay in `.tools/caller-old-replay-final.json` matches every tracked baseline field, and the bounded report/details are about 14 MB. Driver tests pass 8, measurement tests pass 6, clippy and the ordinary workspace tests pass; no push has been made.
- Running in the background: full-matrix retry PID 72313 with `CIRCUIT_LAB="$PWD/.tools/caller-matrix-20261227"`, and read-only diagnostics review subagent `ses_d479f98c9ffewOIu3SKi6n1jP7`. The earlier partial matrix is preserved as `.tools/caller-matrix-partial-20261227`.
- Uncommitted paths: `compiler/README.md`, `compiler/src/main.rs`, `compiler/src/scalar.rs`, `compiler/test_scalar.py`, `research/compiler/README.md`, `research/compiler/compiler_measure.py`, `research/compiler/test_compiler_measure.py`, `docs/JOURNAL.md`.
- Next: wait for the background notifications, inspect matrix completeness and disk usage, then run the bounded measurement against `.tools/caller-matrix-20261227` without changing `research/compiler/composition.json`. Resume measurement with `CIRCUIT_LAB="$PWD/.tools/caller-matrix-20261227" python3 -B research/compiler/compiler_measure.py --matrix-host aarch64-apple-darwin --out "$PWD/.tools/caller-matrix-replay.json"`.

## 2026-12-27 16:40 UTC · Active · Regression checks passed

- UTC 16:40; the eight-hour window is still active. Driver tests pass 8 tests, measurement tests pass 6, and driver clippy passes with the required `CIRCUIT_VERSION`, `CIRCUIT_SYSROOT`, `RUSTC_BOOTSTRAP` and `RUSTFLAGS` environment. `cargo test --locked --workspace --no-fail-fast` passes the ordinary workspace suite; ignored fixture tests remain ignored. `python3 -B scripts/test_review_pr.py` also passes 4 tests.
- The full-matrix retry remains running as PID 72313. Current uncommitted paths are the driver diagnostics, measurement/report code and tests, two compiler READMEs and `docs/JOURNAL.md`.
- Next wait for the background completion notification rather than polling; then inspect matrix completeness and measure the new facts with bounded per-row diagnostics.

## 2026-12-27 16:37 UTC · Active · Bounded diagnostics verified

- UTC 16:37; eight-hour window remains active. Per-row isolation and aggregated definition diagnostics are covered by 6 passing measurement tests. The final old replay matches all tracked baseline fields; `.tools/caller-old-replay-final.json` and its details are about 14 MB. Added the diagnostics schema and report format to `compiler/README.md` and `research/compiler/README.md`.
- A fresh full-matrix retry is running in the background as PID 72313 with `CIRCUIT_LAB="$PWD/.tools/caller-matrix-20261227"`; the earlier partial archive is preserved separately. Do not poll the job while doing independent checks.
- Next wait for the job notification, inspect incomplete builds and disk use, then measure the new facts without changing tracked baselines.

## 2026-12-27 16:36 UTC · Active · Replay verified and matrix disk retry

- UTC 16:36. The fixed old-archive replay completed in `.tools/caller-old-replay-final.json`; builds, imports, totals, PR summaries and verdicts match `research/compiler/composition.json`. Report and details are about 14 MB, and `first_failures` uses normalized before/after sides. Measurement tests pass 5 tests.
- The partial matrix is preserved as `.tools/caller-matrix-partial-20261227` after its disk-full exit. Only target caches created by this experiment will be removed before a fresh retry; tracked baselines and other `.tools` archives are untouched. Current experiment changes remain uncommitted.
- Next preserve the partial logs, free the new target caches, and rebuild with a new absolute `CIRCUIT_LAB` while keeping memory and output size bounded.

## 2026-12-27 16:35 UTC · Active · Memory incident fixed

- UTC 16:35:22; the original eight-hour window started at 16:22:37. Aleksei reported excessive RAM use. The cause was a shared diagnostics list attached to every row: PR 7248 produced 23,605,234 diagnostics and a 23,735,204,088-byte JSON serialization. Grouping diagnostics by row reduced this to 9,914 diagnostics and 10,666,748 bytes; the measurement tests still pass 5 tests.
- The new full matrix background job finished with exit 1 because of `No space left on device`; two earlier old-archive replay attempts exited 137. No background job remains running. Changed paths remain the driver diagnostics, measurement script/tests and journal; no commit or push has been made for this experiment.
- Next run the fixed old-archive replay to a fresh output, inspect disk usage, and retry the matrix only with a bounded output report and enough free space.

## 2026-12-27 16:27 UTC · Active · Matrix rebuild and fixture checks

- In the window started at 16:22:37 UTC, added side/configuration first-failure diagnostics to `research/compiler/compiler_measure.py` and tests in `research/compiler/test_compiler_measure.py`. Driver and measurement suites pass 6 and 5 tests respectively. `GenericArg` required the current `kind()`/`GenericArgKind` API after two compile errors; the final driver builds successfully.
- Changed paths now include `compiler/src/scalar.rs`, `compiler/src/main.rs`, `compiler/test_scalar.py`, `research/compiler/compiler_measure.py`, `research/compiler/test_compiler_measure.py` and `docs/JOURNAL.md`; these changes remain local and uncommitted.
- Next start the full matrix with new absolute `CIRCUIT_LAB="$PWD/.tools/caller-matrix-20261227"`, preserving `research/compiler/composition.json`, while exercising generic, nested, changed-helper and missing-body fixtures.

## 2026-12-27 16:25 UTC · Active · Driver diagnostics implemented

- In the eight-hour window started at 16:22:37 UTC, added `unsupported` diagnostics to local driver rows while preserving `program` and existing fact compatibility. Changed paths: `compiler/src/scalar.rs`, `compiler/src/main.rs`, `compiler/test_scalar.py`, `docs/JOURNAL.md`; changes are not committed yet.
- The first build failed because `into_json` was private to the `scalar` module; making it public fixed the root cause. `python3 -B -m unittest discover -s compiler -v` now passes 6 tests. Fixtures identify input-shape, unavailable-body and generic-substitution failures with MIR block locations.
- Next classify missing definitions, unresolved instances, substitutions, projections, return destinations and side effects in the Python measurement path, then exercise two generic instantiations, a nested cross-crate call, a changed helper and a missing body.

## 2026-12-27 16:22 UTC · Active · Caller diagnostics experiment

- UTC window started at 16:22:37 on 2026-12-27; the eight-hour continuation window ends at 00:22:37 on 2026-12-28. On main from local commit 5650fea (origin/main is 439ec53). The new continuation request follows the completed documentation audit and starts the roadmap's caller diagnostics experiment; no push is authorized by this request.
- Objective: record the first unsupported lowering stage and location, distinguish caller losses by configuration, exercise generic/nested/changed/missing-body examples, rebuild the 16-PR matrix in a new absolute `CIRCUIT_LAB`, and preserve all tracked baselines. Changed paths will be recorded as work proceeds.
- Next run the driver checks and inspect `compiler/src/scalar.rs` plus `compiler/src/main.rs`. Keep unsupported execution open and record each significant result in this journal.

## 2026-12-27 16:18 UTC · Complete · Documentation audit and replay verification

- On main from 439ec53. Completed the existing documentation audit, archive-reader relocation and reproduction examples. Changed paths: `README.md`, `docs/**`, `research/compiler/**`, `research/ripgrep/README.md`, `research/workflow/**` and new `research/design/`; tracked baselines are preserved. Changes are committed locally; no push was made.
- Verified `python3 -B -m unittest discover -s research/compiler -v` (3 tests), `python3 -B -m unittest discover -s compiler -v` (5 tests), `cargo test --test native -- --include-ignored` (7 tests), and strict payouts in `.tools/audit-payouts-current.json` (all proved, none uncovered). A fresh `.tools/composed` replay in `.tools/audit-current.json` matches `research/compiler/composition.json`: 110 complete builds, imports, totals, PR summaries and results agree (5 equal, 1 different, 2462 unknown).
- Verified the native payout over every `u32` input (one difference), formula and benchmark scripts with `.tools/design-venv/bin/python`, and 235 local links/anchors in 21 changed Markdown files. Workflow output-directory safeguards pass; recorded Luna replay preserves all 10 outcomes. Fresh revisit replay matches all 18 cases, while four historical `shifts` counters differ; the tracked report was not changed.
- No pending documentation work. Next task is the [caller diagnostics experiment](ROADMAP.md#completed-experiment--find-where-callers-become-unsupported). Resume with `compiler/README.md#local-checks`, then inspect `compiler/src/scalar.rs` before rebuilding the PR matrix.

## 2026-12-27 14:42 UTC · Complete · Documentation and recovery

- On main from `a1a506e`. Changes in `32bd8bb` and `6536319` introduced the recovery workflow, revised the README and separated working instructions, design topics, archived v5 and research results. The final update adds a setup link and closes this task. No application code changed.
- Checked 50 Markdown files and preserved all 19 v6 example blocks and external references. A fresh reader identified the active task and the next compiler experiment from a GitHub clone of `6536319`. Another correctly explained AI review, manual work and the Rust-only prototype.
- No pending documentation work. On “continue”, start the [caller diagnostics experiment](ROADMAP.md#completed-experiment--find-where-callers-become-unsupported). Run the [driver checks](../compiler/README.md#local-checks) first. Inspect `compiler/src/scalar.rs` for lost failure reasons before rebuilding the PR matrix. The [baseline](../research/compiler/composition.json) is tracked. Local compiler facts are not included in a clone.
