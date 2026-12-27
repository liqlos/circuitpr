# Design example checks

These small programs reproduce the [worked examples](../../docs/design/appendix.md).
Run them from the repository root. The Rust program checks every `u32` input,
so allow time for the full loop. The Python program checks manually translated
formulas with `z3-solver==4.15.4.0` installed in your Python environment.

```sh
mkdir -p .tools/design
rustc --edition=2024 -O -C overflow-checks=yes research/design/payout.rs -o .tools/design/payout
.tools/design/payout
python3 -B research/design/formulas.py
python3 -B research/design/formulas.py --benchmark
```

The optional benchmark reports median milliseconds for whole and partitioned
queries on the current machine. Results depend on the machine and software
versions. The directory can be archived with the design examples if those
examples are retired.
