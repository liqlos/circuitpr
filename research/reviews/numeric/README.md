# Numeric classes on two real PRs

## Question and method

This experiment checks which inputs can be grouped when searching for differences between implementations. `run.py` compiles the original computations through small adapters and checks each proposed grouping on a finite grid. `samples.json` contains results, controls and counterexamples to groupings. Archive with source excerpts after research.

Run from the root with `python3 research/reviews/numeric/run.py`. Python 3 and a `rustc` supporting edition 2024 are required. No network or upstream build is needed. Use `--output /path/to/new.json` for a new file. The script uses pinned sources and adapters from [DataFusion](../query/README.md) and [Rapier](../engine/README.md), checking SHA-256 for the DataFusion method and Rapier wrappers. Provenance and licenses are next to the sources.

## DataFusion

In [PR #28780](https://github.com/apache/datafusion/pull/28780#discussion_r5062296089), SUM substitution depends on statistics precision, presence of non-null values and the sign of zero. With unknown counts and an exact sum of `+0.0`, both versions decline substitution. For `-0.0`, the reviewed version returns a literal and the fix declines. Numeric comparison treats the zeros as equal, while the `ScalarValue` adapter compares their bits.

Of 2930 valid combinations, 22 reviewed results differ from the independent contract and zero fixed results do. Coarse grouping yields 86 classes and one invalid merge. A classifier accounting for early rejection, type, count state and zero sign yields 12 classes without invalid merges on this grid. After validation, 12 representatives suffice for this check. The checked property is result form and whether it differs from the contract, including zero bits. Nonzero literal values can vary within a class.

Unknown, approximate and exact zero counts remain distinct inputs. Unknown and approximate can share a class for this decision. Check that grouping again for other operations. The grid covers `f64`, `i64`, NULL, exact, approximate and absent sums, counts 0, 1, 2, 3, 8, and unknown or approximate statistics. Contradictory exact counts are excluded. NaN and infinities are untested.

## Rapier

In [PR #114](https://github.com/dimforge/rapier/pull/114#discussion_r578411687), the reviewed bouncing branch omits the distance contribution to the constraint right-hand side. Relative velocity −4, distance 0.125, restitution 0.5, zero impulse and inverse time step 8 yield −6 and −5. At distance zero both yield −6.

On 1260 ordinary combinations, 360 results differ. Four classes based on bounce and positive distance preserve the difference property on this grid. Another 72 inputs test rounding. In one case a positive subnormal distance disappears when added to a large velocity in `f32`. Coarse grouping merges cases with different results. Checking the contribution against the representation spacing falls back to concrete inputs for ambiguous cases. This yields 22 classes without conflicts on 1332 inputs. Full bitwise input distinction yields 1320 classes.

The experiment uses 2D vectors with a fixed normal and `inv_dt = 8`. The independent contract rounds each `f32` operation. The fixed version matches numerically on the grid. The full contact solver, reachability of all combinations, SIMD and other time steps are outside the experiment.

## Applying the approach

1. Specify the observation and equality rules. SUM needs rejection, NULL, literal and zero bits. Contacts need arithmetic results at the chosen precision.
2. Derive candidate classes from program conditions, types and the contract. Preserve boundary neighbors, unknown data and special numeric representations.
3. Check that the property is constant within each class. This experiment exhaustively checks a finite grid. A full class needs a solver check or proven transfer rule.
4. Split conflicting classes. If the budget cannot establish the split, retain concrete examples and report the unchecked region. Examples support review and give no guarantee for other inputs.

Class validation here executes the entire grid. Representative counts indicate potential savings on subsequent runs after validation. Neither the 12 nor the 22 classes are proven for the entire floating-point space. Value equality also does not establish business correctness.
