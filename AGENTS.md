# Working on CircuitPR

Match the user's task to one entry point. Read the [repository map](docs/GUIDE.md#repository-map) for more detail. Run commands from the repository root unless a guide specifies otherwise.

- **Review a PR** — follow [the review workflow](docs/GUIDE.md#review-a-pull-request). Start from the changed behavior and link to its implementation. Keep proposed explanations separate from demonstrated outcomes.
- **Develop through a diagram** — follow [the proposal workflow](docs/GUIDE.md#propose-a-change). Preserve manual blocks, show the preview and check independent examples.
- **Continue development of CircuitPR** — start with the first unfinished task in [the roadmap](docs/ROADMAP.md). Check the current code and evidence before relying on recorded counts. Update the roadmap when the next task changes.
- **Work on the verifier** — diagram checks live in [the app](apps/circuit/src/verification) and [Rust libraries](crates). The [rustc driver](compiler/README.md) has a separate build. Run its local tests before the [16-PR measurement](research/compiler/README.md).

Humans judge intent. State exactly what was checked, on which inputs and configurations. Missing evidence stays open. Keep documentation in English. Use [the build and test guide](docs/GUIDE.md) for setup. Keep downloaded sources and new measurements under ignored `.tools/` and preserve the tracked baselines. Read historical designs, raw research data and generated HTML only when relevant to the task.
