# Does the branch view help a model reviewer?

December 2026 pilot. Keep the protocol and scores together until superseded by a replication. This measures reasoning about selected changes. Human adoption, review time and merge decisions remain untested.

## Results

No observed advantage for the static branch view. [All 72 responses and marks](answers.json) include the nine excluded answers. Each bit corresponds to one criterion below. Sessions run0–8 answered directed questions and open0–5 reviewed without hints.

| Review material | Directed full | Points | Open full | Points |
|---|---:|---:|---:|---:|
| Diff | 15/15 | 45/45 | 2/6 | 11/18 |
| Diff and text | 15/15 | 45/45 | 2/6 | 12/18 |
| Diff and branch view | 14/15 | 43/45 | 2/6 | 11/18 |

The sole directed miss was a SmallVec answer in the visual arm that counted five remaining bytes instead of four and omitted the pre-write rejection. A single miss cannot establish harm. In open review all six readers got Ruff right. All identified the SmallVec format break, but none spelled out both a silently wrong item and leftover bytes. The one-point text advantage reflects whether the answer explicitly said rejection happened before output. These are strict completeness scores. A partial answer may still help a maintainer.

All six open reviews gave an impossible Tokio example involving partial acquisition. That path already holds the lock before the counter update. The actual risk involves a queued full acquisition. The post-change view shows the refund clearly but puts the acquisition loop in one long expression. Neither supplement establishes a feasible schedule. In SmallVec the selected writer view cannot show the reader consuming part of the old prefix as data.

Do not expand the diagram on the strength of this pilot. First test whether a replayable witness helps on unseen reviews where a plausible trace is wrong. Compare the same witness in plain text and in the view. Measure mistakes and checking time with maintainers. The pilot used static images, flattened labels, selected implementation diffs and one model family. It did not test interactive navigation, proof-backed examples, full PR decisions or code generation.

## Protocol frozen before responses

Nine independent GPT-6 Luna Low sessions. Each sees each implementation diff once, in shuffled order (Python Random seed 2812). For session j starting at zero and case index i in [questions.json](questions.json) order, (i+j) mod 3 selects diff alone, diff plus flattened branch text, or diff plus a screenshot of the same post-change branch view. Three reads per cell. No PR title, discussion, new tests, external lookup or execution. Production comments stay. Ask for a trace, an unchanged control and any limits. One static focus per PR. Color and indentation belong to the visual treatment. Neither supplement is a proof.

Score each of the following three checks independently as 0 or 1. Primary outcome is all three with no material contradiction. Secondary is points. Score anonymized answers before decoding. Compare by case, look for regressions and ceiling effects. Six purposively selected PRs are the unit of generalization. Repeated model outputs are correlated.

| Case and branch focus | 1 | 2 | 3 |
|---|---|---|---|
| Tokio 8935 poll_acquire | Closed branch would refund shifted positive count and still fail | Partial path locks before CAS, full success returns directly | Close uses same lock and closed bit, no demonstrated reachable refund under given assumptions |
| itertools 1112 size_hint | Valid asymmetric near-max witness | Old checked panic and unchecked wrap to zero | New MAX and None |
| Arrow 12484 try_new | Valid concrete present all-valid bitmap | Both gates reject before and allow after | Actual null still rejected |
| Arrow 12876 shrink_to_fit | Nonempty aligned view on weaker standard allocation | Delegation becomes early return without claiming guaranteed relocation | Empty or adequate alignment still delegates |
| SmallVec 925 serialize | Correct eight-byte LE length and payload | Four-byte reader consumes zero as item, four bytes left | Above u32 max rejected before writing |
| Ruff 32154 PrintQueue::pop | Reachable consecutive exhausted slices above live item | Old peek and pop miss, new find item, explain Fits fallback | Group end tolerated during measurement, nested suffix debug assertion only |

Do not infer benefit from a tie. A consistent advantage over both controls would justify a larger study. Otherwise inspect errors before investing further in presentation.

## Amendments before decoding

The initial key for Tokio is unsound. Full success returns immediately only when unqueued. A repoll can read a pending need, pause while two releases first satisfy the waiter and then put a spare permit in the counter, and CAS the spare based on its stale need. Close can now win the lock. The upstream Loom test uses two releases. Exclude Tokio from the primary comparison. Retain its original marks for audit only. The other five tasks have 44/45 full answers before decoding. The SmallVec grader correctly described a byte-count error but attached it to the preceding answer. Correct the index from 5 to 6 (zero-based).

## Exploratory follow-up frozen before new reads

The pointed questions may give away what to look for. Six fresh sessions get the same three more complex diffs (Tokio, SmallVec, Ruff), two per arm per case with the same rotation and seed reset. Use one generic request without the original questions. Score one point per item, all three for a full answer. This tests spontaneous discovery. Do not pool with the first round.

- Tokio: queued full CAS before lock and close wins, public count differs despite same closed error, explains stale need via assignment plus spare release or explicitly flags the missing reachability evidence.
- SmallVec: incompatible length width, silent wrong item and trailing bytes for a legacy short vector, oversized write rejected before output.
- Ruff: consecutive exhausted slices hiding live data, both peek and pop with Fits fallback, measurement accepts matched suffix end while nesting assertion is debug-only.

## Materials and scope

[PR revisions and hashes](sources.json) · [Follow-up prompts](openquestions.json). PRs merged December 1–26. We checked the head blob IDs and reversed each complete file patch against the merge base for all eleven Rust files. No upstream builds or Loom runs. The C++ slices from [dt-plugin 9](https://github.com/raftedproc/dt-plugin/pull/9) and [duckdb-engine 48](https://github.com/drrtuy/duckdb-engine/pull/48) produced zero functions in both revisions. They have no automatic diagram and are outside the comparison.

To recreate the inputs from GitHub, use the listed new blobs. Reverse the implementation hunks into a temporary Git base, leaving test hunks identical on both sides. Omit test files and the Ruff builders documentation change. Use git diff with 15 context lines, 95 for Tokio. Append the unchanged min helper for itertools and the first 13 lines of close for Tokio. Run the local CircuitPR release CLI with review --base HEAD --json --html on each worktree. Capture the after tab under Ветви at 1280 × 2300 in Chrome, selecting the listed function and removing unselected dropdown options before taking body.innerText and the screenshot. Synthetic commit IDs in the header vary across rebuilds. Checksums identify the original materials. Local packets live under ignored .tools/luna-dec28.

The model could read the supplied packet only by instruction, without enforcement by a separate sandbox. Each session saw multiple formats on different cases. Readers reported no unread inputs. Answers were shuffled separately by case before grading. For the first round three grading agents split the cases. The lead reviewed anomalies and graded the shuffled follow-up. No human raters participated.
