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
