# Working on CircuitPR

When asked to continue, read [the roadmap](ROADMAP.md) and start with its first unfinished task. Check the current code and latest measurement before relying on any recorded count. Update the roadmap when that task changes. Keep documentation in English.

Use [the guide](GUIDE.md) for build and test commands. The compiler has a [separate build](compiler/README.md). Start with its local tests before rebuilding upstream projects. Keep downloaded sources, fact files and new measurement outputs in ignored folders under `.tools/`. Preserve the pinned baseline for comparison.

Keep diagram-to-code and code-to-diagram workflows usable. Humans judge the intended behavior. Report exactly what the verifier compared, on which inputs and build configurations. Missing evidence stays open.
