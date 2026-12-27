# CircuitPR on ripgrep

This experiment tests how to verify a change to a real ignore rule when a full deterministic finite automaton (DFA) becomes too large. The analyzer deliberately builds full DFAs. ripgrep uses several matching strategies.

For [issue #2745](https://github.com/BurntSushi/ripgrep/issues/2745), a 26-state model explains the change. On a separate set of 234 rules, partitioning reduced the automaton cost while preserving priority. A single stress-test rule still required 131,073 forward states and 19 reverse states.

[Experiment](lab.rs) · [Download and build](run.py) · [Results](results.txt)

## The changed rule

We built the [fix](https://github.com/BurntSushi/ripgrep/commit/41d3959a80570725e8c7ac887099721718ee4bc4) and its [parent](https://github.com/BurntSushi/ripgrep/tree/5cc1d69c51d154b135e2581fbee8908ae306c9e3) with their original Cargo.lock. All globset and ignore library tests passed, 304 + 203 before and 307 + 204 after. We also ran the stock CLI.

The reported root .gitignore rule was

~~~text
*[\<\>\:\"\/\\\|\?\*]*
~~~

The [parser](https://github.com/BurntSushi/ripgrep/blob/41d3959a80570725e8c7ac887099721718ee4bc4/crates/ignore/src/gitignore.rs#L531-L555) sees the literal slash and does not prepend `**/`. In the [regex generator](https://github.com/BurntSushi/ripgrep/blob/41d3959a80570725e8c7ac887099721718ee4bc4/crates/globset/src/glob.rs#L746-L793), stars stop at separators with `literal_separator` enabled. Before the fix, the character class could consume a separator.

| Input | Before | After |
|---|---|---|
| foo.txt | visible | visible |
| oops?.txt | excluded | excluded |
| a/a | excluded | visible |
| folder/bar.txt | excluded | visible |
| folder/sub/deep.txt | excluded | visible |
| folder/a?.txt | excluded | visible |

These are CLI listings on the same filesystem. For `folder/sub/deep.txt`, neither version directly matches the full path. The old version excludes `folder/sub` and never reaches the file. The rule remains rooted, so a developer wanting to exclude forbidden characters at any depth must assess that behavior separately.

### What the model checks

For relative Unix paths with nonempty components, excluding NUL, `.`, `..` and trailing separators, let `s` count separators, `bad` denote any other character in the class, and `bad₁` denote such a character in the first component.

| Observation | Before | After |
|---|---|---|
| Path directly matches | `(s = 0 ∧ bad) ∨ s = 1` | `s = 0 ∧ bad` |
| Path or an ancestor matches | `bad₁ ∨ s ≥ 1` | `bad₁` |

We wrote the model independently of the expression generator. The [traversal](lab.rs#L123) advances the extracted DFAs, separator count capped at two, character flags, component state and ancestor results. Equal tuples have equal transitions and results for all valid continuations. At each valid ending it checks the table.

- The traversal reached **26 states**. The shortest difference, `a/a`, reproduced on the binaries.
- All 6,612 valid one-byte transitions were checked. Four byte groups had identical next tuples within each group, allowing 86 transitions to represent them.
- The [native methods](lab.rs#L75) agreed with the table on all 1,107,052 valid paths up to length 9 over `a b ? . /` in each revision. Direct decisions changed for 527,940 paths and ancestor-aware decisions for 310,628. These frequencies do not estimate real-world prevalence.

The traversal covers arbitrary lengths for the extracted expressions and explicit ancestor model. It trusts translation to DFAs. Parsing, optimized GlobSet strategy selection, filesystem traversal and other Rust configurations remain outside the proof.

## Combined automaton growth

Inputs were [ripgrep](https://github.com/BurntSushi/ripgrep/blob/41d3959a80570725e8c7ac887099721718ee4bc4/.gitignore), [Rust](https://github.com/rust-lang/rust/blob/087137af9877bea8fb2762d1d50d3930e220acb5/.gitignore) and the [Visual Studio template](https://github.com/github/gitignore/blob/2dd7806f98e9d52e8568c52afe126c0721f38dcf/VisualStudio.gitignore). Their expression and flag sequences were identical across revisions. The analyzer builds full DFAs using regex-automata 0.4.18, `MatchKind::All`, start anchoring, an 8 MiB DFA limit and a 16 MiB workspace limit. These are experiment budgets. Bytes measure finished DFA memory, excluding peak process memory.

| Rules in original order | States | Bytes | Build |
|---|---:|---:|---:|
| ripgrep · 18 | 314 | 86 092 | 4.5 ms |
| Rust · 66 | 1 405 | 386 088 | 79.9 ms |
| VS · 32 | 340 | 98 372 | 13.3 ms |
| VS · 64 | 4 995 | 2 775 076 | 590 ms |
| VS · 96 | 10 731 | 6 057 360 | 2.29 s |
| VS · 104 | 14 439 | 8 137 852 | 3.52 s |
| VS · 105 | OPEN | DFA limit exceeded | 3.62 s until stop |
| VS · 234 | OPEN | DFA limit exceeded | 8.89 s until stop |

In the adjacent prefixes studied, [`_TeamCity*`](https://github.com/github/gitignore/blob/2dd7806f98e9d52e8568c52afe126c0721f38dcf/VisualStudio.gitignore#L166) crosses the boundary. Binary search covered 96–128. Earlier prefixes were not all enumerated. Rule order and table sizes can change the boundary.

Removing `**/[Bb]in/*` from the first 64 rules gave 2,525 states, removing `*.received.*` gave 2,863, and removing both gave 1,459. These diagnostic removals identify interactions. The partitioned method retains all rules.

### Preserve priority across blocks

[ripgrep](https://github.com/BurntSushi/ripgrep/blob/41d3959a80570725e8c7ac887099721718ee4bc4/crates/ignore/src/gitignore.rs#L271-L292) returns the last matching rule after filtering by directory status. Split the ordered list into consecutive blocks, collect matching indices, filter inapplicable rules and select the largest original index. Its `!` flag determines the decision. An empty set yields no decision. The maximum of the union equals the maximum of local maxima.

The [block traversal](lab.rs#L199) checks exact matching index sets against individual rule automata at every reachable ending and all byte continuations. Both paths share the regex translator, so a translation error can remain undetected. For 234 rules in 15 blocks of up to 16, total size was **2 036 156 bytes**, largest block 384 560 bytes. Local products totaled 7 511 states.

The [native comparison](lab.rs#L232) agreed on all 2 838 decisions for 473 paths treated as files and directories across the three sets. Choosing the first match instead changed 26 VS and 2 Rust answers, including `.vscode/extensions.json`.

In the [combined scenario](lab.rs#L466), we inserted the #2745 rule into the VS template. Of 946 path/directory pairs, 288 had one separator. Other rules ignored 135, explicitly allowed 15 and left 138 undecided. Inserting first changed 138 final decisions between revisions, inserting last changed 153. The library confirmed the winning rule and composed result. This scenario was absent from the original template.

### Block size

Medians of three runs on all 234 rules. Queries collect matches for 473 paths repeated 20 times, excluding filesystem and priority application costs.

| Rules per block | Total bytes | Build, ms | Check blocks, ms | 9 460 queries, ms |
|---:|---:|---:|---:|---:|
| 1 | 678 328 | 10.2 | n/a | 69.2 |
| 4 | 941 948 | 27.6 | 44.1 | 16.8 |
| 8 | 1 313 100 | 62.4 | 67.1 | 7.8 |
| 16 | 2 036 156 | 193.1 | 173.7 | 3.5 |
| 32 | 3 857 472 | 807.4 | 553.1 | 1.8 |

Larger blocks cost more to build and check. Choose using measured construction, checking and expected query costs. For one-off checks, start with affected individual rules.

## Growth in one rule

A controlled family of `*a` followed by `k` question marks was passed to GlobBuilder with `literal_separator(true)`. In a name without a slash, the byte at distance `k` from the last must be `a`. Any two distinct strings over `a,b` of length `k+1` can be distinguished by appending enough characters to expose the differing byte. A forward DFA needs at least `2^(k+1)` distinguishable states.

| k | Left to right | Right to left |
|---:|---:|---:|
| 4 | 33 | 7 |
| 8 | 513 | 11 |
| 12 | 8 193 | 15 |
| 16 | 131 073 | 19 |
| 17 | OPEN at 8 MiB | 20 |
| 20 | OPEN at 8 MiB | 23 |
| 256 | not run | 259 |

Counts include states reachable over `a,b` before end-of-input. The reverse DFA used the same expression with `reverse(true)`. The [independent model](lab.rs#L353) counts bytes, checks the next byte and rejects separators or short inputs. All reverse transitions over 256 bytes were checked for each tested `k`. Additional cases ran through stock GlobMatcher. Translation remains trusted.

Random access permits starting at the end. A one-way stream can retain the last `k+1` bytes in a ring buffer and track a separator flag. Even reversing the full VS automaton exceeded 8 MiB.

## Implications for CircuitPR

Show direct matching, ancestor decisions and actual listing separately. Reuse unchanged expressions and flags, then check whether higher-priority rules mask differences. Check winner selection separately. When the product grows, justify the composition operator or change the representation. Report what remains open. The specialized literal, extension, basename and regex paths in GlobSet still need comparison with the original expressions for all strings.

## Reproduction

On Unix, with Python 3, GitHub CLI access to public repositories, tar, Cargo and Rust 1.96+, run `python3 -u run.py` here. Initial setup needs GitHub and crates.io. [run.py](run.py) pins versions. The saved run used macOS arm64 and rustc 1.100.1. Times vary by machine. Except for the median table, timings are individual measurements. OPEN at the limit is expected. Unexpected discrepancies stop the checker.

The [separate copy](run.py#L77) of ignore prints the expression and two flags when tracing is enabled. Stock tests and CLI run on unchanged sources. API comparisons run without printing. The checker adds regex-automata features for dense DFAs. `work/` holds downloaded trees, builds, expressions and logs. The script can regenerate them. Keep [results.txt](results.txt) for comparison.

### Check original Rust in CircuitPR

The [test](../../apps/circuit/tests/ripgrep.rs) uses local `work/base` and `work/head` trees. From the CircuitPR root run

~~~sh
cargo test -p circuit --test ripgrep -- --ignored
~~~

Both trees, rustc and Z3 are required. Set `CIRCUIT_Z3` for the solver path. The test makes no network requests and does not build the ripgrep Cargo projects.

CircuitPR extracts `is_valid_cap_letter` from both revisions and proves it against an independent ASCII-range and underscore model. A separate native compilation compares source, model and extraction on all 256 bytes. The control replaces underscore with hyphen. Verification returns REFUTED and native comparison confirms differences on `-` and `_`.

The caller `find_cap_ref` remains opaque to extraction. Its `&[u8]` parameter and `Option<CaptureRef>` return require bounds-checked indexing, a get loop, UTF-8 conversion and number parsing. A separate native test compiles the exact definitions and compares an independent parser on 131 593 inputs, including two-byte strings, bracket cases and u32 boundaries. This finite sample does not prove all lengths or the full ripgrep build.
