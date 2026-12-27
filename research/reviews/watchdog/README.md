# Embassy STM32 · 125 µs still reaches the special case

## Question and result

[PR #7454](https://github.com/embassy-rs/embassy/pull/7454) replaces subtraction of one with `saturating_sub(1)`. If the tick count is zero, the old function panics with overflow checks enabled and returns 65 535 with them disabled. The new function returns zero in both modes. Results agree for all other `u16` inputs. This claim concerns the final subtraction for the same intermediate value.

## Can execution reach zero?

The [divisor in new](https://github.com/embassy-rs/embassy/blob/42fdd49275af36d98e11281142fa24faf17a6e3f/embassy-stm32/src/wdg/mod.rs#L37-L53) is selected from powers of two from 4 to 256. For small timeouts it is four. The [configured frequency](https://github.com/embassy-rs/embassy/blob/42fdd49275af36d98e11281142fa24faf17a6e3f/embassy-stm32/src/rcc/mod.rs) depends on the board model.

| Nominal LSI | First nonzero result before subtraction | Difference between versions | Last tested timeout |
|---|---:|---:|---:|
| 32 kHz | 128 µs | 0…127 µs | 32 768 000 µs |
| 40 kHz, F0/F1/F3 | 100 µs | 0…99 µs | 26 256 410 µs |

At 32 kHz the formula gives a tick of 125 µs. The code first computes integer `125 / 4 = 31`, then `31 × 32000 / 1000000 = 0`. Starting at 128 µs, the first division gives 32 and the tick count reaches one. The PR test value 125 distinguishes the versions only at 32 kHz.

## Reproduce

Run `python3 -B research/reviews/watchdog/replay.py` from the root. It fetches both source files through `gh`, checks their hashes before compilation, extracts the original `MAX_RL`, `get_timeout_us` and `reload_value`, and builds the [probe](probe.rs) twice with `-C overflow-checks=yes` and `no`. The harness explicitly supplies `LSI_FREQ.0` and divisor selection. Each mode enumerates all 65 536 intermediate `u16` values and all 59 024 412 frequency and integer timeout pairs in microseconds for which a divisor is found. Functions run on the host with panic capture. Other frequencies, values outside this range and the microcontroller are untested. These data do not establish the 12-bit register write or actual restart period.

The [table](observations.json) is attached through `--observations` using two SHAs. This lets readers distinguish automatically extracted information from experimental observations. Keep this directory to reproduce the example, or archive it if the example is removed from the gallery.
