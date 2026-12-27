# Ratatui · repeated resizing

## Question and source

In [PR #2485](https://github.com/ratatui/ratatui/pull/2485), a [comment](https://github.com/ratatui/ratatui/pull/2485#discussion_r3069885944) identified an inline viewport shift after two resizes without a draw. After clearing, the cursor remained on the first viewport row, and the next resize calculated position from it. The [fix](https://github.com/ratatui/ratatui/commit/b599254609911b51b5a187f0600968c2296c2284) restores the cursor position.

## Method and reproduction

[run.py](run.py) obtains exact revisions `cfe06d47bf49ee8af1d84a7294d7c974c18feb86` and `b599254609911b51b5a187f0600968c2296c2284`, ports the upstream test to the old version and runs both builds in separate target directories. An additional diagnostic call shows geometry across two steps. Downloading uses gh and Git. Rust, Cargo, gh and Python 3 are required.

```sh
python3 research/reviews/viewport/run.py
python3 research/reviews/viewport/run.py --repo /path/to/ratatui --offline
```

Checkouts and separate logs live in `.tools/pr-lab/viewport`. Archive the directory after checking the result. [Results](results.txt) apply to the standard TestBackend and specified action sequence.

## Additional check of the fixed version

`python3 research/reviews/viewport/check_retest.py` extracts revision
`b599254609911b51b5a187f0600968c2296c2284` from an existing clone, adds a temporary test and runs `ratatui-core` with `--locked --offline`. The clone's sources remain unchanged. The build and log are in `.tools/pr-lab/viewport/retest-target` and `retest-examples.log`.

In output, area.y is the viewport top, cursor.y is the TestBackend cursor and known.y is the internally tracked cursor. Screen height changes through `TestBackend::resize` before `Terminal::resize`.

| ID | Observation | Conclusion |
| --- | --- | --- |
| 8 | Height 10, Inline(3), offset 0, cursor 9. After resize top 7, cursor 9. | Confirmed. With a scroll of 2, expected cursor 7 preserves offset 0. |
| 20 | Height 9, Inline(5), prior top 6, cursor 8. After resize top 4, cursor 8. | Confirmed. Expected cursor 6 preserves offset 2. Same cause as 8. |
| 10 | Inline(2), width 8. Top/cursor after two resizes are 1/2 and 0/2. | Relative position shift confirmed. Same cause as 16. Preserving offset 1 could leave top 1 and cursor 2. Cursor 1 would also preserve offset at top 0, with extra movement. |
| 16 | Inline(4), width 12, known 5, cursor 4. Top/cursor are 3/4 and 2/4, known remains 5. | Confirmed. After the first restoration, known should reflect position 4 for the next calculation. |

For 8 and 20 the prior geometry does not fit the specified screen. The test first creates the viewport on a taller screen (12 and 11 rows respectively), sets the cursor and shrinks the screen. This makes the preconditions reachable. For 10 the initial positions and later screen sizes were unspecified. The test chooses prior top 2, known 3, cursor 2 and heights 12 and 14. For 16 it chooses prior top 4 and the same heights. Both cases establish the known/cursor mismatch through public methods, as in the upstream repeated-resize test.

In `inline.rs:394–420` the shifted row is computed but the original `pos` is returned. In `resize.rs:20–30, 42–48` the offset comes from `last_known_cursor_pos`, and restoring through the backend does not update that field. These mechanisms give two causes for four comments. The upstream test `resize_inline_preserves_backend_cursor_across_repeated_resizes` itself expects viewport movement during repeated resize. The relative-position defect conclusion relies on the package's offset-preservation contract and the `Terminal::resize` description. The check covers successful TestBackend calls and the specified scenarios.
