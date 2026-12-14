# bayes

`bayes linear y xvars [, n_iter(300) tol(0.001) noconstant] | bayes [, draws(1000) burnin(1000) chains(4) thin(1) seed(0) prior(name,dist)]: regress y xvars [, noconstant] | bayes [, options]: logit y xvars [, noconstant] | bayes [, options]: sureg (y1 x1) (y2 x2)`

Use `bayes: regress` to sample the full Gaussian posterior and
`bayes: logit` for binary responses. For two related outcomes use
`bayes: sureg (y1 x1) (y2 x2)` with one predictor in each equation. See
`help bayes_prefix` for priors, diagnostics, prediction and limits.

## bayes linear

Fit Gaussian empirical Bayes ridge regression. Slopes share a zero-centered
normal prior with precision lambda. The noise precision is alpha. The
intercept is an unpenalized plug-in estimate. `noconstant` fits through the
origin. This direct command uses deterministic evidence updates.

```text
bayes linear spending age income, n_iter(500) tol(1e-8)
predict fitted, xb
predict error, residuals
```

Check the reported convergence flag, precision estimates and slope
intervals. Predictors use their supplied units. Rescaling just one
predictor changes its prior and can change fitted values. A constant
centered predictor retains its prior. Collinear columns are allowed.
A nonzero column at or below N times machine epsilon in Euclidean norm
after common scaling is rejected. Extremely weak penalties on unresolved
near-null directions or overflow of the spectrum can also prevent a fit.

- Estimation uses complete finite numeric rows in source order. Supply
  1..64 distinct predictors and at least two usable rows. No weights,
  factors, interactions, clustering or repeated outcome as a predictor.
  At most 100000 source rows and N*P² <= 20000000 for P slopes.
- Updates start at lambda 1 and alpha 1/(population variance of y + machine
  epsilon). All four shape and rate settings are 1e-6. The L1 change in
  slopes must be below a positive finite `tol` to converge. The iteration
  limit is 1..10000 with at most 100000000 (N*P + P²) cells summed over
  updates and the final solve. A step cap returns the last fit with a
  warning. Numerical or work-limit errors clear active inference.
- The slope posterior uses the fitted precisions. SD and equal-tail 95%
  credible intervals omit uncertainty in those precisions and any fitted
  intercept. No p-values or frequentist standard errors are supplied.
  R-squared is centered even with `noconstant`.
- `predict` or `predict ..., xb` evaluates the retained coefficients on
  current predictors. `residuals` subtracts that value from current y.
  Missing or nonfinite required inputs and nonfinite results yield NULL.
  A failed prediction preserves the fit and table.

See `examples/mma16p3selection/bayes.md` for a predictor-scale comparison.
