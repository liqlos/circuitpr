# CircuitPR on ripgrep

## Question and scope

Two sources of state growth emerged. On a real rule set, tracking all matches in one automaton exceeded the budget between 104 and 105 rules. All 234 rules could be processed in blocks totaling 1.94 MiB. In a stress test, even one rule required 131,073 states left to right and only 19 in reverse. Reversing the full set of 234 rules did not suffice.

The experiment studies verification strategies. Our analyzer deliberately constructs the full deterministic finite automaton (DFA). ripgrep itself uses several pattern-processing strategies. The analyzer is what exceeds the limit.

[Experiment](lab.rs) · [Download and build](run.py) · [Results](results.txt)

## 1. A real change and its consequences

We used [issue #2745](https://github.com/BurntSushi/ripgrep/issues/2745), its [fix](https://github.com/BurntSushi/ripgrep/commit/41d3959a80570725e8c7ac887099721718ee4bc4) and the [immediate parent](https://github.com/BurntSushi/ripgrep/tree/5cc1d69c51d154b135e2581fbee8908ae306c9e3). Both revisions were built with their original `Cargo.lock`. All library tests in `globset` and `ignore` passed, 304 + 203 before and 307 + 204 after. The stock `rg --files` also ran on both.

The original report tried to exclude names with unwanted characters using one root `.gitignore` line.

~~~text
*[\<\>\:\"\/\\\|\?\*]*
~~~

The [rule parser](https://github.com/BurntSushi/ripgrep/blob/41d3959a80570725e8c7ac887099721718ee4bc4/crates/ignore/src/gitignore.rs#L531-L555) sees a literal `/` and does not prepend `**/`. In the [regex generator](https://github.com/BurntSushi/ripgrep/blob/41d3959a80570725e8c7ac887099721718ee4bc4/crates/globset/src/glob.rs#L746-L793), with `literal_separator` enabled, both stars stop at a path separator. Before the change the character class between them could consume the separator itself.

### What to show in the PR

~~~text
Input                       Before            After
foo.txt                     visible           visible
oops?.txt                   excluded          excluded
a/a                         excluded          visible
folder/bar.txt              excluded          visible
folder/sub/deep.txt         excluded          visible
folder/a?.txt               excluded          visible
~~~

These results come from the two built binaries on the same filesystem. For `folder/sub/deep.txt`, the full path does not directly match in either version. The old version excludes `folder/sub`, so traversal never reaches the file. For `folder/a?.txt`, the rule remains rooted. A developer wanting to find forbidden characters at any depth needs to assess that behavior separately. The verifier should accurately expose it.

### Why the extracted path model closes at 26 states

The model was written independently of the expression generator. Its domain is relative Unix paths with nonempty components, excluding NUL, `.`, `..` and trailing separators. Let `s` count separators, `bad` indicate any other character in the class, and `bad₁` indicate such a character in the first component.

| Observation | Before | After |
|---|---|---|
| Path directly matches | `(s = 0 ∧ bad) ∨ s = 1` | `s = 0 ∧ bad` |
| Path or an ancestor matches | `bad₁ ∨ s ≥ 1` | `bad₁` |

Expressions were taken from both revisions between parsing and insertion into `GlobSet`. The [state traversal](lab.rs#L123) advances two DFAs, a separator counter saturating at two, forbidden-character flags, current component state and ancestor results together. Equal tuples have identical transitions and results for all valid continuations. At each valid ending the four table cells are checked.

- The traversal reached a stable set of **26 states** for the extracted expressions and path model. The shortest byte-level difference, `a/a`, was reproduced on the binaries.
- All valid one-byte continuations were checked, 6,612 transitions in total. Four byte groups (separator, dot, forbidden, other) were checked for identical **next tuples** within each group. This permits 86 transitions. All 6,612 were inspected to justify grouping.
- The [native methods](lab.rs#L75) `matched` and `matched_path_or_any_parents` were called on all 1,107,052 valid paths up to length 9 over `a b ? . /` in each revision. No table discrepancy was found. Direct decisions changed for 527,940 paths and ancestor-aware decisions for 310,628. These artificial frequencies say nothing about prevalence in projects.

The traversal covers arbitrary lengths for the extracted expressions and explicit ancestor model. It trusts translation to DFAs. Optimized `GlobSet` strategy selection, pattern parsing, filesystem traversal and all Rust configurations remain outside this proof. Native runs and control cases cover selected instances. The claim concerns the specific reported rule.

## 2. Where the combined automaton fails

We used [ripgrep's .gitignore](https://github.com/BurntSushi/ripgrep/blob/41d3959a80570725e8c7ac887099721718ee4bc4/.gitignore), [rust-lang/rust rules](https://github.com/rust-lang/rust/blob/087137af9877bea8fb2762d1d50d3930e220acb5/.gitignore) and the [Visual Studio template](https://github.com/github/gitignore/blob/2dd7806f98e9d52e8568c52afe126c0721f38dcf/VisualStudio.gitignore). The last is a large external input. All three sets produced identical expression and flag sequences in both revisions. Full automata were deliberately built to measure growth. Reanalysis can instead check preservation of order, flags, expressions and shared implementation dependencies.

`regex-automata 0.4.18` uses `MatchKind::All`, start anchoring, an 8 MiB dense DFA limit and a separate 16 MiB determinization workspace limit. These are experiment budgets. Bytes below are `DFA::memory_usage()` for finished automata, excluding peak process memory. Times measure construction from extracted expressions. States reachable before end-of-input are counted separately.

| Set and active rules in original order | States | Bytes | Build |
|---|---:|---:|---:|
| ripgrep · all 18 | 314 | 86 092 | 4.5 ms |
| rust-lang/rust · all 66 | 1 405 | 386 088 | 79.9 ms |
| VS · 32 | 340 | 98 372 | 13.3 ms |
| VS · 64 | 4 995 | 2 775 076 | 590 ms |
| VS · 96 | 10 731 | 6 057 360 | 2.29 s |
| VS · 104 | 14 439 | 8 137 852 | 3.52 s |
| VS · 105 | OPEN | DFA limit exceeded | 3.62 s until stop |
| VS · all 234 | OPEN | DFA limit exceeded | 8.89 s until stop |

In the adjacent prefixes studied, [`_TeamCity*`](https://github.com/github/gitignore/blob/2dd7806f98e9d52e8568c52afe126c0721f38dcf/VisualStudio.gitignore#L166) crosses the boundary. Binary search covered 96–128. Earlier prefixes were not all enumerated. Different rule order or table sizes change the boundary.

The first 64 rules must remember whether a path is inside `bin/`, whether a name contains `.received.` and which suffixes might match. Removing rule 34 `**/[Bb]in/*` diagnostically gave 2,525 states, removing rule 43 `*.received.*` gave 2,863, and removing both gave 1,459 instead of 4,995. The solution retains all rules. Rule count alone poorly predicts cost.

### Partitioning while preserving priority

[ripgrep's code](https://github.com/BurntSushi/ripgrep/blob/41d3959a80570725e8c7ac887099721718ee4bc4/crates/ignore/src/gitignore.rs#L271-L292) returns the last matching rule with directory status considered. Split the ordered list into consecutive blocks. Each returns matching indices. Filter inapplicable directory rules, select the largest original index and inspect its `!` flag. An empty set yields no decision. The maximum of the union equals the maximum of local maxima, so a joint state for all blocks is unnecessary for this result.

1. For each block, [traverse the product](lab.rs#L199) of its DFA and the individual rule automata. Check exact matching index sets at every reachable ending and all 256 byte continuations. Both paths use the same regex translation library, so a shared translation error can remain undetected.
2. For 234 rules in 15 blocks of up to 16 rules, total DFA size was **2 036 156 bytes**. The largest block used 384 560 bytes. Construction took 191 ms and checking against individual rules 167 ms. Local products totaled 7 511 states.
3. Compare `None / Ignore / Whitelist` with the [native method](lab.rs#L232) on 473 paths as both files and directories for each set. All 2 838 comparisons agreed. Names came from the ripgrep tree and targeted extension, nested-directory and exception cases. A mutation choosing the first match changed 26 VS and 2 Rust answers, including `.vscode/extensions.json`.

In the [additional experiment](lab.rs#L466), the #2745 line was inserted into the real VS template. Of 946 path/directory pairs, 288 had one separator. Of these, 135 were already ignored by other rules, 15 explicitly allowed and 138 undecided. Inserting the line first changed the final ignore decision between revisions in 138 cases, and inserting it last changed 153. The composed result and winning rule were checked against the library. This is a combined scenario, absent from the original template.

### Choosing block size

Medians of three runs on all 234 rules. The last column collects all matches for 473 paths repeated 20 times, excluding filesystem and priority application costs.

| Rules per block | Total bytes | Build, ms | Check blocks, ms | 9 460 queries, ms |
|---:|---:|---:|---:|---:|
| 1 | 678 328 | 10.2 | n/a | 69.2 |
| 4 | 941 948 | 27.6 | 44.1 | 16.8 |
| 8 | 1 313 100 | 62.4 | 67.1 | 7.8 |
| 16 | 2 036 156 | 193.1 | 173.7 | 3.5 |
| 32 | 3 857 472 | 807.4 | 553.1 | 1.8 |

For one-off verification start with affected individual rules. For thousands of queries group frequently used rules. Larger blocks cost more to build and recheck. Width 16 demonstrates feasibility. Choose for new projects using measured construction, checking and expected query costs.

## 3. Growth in one rule

A controlled family of `*a` followed by `k` question marks was passed to the real `GlobBuilder` with `literal_separator(true)`. In a name without `/`, the byte at distance `k` from the last must be `a`. Reading forward, the decisive byte among the last `k+1` is unknown until end-of-input. Any two distinct strings over `a,b` of length `k+1` can be distinguished by appending enough characters to expose the differing byte. Thus at least `2^(k+1)` distinguishable one-pass DFA states are required in that direction.

| k | Left to right | Right to left |
|---:|---:|---:|
| 4 | 33 | 7 |
| 8 | 513 | 11 |
| 12 | 8 193 | 15 |
| 16 | 131 073 | 19 |
| 17 | OPEN at 8 MiB | 20 |
| 20 | OPEN at 8 MiB | 23 |
| 256 | not run | 259 |

States here are reachable over `a,b` before end-of-input. The reverse automaton was built from the same expression with `reverse(true)`. The [independent model](lab.rs#L353) counts `k` bytes, checks the next, and rejects separators or short inputs. All reverse transitions over 256 bytes were checked for each tested `k`. Additional concrete cases ran through stock `GlobMatcher`. Translation to the reverse automaton remains trusted.

Random access allows starting at the end. A one-way stream needs justified buffering or another algorithm. The explicit DFA lower bound does not imply exponential memory for every algorithm. A ring buffer can retain the last `k+1` bytes and a separator flag. Even reversing the full real VS automaton exceeded 8 MiB.

## 4. Implications for CircuitPR

1. Start with the observation. For #2745, query direct matching, ancestor-aware decisions and actual listing separately. Show the shortest distinguishing path and first directory where traversal stops.
2. Reuse shared behavior. When order and flags are unchanged, compare changed predicates and check whether higher-priority rules mask each difference. Check a changed winner-selection mechanism separately.
3. When the product grows, look for a justified way to compose results. Priority uses the maximum index after type filtering. Other operators need their own justification. Change direction or representation for a complex individual rule.
4. After exhausting the budget, show what remains. For example, 234 rules were split into 15 blocks, block matches checked fully at the expression level, and Rust calls checked on 946 inputs. Optimized strategy selection still needs checking for all strings. Do not assign the entire program a proven status.

The original-expression check in section 5 covers a single predicate. A remaining research question is how to compare each specialized `GlobSet` path (literal, extension, basename, regex) against the original expression. The experiments here connect selected proofs and executable code through tests.

## Reproduction

On Unix with Python 3, GitHub CLI access to public repositories, `tar`, Cargo and Rust 1.96+, run `python3 -u run.py` here. Initial setup needs GitHub and crates.io. Versions are pinned in [run.py](run.py). The saved run used macOS arm64 and rustc 1.100.1. Timing varies by machine. Values outside the median table are individual measurements. `OPEN` at the limit is expected in control experiments. Unexpected discrepancies stop the checker.

Stock tests and CLI run on unchanged sources. A [separate copy](run.py#L77) of `ignore` prints the expression and two flags when tracing is enabled. API comparisons run without printing. The checker uses additional `regex-automata` features to build dense DFAs. This experiment has no general Rust importer, generator or CircuitPR UI.

`work/` holds two archives and source trees, builds, extracted expressions, test paths and intermediate logs. These can be removed after inspection and regenerated by the script. Reproduction needs `run.py` and `lab.rs`. Keep `results.txt` and this report for comparison. Archive the experiment after its conclusions have been transferred and repeat measurements are complete.

## 5. Checking original Rust in CircuitPR

The [reproducible experiment](../../apps/circuit/tests/ripgrep.rs) uses local `work/base` and `work/head` trees. From the CircuitPR root run

~~~sh
cargo test -p circuit --test ripgrep -- --ignored
~~~

Both trees, `rustc` and Z3 are required. Explicit execution fails if a tree or solver is missing. Set `CIRCUIT_Z3` for the solver path. This experiment makes no network requests and does not build the ripgrep Cargo projects.

### Allowed group-name bytes

In both revisions the private `matcher::interpolate::is_valid_cap_letter` accepts `&u8`. An independent model specifies three ASCII ranges and underscore. CircuitPR extracts the body, compares it with the model using Z3 and returns `PROVED` for both revisions. The test separately compiles the exact function fragment using `rustc` and compares source, model and extraction on all 256 bytes. The immutable reference is represented by a byte value in the model.

In the control copy underscore is replaced by hyphen. Verification returns `REFUTED` with a reproduced difference. The separately compiled mutation agrees with extraction on all 256 bytes. The two differing inputs are `-` and `_`. Original ripgrep sources remain unchanged.

### Where the proof ends

`find_cap_ref` in the same file checks a prefix, brackets and name, then parses the group number. Extraction leaves the function opaque. The first boundary is its `&[u8]` parameter and `Option<CaptureRef>` return. Further work requires bounds-checked indexing, a `get` loop, UTF-8 conversion and number parsing. Verifying one predicate does not establish the entire parser.

The test separately compiles the exact `CaptureRef`, `Ref`, `find_cap_ref` and `is_valid_cap_letter` definitions and compares them with an independent parser. It checks 131 593 inputs, including all two-byte strings, all two-byte combinations after `$`, bracket cases and `u32` boundaries. This is a finite sample. There is no proof for all lengths yet. Both native runs use isolated fragments and do not establish behavior of the full ripgrep build.
