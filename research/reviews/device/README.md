# Embassy LCD: selecting divisors

## Question and scope

This example checks STM32 driver logic by computing clock divisors in memory using ordinary Rust. It does not access a device, write registers or build Embassy. Archive the reproducible experiment with the research results after comparison.

## Source

- [PR 7287](https://github.com/embassy-rs/embassy/pull/7287)
- The [line comment](https://github.com/embassy-rs/embassy/pull/7287#discussion_r4318199214) reports that `previous_power_of_two(5)` returns 7 instead of 4.
- [Reviewed revision 2d2e026](https://github.com/embassy-rs/embassy/commit/2d2e026e2fb8f51498b19e7f06ae4f566a4e244e), [fix c88895b](https://github.com/embassy-rs/embassy/commit/c88895b6bb1bedf7294f71fbbc8a7c0238a843f7). The [next commit 294c86b](https://github.com/embassy-rs/embassy/commit/294c86bff7f8b60ab0438933e12b968d70736e5a) adds a project test.
- Both revisions use selector `embassy-stm32/src/lcd.rs#Lcd::new`. The reviewed revision also contains `embassy-stm32/src/lcd.rs#previous_power_of_two`, which was removed in the fix.

The neutral contract selects the smallest achievable integer frame rate at least as large as the target, given an input clock and duty factor. Only frequency selection is checked. The experimental contract applies to the specified range and does not automatically cover every LCD mode.

## Run

With Python 3, `gh` access to GitHub and a recent `rustc`, run `python3 research/reviews/device/run.py` from the root. If needed, it fetches two files through `gh api` and checks SHA-256. Sources are cached in `.tools/pr-lab/device/`. The script extracts the original function and selection loops, wraps them in minimal types and compiles directly with overflow checks. The temporary executable is removed after running. Dependency build scripts do not run.

Independent enumeration considers prescalers 0–15 and divisors 16–30, as in the reviewed loops. The clock is 32768 Hz, target frequencies 20–64 and duty values 1, 2, 3, 4, 8. It compares frequencies because multiple pairs can produce the same result. In this grid, 27 of 225 reviewed results differ from enumeration, and none of the fixed results do.

At target 20 and duty 1, the reviewed version selects prescaler 0 and div 14, producing 1092. The fixed version selects prescaler 6 and div 9, producing 20. The control at target 20 and duty 2 yields prescaler 5, div 9 and 20 in both versions.

Enumeration excludes div code 15 because both revisions use `0..0xF`. Zero, extreme `u32` values and actual hardware constraints and clocks are untested. The dataset does not measure CircuitPR model quality or reviewer detection ability. For blind comparison, provide the same neutral contract and one revision per session, hiding this description, results and PR discussion.

## Perception check

The control checks whether the reviewer falsely reports a defect at target 20 and duty 2. A useful finding on the problem case gives a reproducible input and explains the chosen divisors. Account for the lack of peripheral modeling and the possibility that the model encountered the public PR in training.

## Checking reviewer responses

After the blind series the script separately reproduces seven proposed examples at duty 1. For clock 32768 and target 41, the minimum frequency is 42, while pair (5,9) gives 40. For clock 1000 and target 20 both versions find 20, although the helper is wrong in one iteration. The detector found the mechanism, but its example does not reproduce a changed result.

All four reviewers independently noticed another limitation in the fixed version. Outside the original grid, for example at clock 1048576 and target 1, an invalid prescaler 16 wins and the result is rejected at the end. Enumeration finds frequency 1 at (15,1). This observation concerns positive integer frequencies. Whether such clocks and target 1 are valid on a particular device is unknown. The script prints these examples separately from the original 225 measurements.
