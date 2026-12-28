# Embedded Graphics bytes-per-row replay

This experiment checks the pinned `embedded-graphics/embedded-graphics#832` correction with native Rust executions. It fetches the exact base and head `bytes_per_row` functions, renames them for a standalone harness, and computes expected head values independently with integer arithmetic.

Run on Home Lab from the transferred CircuitPR copy with the project-local 32-bit toolchain files:

```sh
python3 -B research/reviews/embedded-graphics/run.py \
  --target i686-unknown-linux-gnu \
  --gcc-prefix /home/aleksei/Projects/ai-code-spec/.tools/i686-libc/root/usr/lib/gcc/x86_64-linux-gnu/15/32/ \
  --library-path /home/aleksei/Projects/ai-code-spec/.tools/i686-libc/root/usr/lib32 \
  --loader /home/aleksei/Projects/ai-code-spec/.tools/i686-libc/root/usr/lib32/ld-linux.so.2 \
  --output .tools/embedded-graphics-832-native-i686.json
```

The harness needs `gh` and a Rust compiler with the selected target. The JSON records source revisions, extracted functions, compiler and loader details, native outcomes and independent expected values. Only function names and the `const` qualifier are adjusted for the standalone harness. This is native behavioral evidence, not a MIR proof or a full upstream test run. The generated JSON can be archived with the other `.tools` experiments when the investigation is superseded.

## Schema roundtrip

The proved MIR schema in `.tools/embedded-graphics-832-mir-final.json` was also used in a standalone generated-implementation copy. The `compile → lift → verify --mir --native --strict` cycle is preserved under `.tools/embedded-graphics-832-roundtrip/`. Its `verify.json` records a proved MIR comparison, two matching native panic observations and zero uncovered functions. This tests generation and reimport of the selected helper; it does not replace the upstream project, preserve its manual module, or prove the changelog and other uncovered code.
