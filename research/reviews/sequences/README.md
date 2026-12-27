# Two examples for review comparison

## Method and scope

The local experiment executes original Rust transitions over families of inputs. [results.json](results.json) contains 42 window cases and 28 argument-parsing cases. From the root, `python3 research/reviews/sequences/run.py` compares results against the record. Use `--write` to update the record intentionally. Rust and the dependencies in Cargo.lock must be available locally. The script runs Cargo with `--offline --locked` and creates intermediate files in `.tools/pr-lab/utils/sequences`.

## Window iterator

[PR #1086](https://github.com/rust-itertools/itertools/pull/1086), [comment](https://github.com/rust-itertools/itertools/pull/1086#discussion_r2809014983), [fix](https://github.com/rust-itertools/itertools/commit/6038583b774d8ee4f88872e7806d2d9b7789f01f). PR base `6c2e8f611d1d75ca4033dae2bc64ade8c1ac05e1`, reviewed revision `8e4550c5192013651a7b1852bccb5ba932ceebf1`. File `src/array_impl.rs`.

Lengths 0…6 and widths 1…6 are tested. Each pair records windows, the declared length before and after the first `next`, and the actual remaining windows. The fix removes `ExactSizeIterator`, so `after` records `size_hint` and the actual length. Before the fix, `len()` can be zero after the first window while another window still exists. The window sequences agree in the tested cases.

Before the fix, the exact file from the revision is compiled. Afterward, the exact `ArrayWindowsInner` and `CircularArrayWindows` definitions are taken from the file to avoid an unrelated `Itertools` extension. The full crate is not built.

## pr arguments

[PR #17705](https://github.com/uutils/coreutils/pull/17705), [comment](https://github.com/uutils/coreutils/pull/17705#discussion_r5008000652), [fix](https://github.com/uutils/coreutils/commit/348f7202b90c7a65d52e9f011061460dea794b2e). PR base `8945e51b71720e03f81c510a4b7620f894092c88`, reviewed revision `3e8225138fa447bc2b4c04a296bfc3f8fccbf27e`. File `src/uu/pr/src/pr.rs`. The PR was open when collected.

The exact `recreate_arguments`, parsing helpers and `NumberingMode` from both revisions run. A reduced `clap::Command` uses the original `uu_app` settings for short `-n`, `-t`, `-T` and `-h`. Other options and localization are absent. Results show rewritten arguments and selected operands. Full program output and filesystem behavior are outside this experiment. The family includes attached widths, flags, separate `-n` and file names, plus cases for `--` and the value of `-h`.

Snapshots in `sources` were fetched through the GitHub API at the pinned revisions. SHA-256 is checked before extraction. Source licenses are included. The main experiment runs local code and dependencies from Cargo.lock. Original project build scripts do not run.

### Actual CLI check

The separate `python3 research/reviews/sequences/check_pr_cli.py` compares `recreate_arguments`, the built `pr` from both revisions and GNU pr. It requires `gh`, Cargo, GNU pr (`gpr` or `--gnu-pr`) and local Cargo dependencies. Use `--online` to allow dependency downloads. The script fetches CLI sources through `gh` into `.tools/pr-lab/utils/pr-cli-check`. Only `uu_pr` is built, with debug information disabled. GitHub shows changes only to `pr.rs` and tests between the pinned SHAs, so both builds use one tree with the corresponding `pr.rs` snapshot. Results include transformed arguments, exit code, stdout and stderr for each CLI.

GNU pr 9.5 and both revisions were tested with files containing distinct text and separate stdin. For `-t -n a`, both revisions retain `["-t", "-n", "a"]`. The CLI treats `a` as a separator and reads stdin. GNU reads file `a` and uses tab. The same happens for `x`. The fixed regex `^[^-]\d*$` accepts single-character names, although contract N requires a normal file name after bare `-n` to be preserved.

For attached `-na file.txt`, all three CLIs use `a` as the separator. For `-n 3`, GNU reads file `3` and both revisions use the separate `3` as width. Contract N does not specify separate numeric widths, so this is an independent difference from GNU. GNU documents `-n[SEP[DIGITS]]` in `--help`.

For `-n=3 -t -n file.txt`, the old version fails on `ile.txt`, the fix reads the file with tab and width 5, and GNU uses separator `=` and width 3. Contract N does not define repeated `-n`. For `-h -n=3 -t file.txt` and `-- -n=3`, the fixed version preserves the whole argument like GNU, while the old version splits it into `-n` and `=3`.

Archive this directory after the experiment with results, source revisions and licenses. Saved snapshots suffice to check recorded results.
