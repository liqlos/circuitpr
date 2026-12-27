# Rust compiler integration

The driver is a separate Cargo workspace. The CLI and textual MIR importer build without it. The driver uses unstable `rustc_private` APIs, tested with rustc 1.100.1 on macOS arm64. Install the matching `rustc-dev` component. Rebuild after changing toolchains. The driver checks `rustc -vV` at startup. The build script limits `RUSTC_BOOTSTRAP` to the driver crate.

## Local checks

Run from the repository root. The Python tests compile small fixtures and skip if the driver is missing. Check for skips. The CLI example and native tests require a trusted build and Z3 for symbolic checks.

```sh
rustup component add rustc-dev
compiler/build.sh
python3 -B -m unittest discover -s compiler -v
cargo build --release --locked -p circuit
export CIRCUIT_RUSTC="$PWD/compiler/target/release/circuit-rustc"
target/release/circuit -C examples/payouts verify --mir --strict --json
cargo test --test native -- --include-ignored
```

With `CIRCUIT_RUSTC` set, Cargo invokes the driver through `RUSTC_WORKSPACE_WRAPPER`. Missing definition output fails the build. Check `compiled.rustc_definitions` in the report. For the entry node, verification checks a unique definition, source file, byte offset of the name and, for free functions, the crate path. This distinguishes active definitions under `cfg`. Macro expansions and ambiguous matches stay open. Diagram verification still uses the textual MIR importer and solver. Rust does not guarantee a stable format for that text. Unset `CIRCUIT_RUSTC` to use the original path.

## Compare two builds

From a trusted project with the absolute driver path exported, run this separately for each revision. A fresh target directory forces Cargo to invoke rustc.

```sh
out=$(mktemp -d)
CIRCUIT_FACTS="$out" RUSTC_WORKSPACE_WRAPPER="$CIRCUIT_RUSTC" \
  cargo check --locked --lib --target-dir "$out/target"
```

Use JSONL only from successful builds. Keep each build's fact files together in a separate directory and match Cargo settings and flags across revisions. The single-function CLI in `scalar.py` currently expects every record to have a `path`. It raises `KeyError` on files containing external definitions. Use the [matrix runner](../pr-lab/workflow/README.md#rustc) for those files. To inspect a witness from the checked-in run without rebuilding, run this from the repository root.

```sh
python3 - <<'PYTHON'
import json
with open("pr-lab/workflow/composition.json") as f:
    rows = json.load(f)["results"]
print(next(r for r in rows if r["function"] == "byte_to_bcd2")["evidence"][0])
PYTHON
```

In [after_analysis](src/main.rs), the driver reads optimized MIR, types, DefPathHash, source positions, calls and drops. It attempts to resolve each instance in the definition's environment. Resolution alone says nothing about side effects. The `body` fingerprint helps select candidates. Matching fingerprints cannot establish equality. For an async function the entry describes future construction.

The [typed exporter](src/scalar.rs) emits `program` directly from MIR. The [interpreter](scalar.py) compares return values over finite domains, including supported loops. Supported values include booleans, integers up to 64 bits, tuples, fieldless enums and shared reads of such enums. Enum variants correspond by name within a type. This says nothing about ABI or bit representation. Results assume valid Rust execution under this build and a correct translator and interpreter.

| Status | Evidence |
| --- | --- |
| `equal` | Complete traversal of the domain with matching results |
| `different` | A shared input and two observed results |
| `unknown` | Incompatible types, unsupported MIR, failed assertion, unfinished traversal or timeout |

## Direct calls and reuse

For direct calls without substitutions the driver requests a concrete instance and looks up its MIR. It follows supported bodies recursively, deduplicating by DefPathHash. It emits translatable dependency bodies from crate metadata as separate records marked `external`.

[Context.apply](composition.py) evaluates a callee on demand. It caches a normal return under the definition and concrete argument values for one build. Each revision has its own table. Exhausting the caller's domain checks the helper inputs reached during that traversal. A new input still requires evaluation. These tables live in memory for the analysis of a PR. No general contract is inferred or persisted across builds.

Missing bodies, repeated active obligations, panics and unsupported effects leave the comparison open. The [external summary test](test_scalar.py) compares `u8::abs_diff` against a local calculation on all 256 inputs, exercises reuse, removes a body and changes a result. The separate dependency walk in `obligations` is diagnostic only.

The driver target directory can be discarded after the experiment and rebuilt from source.
