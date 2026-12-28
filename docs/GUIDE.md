# Developer guide

## Build the prototype

From the repository root, use Rust 1.96+, Node.js 22.12+ and npm. The main editor and source review use Russian. Public replay uses English.

```sh
(cd apps/studio && npm ci --no-audit --no-fund && npm run build)
cargo build --locked --release -p circuit
```

The Rust binary embeds `apps/studio/dist/index.html` at compile time. Rebuild the web bundle before Cargo after UI changes.

**Optional demo.** Run `./target/release/circuit ui --demo`. On macOS, [CircuitPR.command](../scripts/CircuitPR.command) builds a missing binary and launches the demo. The studio listens on `127.0.0.1`, writes demo copies under `.circuit-cache/studio` and stops with Ctrl+C. [Saved HTML reports](demos/README.md) work offline and cannot apply edits. Reports may include project source.

Install Z3 on PATH or point `CIRCUIT_Z3` at the executable. The CLI also checks beside the binary and in `.tools/bin` under the build root. Version 4.15.4 was used for the experiments. Without Z3, solver-dependent obligations remain open. The demo needs no model, paid API or GitHub account.

## Which build do I need?

The CLI supports manual blocks and Rust generation, with partial extraction and verification of computations, transitions and traces. The typed MIR comparison across revisions is experimental. The [compiler experiment](../compiler/README.md#direct-calls-and-reuse) can reuse selected results in memory across builds. The [v6 design](design/CircuitPR-v6.md) describes the intended experience.

| Task | Requirements |
| --- | --- |
| Read an offline report | A browser. Reports cannot edit the project. |
| Inspect a local diff without a diagram | The built CLI and Git. Run `./target/release/circuit -C /path/to/repo review --base HEAD --html changes.html` from the CircuitPR root. |
| Run ordinary `verify --mir` against a diagram | Cargo and rustc on a trusted project, plus Z3 for symbolic checks. **No `rustc-dev` required.** |
| Bind definitions with the optional driver or compare typed MIR between revisions | [Build the driver](../compiler/README.md#local-checks) with matching `rustc-dev`. Only the full PR matrix requires the macOS build script. |

Calls such as `min` and `max` need [compiler identity checks](RUST.md#compiler-identity). Missing or ambiguous evidence leaves those obligations open.

## Review a pull request

For a public GitHub PR, build the CLI and studio above. With Python 3, Git and authenticated GitHub CLI available, run from this repository with the PR URL supplied by the user.

```sh
out=$(mktemp -d)
python3 -B scripts/review_pr.py "$PR_URL" --html "$out/review.html"
```

Open the new report locally. The script fetches the changed sources in a temporary bare repository without building the upstream project. By default you see the full PR. `--since last-review` starts at the latest submitted review by any visible human account other than the author, before merge. A colleague may have reviewed a newer revision than you did. Use `--since` with your own review URL or commit SHA to select that revision. Keep the revision, input and evidence together. A source-level path comparison alone cannot establish feasibility or the behavior of opaque calls.

For a schema-backed comparison, select the Rust symbol explicitly. The loader then hydrates the complete relevant source snapshots at both revisions and invokes the existing `circuit diff` pipeline:

```sh
python3 -B scripts/review_pr.py "$PR_URL" --entry 'module::function' \
  --html "$out/pr-schema.html" --report "$out/pr-schema.json"
```

`--entry` is required in this mode so an unrelated fallback function cannot become the diagram. The report retains the PR URL, title, review event, selected `--since` revision, optional observations, source locations, uncovered files and open checks. This first mode is source-lifted; an `engine` value of `source` is not a MIR proof.

For a MIR-backed comparison of trusted revisions, add `--mir`, `--trust-builds` and the Cargo package. The trust flag authorizes Cargo to run code from both revisions and their dependencies, including build scripts and procedural macros. Review the projects before granting it. The loader materializes both project archives and invokes builds and MIR extraction on each side.

```sh
python3 -B scripts/review_pr.py "$PR_URL" --entry 'module::function' \
  --mir --trust-builds --package 'package-name' --html "$out/pr-mir.html" --report "$out/pr-mir.json"
```

The loader preserves the selected Rust toolchain and checks any tracked root `Cargo.lock` with `--locked`. A stale or unavailable lockfile stops the build. If the revision has no tracked lockfile, Cargo resolves one in the temporary archive and the report records that assumption. The resulting dependencies can differ from the original build and from the other revision. The source-only modes do not invoke Cargo.

`circuit diff` also accepts `--base-dir` and `--head-dir` for already materialized projects. An `engine` value of `rustc-mir` identifies build-backed checks; unsupported effects and other open coverage remain explicitly open.

## Compare public behavior

> Review this trusted Rust PR. Automatically find an input that changes what a library client sees. Show both results, an unchanged example if available, and the source that ran. Keep missing evidence open.

Build the prototype first. You need Python 3.10+, Git, authenticated GitHub CLI and a running Docker engine with Linux containers. Review both revisions, their Cargo configuration and dependencies before enabling execution. The command downloads archives and authorizes builds and generated calls. Use a disposable machine for unfamiliar code. The dependency fetch has network access. The search runs offline. The Docker phases share a writable Cargo cache and build directory. They assume cooperative code.

```sh
python3 -B scripts/review_pr.py https://github.com/BurntSushi/jiff/pull/737 \
  --replay --trust-builds --json --html replay.html > review.json
```

Use a new HTML filename. The JSON includes `replay`. Pass `--package` to target a workspace library. The loader checks archived sources against Git and compares the merge base or selected review revision with the PR head. Dependency versions can vary when a lock is missing. Engine support and reproduction limits are in the [public replay study](../research/reviews/public-replay/README.md). The local CLI can also import the saved object using `review --replay-report replay.json` with the same commit pair. It validates revisions and anchors. Use reports from trusted runs because the importer cannot authenticate execution.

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

The [inventory request](../examples/inventory/create.json) connects two functions and carries stock between requests. The [expected results](../examples/inventory/expected.json) supply independent checks. The `sync --apply` step prompts for confirmation. Inspect the diff before accepting.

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

Undo with `"$bin" -C "$out/warehouse" sync --undo "$out/plan.json"`. Regenerate the proposal if a touched file changed after review.

**Use trusted projects for builds and execution.** MIR commands invoke Cargo, including build scripts and dependencies. Native checks also execute the library on examples and discovered witnesses. Those observations apply only to those inputs. Without inputs there is nothing to execute.

## Existing Rust projects

Use the built binary as `circuit` on PATH for the remaining examples.

- `circuit -C /path/to/repo review --base HEAD --html changes.html` inspects local Rust changes without a diagram. Use `--head REV` for another endpoint and `--since SHA` for a previous review.
- `circuit -C /path/to/repo lift --entry module::function --out extracted.json` extracts an editable model. Review it before treating it as a contract.
- `circuit -C /path/to/repo diff --base HEAD` compares revisions of model and code. `sync --from code` proposes a model update. `sync --from both --base REV` handles edits on both sides.
- [VS Code](../apps/vscode/README.md) navigates from the current line. The [public PR workflow](#review-a-pull-request) uses Git and gh.

A file or branch overview does not establish reachability. Check the stated scope and uncovered behavior for each result. The Rust import modes mark the original implementation as manual so generation preserves it.

See the [Rust verification reference](RUST.md) for action traces, computed values, observations, state transitions and reachability. A model extracted from code provides a regression baseline. Review it before accepting it as an independent rule.

## Resources and checks

Use `--budget 500ms`, `15s` or `2m` to adjust analysis time. Zero still permits structural inspection. Parsing, Git, I/O and rendering can extend wall time. Defaults are 5 seconds for review, flow and globs, 30 for diff and strategies, and 15 for MIR lifting, verify, explore, sync, run, replay and each studio check.

The studio reuses unchanged dependencies. Save with `verify --report check.json`. Resume with `verify --resume check.json --budget 1m` to prioritize open work. Solver state does not persist between processes. Use `--strict` for all blocks or `--required` for selected blocks in CI. Ordinary verification is informational.

Use `--json` for full data. PR downloads default to half the free temporary volume, adjustable with `--max-mb`.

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
| Intended behavior | [Current design](design/CircuitPR-v6.md) | [Roadmap](ROADMAP.md) and [offline reports](demos/README.md) |

Git history begins with the existing implementation in `66b8e78` and research inputs in `0b629ab`. Use `git log --oneline before-rustc-driver..HEAD` to inspect the compiler work. The [manifest](../research/workflow/pairs.json) records source revisions and changed files. Review fixtures contain only changed files. Package builds require full snapshots. Clones, build products, npm dependencies and studio state are local. Preserve the tracked reports with the prototype. Raw reviewer prompts and recorded responses retain their original languages for reproducibility.
