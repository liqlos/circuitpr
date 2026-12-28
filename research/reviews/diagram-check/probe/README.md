# Rust statement probe

This standalone tool inserts trace messages into selected Rust functions using
source offsets from syn. It writes a separate source file and a JSON inventory.
The original file is left unchanged.

Build and run from the repository root.

```sh
cargo build --offline --manifest-path research/reviews/diagram-check/probe/Cargo.toml
research/reviews/diagram-check/probe/target/debug/probe input.rs instrumented.rs inventory.json function_name
```

Pass additional unqualified function names to select more functions. All
matching free functions, implementation methods and trait default methods are
selected. Test functions, functions in `#[cfg(test)]` modules, and const
functions are skipped. The probe traces statements in nested blocks, including
tail expressions. It does not expand macros or enter closures, async blocks,
const blocks, or nested items. Trace lines are written to standard error as
`CPR:<id>`. Inventory entries contain the ID, one-based source line and
character column, function name, function start and end lines, and original
statement text. IDs are unique within the input file. Statements removed by
conditional compilation may still appear in the inventory.

For direct match arms, pass `--arms` before the function names. This also
traces direct return, break, continue, call and literal expressions by wrapping
them in blocks. Other expressions remain untouched. Wrapping calls can affect
temporary lifetimes, so compile and compare the instrumented program with the
original for the cases under study.

Run the regression checks with
`cargo test --offline --manifest-path research/reviews/diagram-check/probe/Cargo.toml`.
