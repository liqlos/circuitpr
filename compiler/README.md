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

Build the driver again after source or toolchain changes and export `CIRCUIT_RUSTC` as shown above before checking standard `min` and `max` calls. Their proofs require matching driver definition evidence. Missing or ambiguous evidence leaves the obligation open.

With `CIRCUIT_RUSTC` set, Cargo invokes the driver through `RUSTC_WORKSPACE_WRAPPER`. Missing definition output fails the build. Check `compiled.rustc_definitions` in the report. For the entry node, verification checks a unique definition, source file, byte offset of the name and, for free functions, the crate path. This distinguishes active definitions under `cfg`. Macro expansions and ambiguous matches stay open. Diagram verification still uses the textual MIR importer and solver. Rust does not guarantee a stable format for that text. Unset `CIRCUIT_RUSTC` to use the original path.

## Compare two builds

From a trusted project with the absolute driver path exported, run this separately for each revision. A fresh target directory forces Cargo to invoke rustc.

```sh
out=$(mktemp -d)
CIRCUIT_FACTS="$out" RUSTC_WORKSPACE_WRAPPER="$CIRCUIT_RUSTC" \
  cargo check --locked --lib --target-dir "$out/target"
```

Use JSONL only from successful builds. Keep each build's fact files together in a separate directory and match Cargo settings and flags across revisions. The single-function CLI in `scalar.py` currently expects every record to have a `path`. It raises `KeyError` on files containing external definitions. Use the [matrix runner](../research/compiler/README.md) for those files. To inspect a witness from the checked-in run without rebuilding, run this from the repository root.

```sh
python3 - <<'PYTHON'
import json
with open("research/compiler/composition.json") as f:
    rows = json.load(f)["results"]
print(next(r for r in rows if r["function"] == "byte_to_bcd2")["evidence"][0])
PYTHON
```

In [after_analysis](src/main.rs), the driver reads optimized MIR, types, DefPathHash, source positions, calls and drops. It attempts to resolve each instance in the definition's environment. Resolution alone says nothing about side effects. The `body` fingerprint helps select candidates. Matching fingerprints cannot establish equality. For an async function the entry describes future construction.

Each local JSONL row also contains `unsupported`. It is `null` for a supported program; otherwise it describes the first failed lowering stage, operation and MIR block/statement location. The existing `program` field remains `null` on failure, so older readers continue to work. Archived rows without `unsupported` are labelled `legacy` by the measurement script rather than assigned a guessed cause. External dependency rows use the same `program` and `unsupported` fields, including failed external bodies.

### Domains and assumptions

The [typed exporter](src/scalar.rs) emits `program` directly from MIR. The [interpreter](scalar.py) compares return values over finite domains, including supported loops. Supported values include booleans, integers up to 64 bits, tuples, fieldless enums and shared reads of such values. Shared references to supported values are supported as inputs and temporary shared reads. Reference returns and mutable references remain unsupported because alias provenance is not modeled; call destinations containing references are rejected as well. Enum variants correspond by name within a type. A destructor-free struct token is supported only when its fields are recursively inhabited tokens and rustc proves a zero-sized layout for a monomorphic type; `PhantomData<T>` is handled as an always-inhabited ZST, including for generic `T`. External ADT identities include stable crate and definition hashes plus lifetime-erased type arguments; local ADT identities retain crate and ADT paths so the same source types remain comparable across revisions. Token identities also include recursively exported field shapes. Distinct token, record and atomic types are not collapsed. Legacy rows without token field evidence are incomplete and produce `unknown` rather than an inferred equality. Token aggregates and field projections remain unsupported. A separate record shape supports monomorphic, destructor-free structs, including concrete generic arguments, when rustc reports no niche for the lifetime-erased type and every field has a supported shape. Parameterized types with unresolved type parameters remain unsupported. Record aggregates and field projections use a product domain and remain subject to the comparison time budget.

**Atomics.** A shared reference to the diagnostic-item core `Atomic` with a scalar value is supported with its stable identity and the finite domain of that value. The driver supplies identity summaries for `Atomic::load` and `Atomic::new`; external bodies for `store` and fetch operations remain unsupported because their raw-pointer/UnsafeCell MIR and effects are not modeled. The load summary requires the exact core `Ordering` diagnostic-item signature, returns the atomic value for `Relaxed`, `Acquire` and `SeqCst`, and preserves panic outcomes for `Release` and `AcqRel`; unexpected signatures fail closed. Atomic loads retain external and panic effects and do not participate in either local or shared proof reuse, including through callers. Comparisons involving atomic inputs or loads return an overall `unknown` with a bounded return-value finding. The finding assumes every load observes the fixed input value and ignores ordering and synchronization effects. It cannot establish concurrent equivalence. This says nothing about ABI, bit representation or reference identity.

