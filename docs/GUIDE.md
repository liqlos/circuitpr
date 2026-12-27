# Developer guide

## Build the prototype

From the repository root, use Rust 1.96+, Node.js 22.12+ and npm. The prototype UI and saved reports are in Russian.

```sh
(cd apps/studio && npm ci --no-audit --no-fund && npm run build)
cargo build --locked --release -p circuit
./target/release/circuit ui --demo
```

The Rust binary embeds `apps/studio/dist/index.html` at compile time. Rebuild the web bundle before Cargo after UI changes. On macOS, [CircuitPR.command](../scripts/CircuitPR.command) builds a missing binary and launches the demo. The studio listens on `127.0.0.1`, writes demo copies under `.circuit-cache/studio` and stops with Ctrl+C. [Saved HTML reports](demos/README.md) work offline and cannot apply edits. Reports may include project source.

Install Z3 on PATH or point `CIRCUIT_Z3` at the executable. The CLI also checks beside the binary and in `.tools/bin` under the build root. Version 4.15.4 was used for the experiments. Without Z3, solver-dependent obligations remain open. The demo needs no model, paid API or GitHub account.

In the [quota example](demos/quota-risk.html), the proposed Rust matches the diagram. A request passes with no quota, another fails at exact equality, and a separate input causes checked subtraction to panic. Agreement, policy changes and safety are three different questions.

## Which build do I need?

The CLI supports manual blocks and Rust generation, with partial extraction and verification of computations, transitions and traces. The typed MIR comparison across revisions is experimental. Cross-build proof reuse remains a [research goal](ROADMAP.md). The [v6 design](design/CircuitPR-v6.md) includes proposed commands and screens.

