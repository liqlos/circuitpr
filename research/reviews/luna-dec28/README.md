# Does the branch view help a model reviewer?

December 2026 pilot. Keep the protocol and scores together until superseded by a replication. This measures reasoning about selected changes. Human adoption, review time and merge decisions remain untested.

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
