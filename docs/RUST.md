# Rust verification reference

These commands assume the built `circuit` binary is on PATH. Follow the [developer guide](GUIDE.md) for setup. Run builds and native checks only on trusted projects.

## Action order

The [USB write example](demos/write-back-change.html) shows paths after a missing `?`. Follow a step to its Rust line or pause at an await. With a project that has no `circuit.json`, adapt the method and file below.

```sh
circuit -C /path/to/repo lift --trace --entry 'src/cache.rs#SectorCache::write_back' --out /path/to/repo/circuit.json
circuit -C /path/to/repo verify --strict --html paths.html
circuit -C /path/to/repo run --entry SectorCache::write_back --inputs '["yes","pending","ready","residual"]'
```

A `trace` node has `behavior.states` with entry index 0. States contain action kinds, labels and transitions by outcome. [An independent USB rule](../research/workflow/real_rust.py) illustrates the format. Comparison ignores numbering and equivalent splits of continuations. Both sides receive the same external outcomes. This checks explicit steps only. It leaves values, feasibility, callee bodies, panic, cancellation and destructors unresolved. An unmodeled macro on a reachable branch leaves it open.

## Computed values

<a id="compiler-identity"></a>

**Ordinary `verify --mir` works without `rustc-dev`.** It reads Cargo's textual MIR. The [optional compiler driver](../compiler/README.md) adds definition checks and provides typed data for the separate revision experiment. To prove standard `min` and `max` calls, build it with `compiler/build.sh` and export `CIRCUIT_RUSTC="$PWD/compiler/target/release/circuit-rustc"` from the repository root. Missing or ambiguous evidence leaves the proof open.

For a trusted Ratatui checkout without a saved model, try the following.

```sh
circuit -C /path/to/ratatui lift --mir --package ratatui-core --overflow checked \
  --entry layout::rect::Rect::new --entry layout::rect::Rect::right --entry layout::rect::Rect::resize \
  --out /path/to/ratatui/circuit.json
circuit -C /path/to/ratatui verify --mir --package ratatui-core --overflow checked --strict --html rect.html
```

Match the profile, features, overflow mode and target to the intended build. Fields such as `self.x` and `size.width` describe inputs. Outputs such as `result.x` specify returned field names, types and order. For by-value structs the importer checks field origins, reads, writes, calls and destruction. Local structs with named scalar fields and direct public re-exports are supported. Unknown bodies remain `opaque`.

Set `CARGO_BUILD_TARGET` to select a target. The report derives `compiled.target` from the [Cargo output path](https://doc.rust-lang.org/cargo/reference/build-cache.html) or the host in `rustc -Vv`. The target participates in model identity, cache checks and replay. Recheck without `--resume` if a report lacks the right target. Native execution requires the host target.

An `observe` expression can compare a property of named outputs independently. For the [inner rectangle](demos/rect-inner.html), this fragment compares area even when coordinates differ.

```json
"observe": {
  "Area": {
    "op": "mul_exact",
    "args": [
      {"op": "cast:u32", "args": ["result.width"]},
      {"op": "cast:u32", "args": ["result.height"]}
    ]
  }
}
```

Both sides must produce the same observation on every input. Failure to return or a timeout leaves the property open. Inspect `checks[].observables` or select the observation in the report. Strict mode still requires the entire result to match. A model extracted from the code is a regression baseline. See [the Ratatui experiment](../research/workflow/README.md#full-library-experiment) for independently written rules.

## Rust state transitions

For supported methods with one `&mut self`, input fields describe the initial state. Outputs include `panicked`, an optional `result` and all `next.*` fields in declaration order. Writes before a failed assertion or overflow remain visible. On panic the zero or false result is a placeholder. In a `rustc-mir-state` report, `proof.safety` concerns evaluating the modeled transition. Read `panicked` for a Rust panic.

Standard scalar `Option` uses `variant.is_some` and `variant.some`. Standard scalar `Result` uses `variant.is_ok`, `variant.ok` and `variant.err`. Unit payloads are omitted. Inactive payloads are zero or false internally and displayed as a dash. Variant outputs come between the panic flag and the new state. Widening a `u8` or `u16` to [usize](https://doc.rust-lang.org/reference/types/numeric.html#machine-dependent-integer-types) is exact. `variant.some_usize` stores it in a `u64`. General word-sized arithmetic needs the target width.

The importer handles some `Option` early returns after checked integer addition, subtraction and multiplication. In `self.count = self.count.checked_sub(amount)?;`, None preserves the counter and earlier writes. Binding uses the source operator, type and MIR. Ambiguous trait implementations, arbitrary enums, general error conversion through `From` and external effects can remain open. See [path growth](../research/workflow/README.md#early-return-and-path-growth).

`verify --mir --strict` compares transitions over input field values. `explore` checks reachability from a given modeled constructor under permitted sequential calls. For the [USB queue](../research/workflow/README.md#usb-state-transitions) with a diagram already in place, run

```sh
circuit -C /path/to/queue explore --from queue::TxQueue::new \
  --step queue::TxQueue::enqueue --step queue::TxQueue::complete --overflow checked
```

Supply concrete arguments with `--step 'Counter::push={"amount":3}'`. Repeat for each allowed alternative. The model supplies `self`. Check the no-argument constructor separately. Exploration assumes no external writes and ends a path on panic. Additional mutable references, opaque calls and cleanup can leave it open.

In `check.evidence`, `path` is a shortest divergent sequence, `states` counts state classes and `transitions` counts comparisons. When Z3 justifies merging states, `omitted_from_key` lists omitted fields. The full output is compared at every step. Use `--concrete` to disable merging. Exit codes are 0 for agreement within scope, 1 for a reachable difference, 2 for command failure and 3 for open.
