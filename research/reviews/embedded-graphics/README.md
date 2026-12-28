# Embedded Graphics bytes-per-row replay

This experiment checks the pinned `embedded-graphics/embedded-graphics#832` correction with native Rust executions. It fetches the exact base and head `bytes_per_row` functions, renames them for a standalone harness, and computes expected head values independently with integer arithmetic.

Run from the repository root with a Rust target and linker installed for the platform being checked. For example, on a Linux host with the i686 toolchain:

```sh
mkdir -p .tools
python3 -B research/reviews/embedded-graphics/run.py \
  --target i686-unknown-linux-gnu \
  --output .tools/embedded-graphics-832-native-i686.json
```

The harness needs `gh` access to GitHub and a Rust compiler with the selected target. For a separate 32-bit sysroot, pass `--gcc-prefix`, `--library-path` and `--loader` with paths from that installation. The JSON records source revisions, extracted functions, compiler and loader details, native outcomes and independent expected values. Only function names and the `const` qualifier are adjusted for the standalone harness. This is native behavioral evidence. It does not run the full upstream test suite.

## Schema roundtrip

A local experiment used the selected helper schema for a standalone generated implementation and reimported it for MIR and native comparison. Its recorded result covers the helper only. The ignored `.tools/embedded-graphics-832-roundtrip/` output is machine-local and is not included in a fresh checkout. The experiment does not establish correspondence for the upstream project, its manual module or the changelog.