**Strings.** The experiment enumerates shared `&str` inputs over the alphabet `a` and `b` with length at most two, giving seven logical values. The driver exports this shape only for shared string references; the interpreter enumerates the same values and rejects incomplete, malformed or oversized shapes. Agreement on this sample leaves the general result `unknown`, even for nested fields. The bounded finding records the alphabet and maximum length. A concrete string counterexample establishes a difference unless additional assumptions, such as a frozen atomic value, are needed. Dereference, reference returns and general string operations remain unsupported unless a separate guarded summary is supplied. Exact core `str::len` and `str::is_empty` have guarded identity summaries over the same seven values; their empty effect lists allow them to participate in opt-in shared proof reuse after environment and dependency checks. Other external string bodies, such as `str::as_bytes`, remain unsupported and do not participate. Exact core `str::starts_with`, `str::ends_with` and `str::contains` are lowered as inline bounded predicate terms only when every non-lifetime substitution is a shared `&str`; other pattern types remain call diagnostics. These inline terms do not require an external body or a shared-cache entry. The focused tests check interpreter comparison, shared reuse and native execution.

Results assume valid Rust execution under this build and a correct translator and interpreter.

| Status | Evidence |
| --- | --- |
| `equal` | Complete traversal of the domain with matching results |
| `different` | A shared input and two observed results |
| `unknown` | Incompatible types, unsupported MIR, failed assertion, restricted domain or effects, unfinished traversal or timeout |

## Direct calls and reuse

For direct calls with no substitutions or lifetime-only substitutions the driver requests a concrete instance and looks up its MIR. Type and const substitutions remain unsupported and are reported as call diagnostics. It follows supported bodies recursively, deduplicating by DefPathHash. It emits translatable dependency bodies from crate metadata as separate records marked `external`. For a custom cross-crate fixture, compile the dependency as an rlib with `-Zalways-encode-mir`; a metadata-only `.rmeta` can leave the caller with an unavailable body even when the dependency source is available.

[Context.apply](composition.py) evaluates a callee on demand. It caches a normal return under the definition and concrete argument values for one build. Each revision has its own table. Exhausting the caller's domain checks the helper inputs reached during that traversal. A new input still requires evaluation. These tables live in memory for the analysis of a PR. No general contract is inferred or persisted across builds.

Each successful driver compilation writes a `circuit-environment-*.json` envelope or fails compilation. It records a schema version, crate, Cargo features, enabled language features, the complete cfg set, target, rustc version, a fingerprint of the driver executable and a fingerprint of rustc's tracked options. When a shared cache is requested, `Context` matches every local JSONL compilation to its envelope by the crate/PID filename, rejects missing or mismatched metadata, and canonicalizes envelope order before fingerprinting. An explicit `environment` mapping can still be supplied for synthetic tests; its `features`, `language_features`, `cfg`, `target`, `rustc`, `driver` and `options` fields are required lists of strings. Missing, malformed or incomplete metadata disables shared reuse rather than guessing at equivalence.

The optional shared `cache` dictionary is a cross-build experiment. The cache key contains a SHA-256 fingerprint of the loaded environment, the definition and arguments, and a recursive fingerprint of the exported program and its supported dependencies. External rows now include their body fingerprint, inputs, result, calls, drops and an explicit effect list. Only a supported external row with an empty effect list and complete recursive dependencies participates in shared reuse. External calls, drops, async results, panics, indirect calls, unavailable bodies and unsupported programs disable that row. Panics, timeouts and other failed executions are not stored. `cache_hits` counts shared hits, while `reused` remains the existing per-build counter.

Missing bodies, repeated active obligations, panics and unsupported effects leave the comparison open. The [external summary test](test_scalar.py) compares `u8::abs_diff` against a local calculation on all 256 inputs, exercises clean and warm shared reuse, checks the driver envelope, rejects external effects and removes metadata. The [cross-build test](test_scalar.py) checks a positive reuse between identical independent compilations, direct and nested dependency changes, every environment field, wrong types and missing metadata. A separate test checks that panics and timeouts are not cached. The matrix reader accepts `--shared-cache` to use the same opt-in cache across archived builds; without matching driver envelopes it silently performs no shared reuse. This remains a bounded normal-return experiment, not a general cross-build proof contract. The separate dependency walk in `obligations` is diagnostic only.

The driver target directory can be discarded after the experiment and rebuilt from source.
