# Chapter 21 whole-person AR(1) GEE bootstrap

Implement the [P4-AR1-BOOT](../../examples/mma21p1panel/gls_inventory.md)
bootstrap target as a reproducible adaptation with explicit period keys. The
publisher's bootstrap command omits the time option used in the preceding fit.
This slice defines contemporary duplicate-copy semantics and a native random
stream. Historical Stata draws and the time-option omission remain unresolved.

`bootstrap lnhr lnwg, model(gaussian_ar1_gee) cluster(id) time(year) reps(500) seed(10001)`
uses the complete balanced MOM panel, its explicit annual grid, and the same
marginal design and Pearson AR(1) moment as the native point estimate. Draw G
whole people with replacement, in first-seen group order, using a single
native xoshiro256++ stream. Duplicate source people remain distinct copies.
Refit the intercept, slopes, scale and rho on every draw. Replicates require
an identified converged point fit. A failure aborts without omission or redraw.
The command leaves the active data, any fitted model and named reports intact.

Return ordered draw indices, coefficients, rho and scale for every repetition,
B−1 coefficient covariance, bias, SE and type-7 percentile 95% intervals.
Validate the 500 MOM refits against independent dense R calculations and all
266,000 ordered draw indices against an independent RNG implementation. Use
synthetic tests for duplicate copies, sample/time failure, state, and CLI output.

The [implemented example and reproduction steps](../../examples/mma21p1panel/ar1_gee_bootstrap.md)
record the MOM and interleaved-control comparisons and the historical limits.
