# sqreg

`sqreg y xvars, quantiles(values) seed(integer) [reps(200) cluster(unit) noconstant]`

Fit two to nineteen conditional quantiles with common bootstrap draws
and retain the equations for inference. Use increasing values in .05
through .95, an explicit unsigned seed and 2 to 5,000 replications.
Use plain names for unweighted numeric predictors. A new failed fit clears previous
estimation. See `help bootstrap` for sample, RNG, rank and work limits.

```text
sqreg y x, quantiles(.25 .5 .75) seed(10101) reps(200)
lincom q75__x - q25__x
test q25__x = q75__x
test (q25__x = q50__x) (q50__x = q75__x)
predict median, equation(q50) xb interval level(90)
predict error, equation(q50) residuals
```

Names use the percentile and a double underscore before the coefficient.
For .05, .125 and .5 the equations are `q05`, `q12_5` and `q50`.
Use `q50__intercept` for the median constant. A listed predictor may
also be compared between equations. Equation names are required for
prediction. `xb`, `stdp`, `xb se`, `xb interval [level(95)]` and
`residuals` use current numeric predictors. Only residuals require y.
Missing or nonfinite inputs give NULL. Errors preserve the fit and
current table.

Every replication draws N complete rows with replacement or, with
`cluster(unit)`, G complete-case groups with replacement. All equations
use the same draws. The joint covariance uses B−1. The coefficient table
gives marginal type-7 percentile limits. Restrictions use paired draws
to estimate their covariance. `lincom` uses a two-sided t test and 95%
limits. `test` uses Wald F with one numerator df per independent restriction.
Prediction limits are pointwise t limits at fixed X. The reference df
are N−K for row pairs, counting K parameters in one equation, or G−1
for clusters. These are approximate references. Use many independent
sampling units and enough replications for the intended inference.
There is no simultaneous coverage or guarantee for few clusters.

Contrasts with variation at or below arithmetic roundoff fail.
Singular restrictions and tests with at least B restrictions or at least
G in clustered fits fail. A failed or nonisolated refit aborts without
redrawing. `bootstrap ..., quantiles(...)` remains a separate report that
preserves the prior fit. See `examples/mma04p2qreg/joint.md`.
