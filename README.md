# CircuitPR

CircuitPR is a Rust proof of concept for developing and reviewing software through executable diagrams. Start with a rule and generate a Rust patch, or start with a code change and inspect its behavior as a diagram.

A developer decides whether the rule is right. The verifier checks whether the implementation follows it. Where supported, it can show a specific input that exposes a mismatch. Unsupported behavior stays open.

## Try it

Open [the quota demo](artifacts/quota-risk.html) locally without installing anything, or build the interactive studio with Rust 1.96+, Node.js 22.12+ and npm. Install Z3 on your PATH for symbolic checks.

```sh
(cd web && npm ci --no-audit --no-fund && npm run build)
cargo build --locked --release -p circuit
./target/release/circuit ui --demo
```

The studio runs on localhost. The prototype UI and saved demos are in Russian.

## Current work

We are testing whether the verifier can follow calls across Rust crates. On [16 pinned pull requests](pr-lab/workflow/composition.json), the compiler experiment established five equal results and one behavioral difference across 2,468 changed function pairs. The rest remain open. This experiment compares revisions. Checking code against a separately written diagram is a different operation.

- [Roadmap and next task](ROADMAP.md) · [Developer guide](GUIDE.md)
- [Rust compiler integration](compiler/README.md) · [Reproduce the measurements](pr-lab/workflow/README.md#rustc)
- [Design proposal](CircuitPR-v6.md) · [Review experiments](pr-lab/README.md)
