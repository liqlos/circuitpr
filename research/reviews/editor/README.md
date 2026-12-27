# Ruff · magic cell detection

## Question and source

[PR #32041](https://github.com/astral-sh/ruff/pull/32041) changes handling of Jupyter cell lines. A [reviewer](https://github.com/astral-sh/ruff/pull/32041#discussion_r5000164359) noted that after switching to physical lines, a leading blank line hides automagic. The [fix](https://github.com/astral-sh/ruff/commit/e54f9c6844d16d3f2edbbede53f4c3d7c44553eb) immediately follows the [reviewed revision](https://github.com/astral-sh/ruff/blob/46bff5f945dcf38512c5f75f9a01b37de29d40ed/crates/ruff_notebook/src/cell.rs#L93). The PR was merged.

## Reproduce

```sh
python3 research/reviews/editor/run.py
python3 research/reviews/editor/run.py --offline
```

Python 3, rustup and rustc are required. The first run downloads two files via `gh api` into `.tools/pr-lab/editor`. The script verifies SHA-256, extracts the exact `Cell::is_magic_cell` method and compiles each version separately. `Line` is replaced by a minimal representation of line text without its terminator, using LF inputs. JSON reading and a full Ruff run are outside the test. Output is in [results.tsv](results.tsv).

## Results and scope

Input `\npip install requests` should be recognized as automagic. Before the fix the classifier receives an empty first line and returns `false`. Afterward it skips leading blank lines and returns `true`. The fix also changes handling of additional line separators and assignment operators. This experiment isolates the leading-line comment.

## Review contract

Use selector `crates/ruff_notebook/src/cell.rs#Cell::is_magic_cell` to compare representations. The review contract classifies leading automagics and sequences of cell magics, skipping blank lines. Once Python code starts, later lines are no longer a cell header.

Archive this directory with the results and pinned SHAs after comparison. Source links identify the exact revisions.
