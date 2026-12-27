# Checking call sequences

## Question and scope

Two real PRs illustrate how a plausible individual result can hide a defect exposed by the next call. [results.json](results.json) records observations, shortest sequences and metrics. Archive with research results. Iterator sources come from `research/reviews/sequences/sources`; Ratatui is built from pinned Git revisions.

## Reproduce

Run `python3 research/reviews/state/run.py` from the root. Python 3, recent Rust, Cargo and a local cache of dependencies in Ratatui's pinned Cargo.lock are required. If the clone is absent, the script obtains it via `gh` and Git. Supply a clone with `--repo /path/to/ratatui`. Builds use `--locked --offline` in `.tools/pr-lab/state`. Before building, all archive file contents are checked against the pinned commit's Git tree. Use `--write` to update the recorded results after an intentional experiment change.

## What is checked

For [itertools #1086](https://github.com/rust-itertools/itertools/pull/1086#discussion_r2809014983), actions are `next` and checking length. The length contract is compared with the number of remaining items in a clone. The fix removes the `ExactSizeIterator` promise, so its `size_hint` bounds are checked. Window behavior is also compared across versions. In 42 combinations of length 0–6 and width 1–6, the old version violates the contract in 25 cases. The shortest example has length 2 and width 2. After `next`, length reports zero with one window left. The fix no longer promises an exact length.

For [Ratatui #2485](https://github.com/ratatui/ratatui/pull/2485#discussion_r3069885944), both revisions use real `ratatui-core` with `TestBackend`. The initial viewport has height 4, the tracked cursor is on row 5 and the backend cursor on row 6. Viewport geometry is compared after every action. The shortest example consists of two resizes. After the first, the viewport agrees. After the second, it starts at row 5 in the old version and row 6 in the fixed version. In the action table, `r12` resizes to height 12, `e4` changes only the backend cursor, and `t4` changes the cursor through Terminal and its tracking.

## Search and state classes

Lazy breadth-first search compares observations after every action and remembers pairs of states. The first difference gives the shortest sequence in the specified action alphabet. For Ratatui the search found it with 10 native requests per version. Enumerating all prefixes up to length two would require 73 prefixes per version. These are harness request counts. Compiler speed and production verifier performance were not measured.

A separate pass builds the finite reachable graph and refines classes by observations and successor classes for each action. Ratatui yields 57 and 42 states, refined into 50 and 41 classes. The observer matters. Removing the tracked cursor from the key makes prefixes `e4` and `t4` look identical, but the next `r12` reveals a difference. This key is unsuitable for merging states. All incoming edges were additionally replayed with every possible next action, checking observations and successor keys.

The Ratatui key contains the viewport, backend cursor and tracked cursor. The harness tracks the last through public setter calls. For the chosen actions only this setter changes it. Other screen and buffer content is not read by the actions when computing geometry. This justification applies to these actions and `TestBackend`. Adding draw, autoresize, another backend or I/O errors requires revisiting the key and observations. Native auditing checks found transitions and short prefixes. The experiment does not establish completeness over the entire real API.

## Architecture implications

A call model should expose input state, action, result, effects and next state. The interface can link one call's output state to the next call's input and show the first differing step. A separate length observer can detect a defect even when returned windows agree.

Merging states is safe in the finite model when any two states in a class have equal observations and successor classes for every action. Otherwise retain a more detailed key or leave verification open. A hash alone does not establish this condition. Key sufficiency requires implementation analysis or separate proof. The finite graph and native replays are experiments with this approach.

In general, a transition has the form `step(state, action) → (result, effects, next_state)`. Comparing implementations requires a relation between initial states and checking every allowed step. Each step must preserve the state relation and agree on selected observations, including errors and external effects. Induction then gives matching observations for any finite sequence. Nondeterministic actions need explicit allowed outcomes and matching rules. A few traces alone do not establish that guarantee.

The interface can show the first differing step and an expandable input state, action, result and new state. Distinguish observations from hidden state. If the implementation does not expose state or depends on the environment, make the verification boundary explicit. Choosing observations and allowed actions remains part of the human-facing specification.
