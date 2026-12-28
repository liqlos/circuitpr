# Itertools binomial correction replay

This experiment checks the native behavior of the pinned `rust-itertools/itertools#1131` correction. It fetches the exact base and head sources with GitHub CLI, extracts the changed test helper and the head `checked_binomial` implementation, and runs a standalone Rust harness with overflow checks enabled.

Run from the repository root:

```sh
python3 -B research/reviews/itertools/run.py --output .tools/itertools-1131-native.json
```

The output records the source revisions, extracted functions, compiler version, native outcomes and independent expected values. The harness changes only the function names and the head helper's `itertools::` qualification so it can run without building the upstream crate. This is native behavioral evidence, not a MIR proof or a full upstream test run. The generated JSON and harness can be archived with the other `.tools` experiments when the investigation is superseded.
