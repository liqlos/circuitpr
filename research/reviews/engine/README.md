# Rapier · contact prediction

## Question and source

In [PR #114](https://github.com/dimforge/rapier/pull/114), a [comment](https://github.com/dimforge/rapier/pull/114#discussion_r578411687) identified a missing prediction term for bouncing contacts. The [next fix](https://github.com/dimforge/rapier/commit/5e7eedc3fdf74b49ecd999b003570bf352ee3f11) includes it in both cases. The PR was accepted on February 18, 2021.

* [Reviewed version](https://github.com/dimforge/rapier/blob/f79dcf981e69c70910708839e448d86b003d1d11/src/dynamics/solver/velocity_constraint.rs#L242-L246)
* [Fixed version](https://github.com/dimforge/rapier/blob/5e7eedc3fdf74b49ecd999b003570bf352ee3f11/src/dynamics/solver/velocity_constraint.rs#L242-L245)
* [Definition of is_bouncy](https://github.com/dimforge/rapier/blob/5e7eedc3fdf74b49ecd999b003570bf352ee3f11/src/geometry/contact_pair.rs#L130-L145)
* PR base `9a15838ad568958273218b678ac22e53bb0a0842`

## Method and scope

[review.rs](review.rs) and [fixed.rs](fixed.rs) contain the original expressions from `VelocityConstraint::generate` and the `SolverContact::is_bouncy` method. The experiment moves the expressions into a parameterized `contact_rhs` and replaces contacts and 2D vectors with small structs. `Real` is `f32`. The harness implements `Vector::dot` and subtraction. It checks only the right-hand side of the normal constraint. It does not run the contact solver, establish reachability of every combination in the world, or test SIMD or precision variants.

## Results

The contract sums relative velocity along the normal times the restitution coefficient and `max(dist, 0) * inv_dt`. The second term applies to bouncing contacts too. Input `vel1=(-4,0), vel2=(0,0), normal=(1,0), dist=0.125, restitution=0.5, impulse=0, inv_dt=8` gives `-6` before and `-5` after. On a grid of 120 cases, 30 values differ.

## Reproduce

```sh
python3 research/reviews/engine/run.py
python3 research/reviews/engine/run.py --fetch
```

On first run the script fetches source files through `gh`, verifies SHA-256 and compares extracted expressions with the saved wrappers. Subsequent runs use `.tools/pr-lab/engine`. `--fetch` downloads sources again for comparison. Only `rustc` is required for execution. The original projects and their build scripts do not run. `--write-sources` explicitly overwrites the wrappers after checking hashes.

The Rapier excerpts use Apache License 2.0, copied in [LICENSE](LICENSE). Archive this directory with the A/B results after validating the harness.
