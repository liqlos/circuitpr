# Iced · input window position

## Question

This experiment reproduces the [PR #2793 comment](https://github.com/iced-rs/iced/pull/2793#discussion_r1953473792) about IME requests for selected text. In the [reviewed revision](https://github.com/iced-rs/iced/blob/7979125ed793918dd4a0e5a1ddec8d17bffbd5bf/widget/src/text_input.rs#L1318-L1354), the request is inside the `Index` branch. In the [next commit](https://github.com/iced-rs/iced/commit/f62529747570144eb3e4822dde514d46a65b86ee), it runs for both cursor and selection when the window has focus. The PR was [merged](https://github.com/iced-rs/iced/pull/2793) on February 13, 2025.

## Method and limits

[review.rs](review.rs) and [fixed.rs](fixed.rs) contain the exact branches from those revisions, with common indentation removed. The outer `TextInput::redraw` wrapper was created for the experiment. [main.rs](main.rs) supplies minimal window and cursor states and records IME and redraw requests. The selection index uses the same `min(start, end)` choice as the original `TextInput::input_method`. No full GUI or real window manager runs. Native window placement and behavior are outside this experiment.

## Reproduce

```sh
python3 research/reviews/browser/run.py
python3 research/reviews/browser/run.py --verify-source
```

The first command compiles the local snapshots with rustc in a clean environment and checks [results](results.tsv). The second also checks SHA-256 hashes of the GitHub source files and exact equality of the extracted branches. It uses `gh api` when the cache is absent. Source caches and temporary builds live in `.tools/pr-lab/browser`. `--fetch` refreshes the cache with hash verification. The source license is in [LICENSE](LICENSE).

## Contract and interpretation

For comparison, use `review.rs#TextInput::redraw` and `fixed.rs#TextInput::redraw`. The neutral contract updates IME information for both the cursor and selection when redrawing a focused window. Cursor blinking is scheduled only for a single index. An unfocused window makes no calls.

This directory can be archived with the evaluations, keeping snapshots, results and license.
