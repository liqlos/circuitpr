# CircuitPR

**Develop and review Rust through executable diagrams.** When an agent writes a patch, you still need to understand which decisions changed and who they affect. CircuitPR is a research prototype for answering those questions.

Start from a rule and generate a Rust patch, or start from existing Rust and inspect the behavior it describes. Follow a decision to its implementation. You decide whether the rule is right. CircuitPR checks whether the code follows it and marks unsupported behavior as open.

## One edit, two reversed decisions

A proposed [quota check](examples/payouts/src/limits.rs) changes `requested <= remaining` to `requested != remaining`. With zero quota, a request for **1 now passes** and a request for **0 now fails**. The proposed Rust matches the new rule. A separate payout of 15,001 leaves 1 after fees, so subtracting it from zero panics with checked arithmetic.

![Quota diagram showing both decisions reversing, a matching implementation and a separate arithmetic panic](artifacts/quota-review.png)

*English translation of the saved report. The prototype UI and offline reports are in Russian.*

## Try it

**Read only, no build.** Download [the standalone quota report](artifacts/quota-risk.html) and open the HTML file locally. Select the blue “Both directions” link beside the quota decision (second row) to see the two inputs above. The report cannot change files.

**Edit a rule.** Build the studio with Rust 1.96+, Node.js 22.12+ and npm. Install Z3 on PATH for symbolic checks.

```sh
(cd web && npm ci --no-audit --no-fund && npm run build)
cargo build --locked --release -p circuit
./target/release/circuit ui --demo
```

The studio runs on localhost in a working copy. Once built, it lets you edit rules without rebuilding CircuitPR. Try the [fee boundary edit](examples/payouts/README.md) or [propose a change through an agent](GUIDE.md#propose-a-change).

## What works today

| Capability | Status |
| --- | --- |
| Generate Rust patches and preserve manual blocks | Working prototype |
| Extract editable rules from Rust and check them against code | Selected computations, transitions and traces |
| Compare typed MIR across revisions and reuse concrete callee results within one build | [Compiler experiment](compiler/README.md) |
| Reuse general proofs across builds or verify arbitrary async and concurrent Rust | [Research goals](ROADMAP.md) |

### What did cross-crate calls add?

**Zero new verdicts** in the [16-PR experiment](pr-lab/workflow/README.md#rustc). Before and after adding composition, the verifier found five equal pairs, one difference and 2,462 open pairs. One PR supplied 2,381 of the 2,468 pairs. This measures automatic comparison of two code revisions. Diagram-to-code verification uses a separate workflow.

[Developer guide](GUIDE.md) · [Roadmap and next task](ROADMAP.md) · [Design proposal](CircuitPR-v6.md) · [Review experiments](pr-lab/README.md)