| Task | Requirements |
| --- | --- |
| Read an offline report | A browser. Reports cannot edit the project. |
| Inspect a local diff without a diagram | The built CLI and Git. Run `./target/release/circuit -C /path/to/repo review --base HEAD --html changes.html` from the CircuitPR root. |
| Run ordinary `verify --mir` against a diagram | Cargo and rustc on a trusted project, plus Z3 for symbolic checks. **No `rustc-dev` required.** |
| Bind definitions with the optional driver or compare typed MIR between revisions | [Build the driver](../compiler/README.md#local-checks) with matching `rustc-dev`. Only the full PR matrix requires the macOS build script. |

## Review a pull request

For a public GitHub PR, build the CLI and studio above. With Python 3, Git and authenticated GitHub CLI available, run from this repository with the PR URL supplied by the user.

```sh
out=$(mktemp -d)
python3 -B scripts/review_pr.py "$PR_URL" --html "$out/review.html"
```

Open the new report locally. The script fetches the changed sources in a temporary bare repository without building the upstream project. Use `--since last-review` to focus on changes since the last review. Keep the revision, input and evidence together. A source-level path comparison alone cannot establish feasibility or the behavior of opaque calls.

## Propose a change

Run from the repository root. `-C` selects the project. Request and report paths are relative to the shell's working directory. Use fresh output names.

```sh
bin="$PWD/target/release/circuit"
out=$(mktemp -d)
"$bin" -C examples/payouts inspect --agent
"$bin" -C examples/payouts sync \
  --changes examples/payouts/examples/fee-change.json \
  --expect examples/payouts/examples/fee-boundary.json \
  --brief --html "$out/review.html" --out "$out/plan.json"
```

`inspect --agent` returns rules and a revision without source. Include that revision with the changes to detect stale requests. An agent can edit a formula with `set`, add a function with `define`, supply a sequence with `scenario` or ask a `question`. See `sync --help` for stdin and request formats.

Use independent examples with `--expect`. A mismatch against the proposed model or modeled Rust blocks patch creation. Otherwise the same misunderstanding could enter both. To preview in the studio, use `ui` with the same `--changes` and `--expect`. Select a block to inspect its rules or follow the Rust tab to the implementation. Manual blocks can contain a body and multiple outputs. Generation preserves them. Without a linked rule, correspondence stays open.

## Create a project from a model

The [inventory request](../examples/inventory/create.json) connects two functions and carries stock between requests. The [expected results](../examples/inventory/expected.json) supply independent checks.

```sh
bin="$PWD/target/release/circuit"
out=$(mktemp -d)
mkdir "$out/warehouse"
"$bin" -C "$out/warehouse" sync --changes examples/inventory/create.json \
  --expect examples/inventory/expected.json --brief --out "$out/plan.json"
"$bin" -C "$out/warehouse" sync --apply "$out/plan.json"
"$bin" -C "$out/warehouse" verify --mir --native --strict \
  --budget 30s --html "$out/check.html"
```

Inspect the diff before confirming. Undo with `"$bin" -C "$out/warehouse" sync --undo "$out/plan.json"`. Regenerate the proposal if a touched file changed after review.

**Use trusted projects for builds and execution.** MIR commands invoke Cargo, including build scripts and dependencies. Native checks also execute the library on examples and discovered witnesses. Those observations apply only to those inputs. Without inputs there is nothing to execute.

## Existing Rust projects

Use the built binary as `circuit` on PATH for the remaining examples.

- `circuit -C /path/to/repo review --base HEAD --html changes.html` inspects local Rust changes without a diagram. Use `--head REV` for another endpoint and `--since SHA` for a previous review.
- `circuit -C /path/to/repo lift --entry module::function --out extracted.json` extracts an editable model. Review it before treating it as a contract.
- `circuit -C /path/to/repo diff --base HEAD` compares revisions of model and code. `sync --from code` proposes a model update. `sync --from both --base REV` handles edits on both sides.
- [VS Code](../apps/vscode/README.md) navigates from the current line. The [public PR workflow](../research/reviews/README.md) uses Git and gh.

A file or branch overview does not establish reachability. Check the stated scope and uncovered behavior for each result. Both import modes below mark the original implementation as manual so generation preserves it.

### Action order

The [USB write example](demos/write-back-change.html) shows paths after a missing `?`. Follow a step to its Rust line or pause at an await. With a project that has no `circuit.json`, adapt the method and file below.

```sh
circuit -C /path/to/repo lift --trace --entry 'src/cache.rs#SectorCache::write_back' --out /path/to/repo/circuit.json
circuit -C /path/to/repo verify --strict --html paths.html
circuit -C /path/to/repo run --entry SectorCache::write_back --inputs '["yes","pending","ready","residual"]'
```

A `trace` node has `behavior.states` with entry index 0. States contain action kinds, labels and transitions by outcome. [An independent USB rule](../research/workflow/real_rust.py) illustrates the format. Comparison ignores numbering and equivalent splits of continuations. Both sides receive the same external outcomes. This checks explicit steps only. It leaves values, feasibility, callee bodies, panic, cancellation and destructors unresolved. An unmodeled macro on a reachable branch leaves it open.

### Computed values

**Ordinary `verify --mir` works without `rustc-dev`.** It reads Cargo's textual MIR. The [optional compiler driver](../compiler/README.md) adds definition checks and provides typed data for the separate revision experiment.

For a trusted Ratatui checkout without a saved model, try the following.

```sh
circuit -C /path/to/ratatui lift --mir --package ratatui-core --overflow checked \
  --entry layout::rect::Rect::new --entry layout::rect::Rect::right --entry layout::rect::Rect::resize \
  --out /path/to/ratatui/circuit.json
circuit -C /path/to/ratatui verify --mir --package ratatui-core --overflow checked --strict --html rect.html
```

Match the profile, features, overflow mode and target to the intended build. Fields such as `self.x` and `size.width` describe inputs. Outputs such as `result.x` specify returned field names, types and order. For by-value structs the importer checks field origins, reads, writes, calls and destruction. Local structs with named scalar fields and direct public re-exports are supported. Unknown bodies remain `opaque`.

Set `CARGO_BUILD_TARGET` to select a target. The report derives `compiled.target` from the [Cargo output path](https://doc.rust-lang.org/cargo/reference/build-cache.html) or the host in `rustc -Vv`. The target participates in model identity, cache checks and replay. Recheck without `--resume` if a report lacks the right target. Native execution requires the host target.

An `observe` expression can compare a property of named outputs independently. For the [inner rectangle](demos/rect-inner.html), this fragment compares area even when coordinates differ.

```json
"observe": {
  "Area": {
    "op": "mul_exact",
    "args": [
      {"op": "cast:u32", "args": ["result.width"]},
      {"op": "cast:u32", "args": ["result.height"]}
    ]
  }
}
```

Both sides must produce the same observation on every input. Failure to return or a timeout leaves the property open. Inspect `checks[].observables` or select the observation in the report. Strict mode still requires the entire result to match. A model extracted from the code is a regression baseline. See [the Ratatui experiment](../research/workflow/README.md#full-library-experiment) for independently written rules.

## Rust state transitions

For supported methods with one `&mut self`, input fields describe the initial state. Outputs include `panicked`, an optional `result` and all `next.*` fields in declaration order. Writes before a failed assertion or overflow remain visible. On panic the zero or false result is a placeholder. In a `rustc-mir-state` report, `proof.safety` concerns evaluating the modeled transition. Read `panicked` for a Rust panic.

Standard scalar `Option` uses `variant.is_some` and `variant.some`. Standard scalar `Result` uses `variant.is_ok`, `variant.ok` and `variant.err`. Unit payloads are omitted. Inactive payloads are zero or false internally and displayed as a dash. Variant outputs come between the panic flag and the new state. Widening a `u8` or `u16` to [usize](https://doc.rust-lang.org/reference/types/numeric.html#machine-dependent-integer-types) is exact. `variant.some_usize` stores it in a `u64`. General word-sized arithmetic needs the target width.

The importer handles some `Option` early returns after checked integer addition, subtraction and multiplication. In `self.count = self.count.checked_sub(amount)?;`, None preserves the counter and earlier writes. Binding uses the source operator, type and MIR. Ambiguous trait implementations, arbitrary enums, general error conversion through `From` and external effects can remain open. See [path growth](../research/workflow/README.md#early-return-and-path-growth).

`verify --mir --strict` compares transitions over input field values. `explore` checks reachability from a given modeled constructor under permitted sequential calls. For the [USB queue](../research/workflow/README.md#usb-state-transitions) with a diagram already in place, run

```sh
circuit -C /path/to/queue explore --from queue::TxQueue::new \
  --step queue::TxQueue::enqueue --step queue::TxQueue::complete --overflow checked
```

Supply concrete arguments with `--step 'Counter::push={"amount":3}'`. Repeat for each allowed alternative. The model supplies `self`. Check the no-argument constructor separately. Exploration assumes no external writes and ends a path on panic. Additional mutable references, opaque calls and cleanup can leave it open.

In `check.evidence`, `path` is a shortest divergent sequence, `states` counts state classes and `transitions` counts comparisons. When Z3 justifies merging states, `omitted_from_key` lists omitted fields. The full output is compared at every step. Use `--concrete` to disable merging. Exit codes are 0 for agreement within scope, 1 for a reachable difference, 2 for command failure and 3 for open.

## Resources and checks

Use `--budget 500ms`, `15s` or `2m` to adjust analysis time. Zero still permits structural inspection. Parsing, Git, I/O and rendering can extend wall time. Defaults are 5 seconds for review, flow and globs, 30 for diff and strategies, and 15 for MIR lifting, verify, explore, sync, run, replay and each studio check.

The studio reuses unchanged dependencies. Save with `verify --report check.json`. Resume with `verify --resume check.json --budget 1m` to prioritize open work. Solver state does not persist between processes. Use `--strict` for all blocks or `--required` for selected blocks in CI. Ordinary verification is informational.

Studio request size, automata memory and exploration graph budgets each use a quarter of available RAM by default on macOS and Linux. These estimates may understate peak memory. Stack allocation accounts for parse depth. Git batching and collapsed views preserve the analyzed file set. Use `--json` for full data. PR downloads default to half the free temporary volume, adjustable with `--max-mb`. Individual gh and Git timeouts are 90 and 180 seconds, respectively.

The full suite below includes ignored tests that need the [ripgrep checkouts](../research/ripgrep/README.md#reproduction). For a fresh checkout without those fixtures, omit `-- --include-ignored`. After building the studio and CLI, run with Z3 on PATH or an absolute `CIRCUIT_Z3`. Browser tests need Chrome on macOS, `CHROME_PATH` or Playwright Chromium.

```sh
CIRCUIT_REQUIRE_Z3=1 cargo test --locked --workspace --no-fail-fast -- --include-ignored
(cd apps/studio && CIRCUIT_BIN=../../target/release/circuit npm test)
(cd apps/vscode && npm test)
python3 -B scripts/test_review_pr.py
python3 -B -m unittest discover -s research/compiler -v
```

The optional local intent experiment `python3 -B scripts/test_mlx_intent.py` requires `mlx-lm` and a locally available Qwen3.5-2B model or `CIRCUIT_MLX_MODEL`. [Replay recorded agent responses](../research/workflow/README.md#new-requests-without-a-selected-block) without installing MLX.

## Repository map

| Change | Start here | Check |
| --- | --- | --- |
| PR review and source paths | [Inspection](../apps/circuit/src/inspection), [PR loader](../scripts/review_pr.py) | [CLI tests](../apps/circuit/tests), [reader tests](../apps/studio/tests/reader.spec.ts) |
| Proposals, bindings and code generation | [Editing](../apps/circuit/src/editing), [patches](../crates/patch) | [Round trips](../apps/circuit/tests/roundtrip.rs), [examples](../examples) |
| Diagram checks and replay | [Verification](../apps/circuit/src/verification), [Rust libraries](../crates) | Tests beside each crate and [native tests](../apps/circuit/tests/native.rs) |
| UI and navigation | [Studio](../apps/studio/src), [server](../apps/circuit/src/web.rs), [VS Code](../apps/vscode/README.md) | [Studio tests](../apps/studio/tests), [extension tests](../apps/vscode/test.js) |
| Compiler integration | [Driver and interpreter](../compiler/README.md) | [Compiler experiments](../research/compiler/README.md) |
| Product and review research | [Workflow studies](../research/workflow/README.md), [case studies](../research/reviews/README.md) | [Frozen reviewer scores](../research/reviews/scores.py) and [ripgrep](../research/ripgrep/README.md) |
| Intended behavior | [Current design](design/CircuitPR-v6.md), [historical v5](design/CircuitPR-v5.md) | [Roadmap](ROADMAP.md) and [offline reports](demos/README.md) |

Git history begins with the existing implementation in `66b8e78` and research inputs in `0b629ab`. Use `git log --oneline before-rustc-driver..HEAD` to inspect the compiler work. The [manifest](../research/workflow/pairs.json) records source revisions and changed files. Review fixtures contain only changed files. Package builds require full snapshots. Clones, build products, npm dependencies and studio state are local. Preserve the tracked reports with the prototype. Raw reviewer prompts and recorded responses retain their original languages for reproducibility.
