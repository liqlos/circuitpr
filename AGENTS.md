# Working on CircuitPR

## Resume and record work

1. Read the newest entry in [the work journal](docs/JOURNAL.md) first. Check the branch, recent commits, working tree and staged and unstaged changes. Verify any referenced outputs before relying on them. Preserve other people's edits.
2. On “continue”, resume the latest unfinished task at its next unchecked step. Check any recorded blocker again. If a newer task finished, check for interrupted work before following the [roadmap](docs/ROADMAP.md). A new user request takes priority. Record what it interrupts.
3. For every project task, **write a checkpoint before starting work**, before a long operation, after a significant decision, result or failure, and before stopping. If the user explicitly requires a read-only session, respect it. The lead agent records delegated results in the same journal.
4. Keep one short entry per task at the top. Update it in place at each checkpoint with UTC time, status (active, blocked or complete), objective, branch and starting commit, changed paths, verified results, pending work and the next concrete action. Include the exact command or output location needed to resume. Keep each checkpoint understandable on its own. Never include secrets or raw logs.
5. Save checkpoints immediately in the working tree. Include them in authorized commits and pushes at meaningful milestones so another clone can recover. State which work is still local. A local checkpoint alone cannot reach another machine. Check Git before repeating a push or a long run. Once a task is complete and its checkpoints are committed, collapse its intermediate entries into one outcome. Prior details remain in Git. Keep unresolved work visible.

## Choose the relevant context

- [Review a PR](docs/GUIDE.md#review-a-pull-request) or [propose a change](docs/GUIDE.md#propose-a-change) when using CircuitPR. Preserve manual blocks and preview changes.
- For implementation, use the [repository map](docs/GUIDE.md#repository-map) and tests near the changed code. Run commands from the root unless documented otherwise.
- For compiler work, run [local driver checks](compiler/README.md#local-checks) before the [PR matrix](research/compiler/README.md). Preserve tracked baselines. Keep downloaded sources and new measurements under ignored `.tools/`.

Keep documentation in English. Treat design chapters as proposals, not a backlog. Start from the developer decision in the roadmap. Record future priorities there and measured results in the relevant experiment. Read only the design sections needed for the task. Humans judge intent. Describe the scope and assumptions of each check. Missing evidence stays open.
