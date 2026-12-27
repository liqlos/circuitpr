# Pairwise sum

A CircuitPR Studio example. Two functions sum the low four bits of each element modulo 2³². One processes single elements, the other pairs and preserves the final element for odd lengths.

- `src/lib.rs` contains both implementations and native tests.
- `circuit.json` binds the functions to reduction models.
- `Cargo.toml` and `Cargo.lock` allow a standalone build.

Run `cargo test --locked` here. Open this directory in Studio and compare `sum_scalar` and `sum_pairs`. Removing the tail handling should produce a counterexample for an odd length. Equality checking uses Z3 and depends on correct translation of the supported Rust subset.

Archive this example after the block induction experiments are complete.
