# sureg

`sureg (outcome predictors) (outcome predictors) [...] [, isure corr]`

For paired Bayesian sampling with one predictor per equation see
`help bayes_prefix` and `bayes: sureg (y1 x1) (y2 x2)`.

Estimate two to eight seemingly unrelated linear regressions by feasible
GLS. The default uses one step. Add `isure` for iterated GLS. Each equation needs a distinct numeric outcome and at least
one numeric predictor. Intercepts are automatic. A predictor may be shared.
For an outcome name or predictor with spaces, use backticks.

```text
sureg (y1 x1) (y2 x2), corr
lincom y1__x1 - y2__x2
test y1__x1 y2__x2
predict mean1, xb interval
predict mean2, xb interval equation(y2)
predict se2, stdp equation(y2)
predict err2, residuals equation(y2)
```

All equations use a common sample. A missing or nonfinite value in any
equation drops the row from the system. The covariance of the initial OLS
residuals uses divisor N. The `corr` option prints pairwise correlations
and the Breusch-Pagan chi-square test of independence. The reported RMSE
and descriptive R-squared use the final GLS residuals.

Assume independent observations with a common positive-definite error
covariance across equations and regressors exogenous for the system.
Coefficient inference uses the joint model covariance and asymptotic
normal limits. Instruments, weights, cluster adjustment and automatic
factors are unavailable here. For simultaneous equations with endogenous
predictors, see `help reg3`.

With `isure`, alternate GLS and a covariance update using current
residual cross-products divided by N. The summary gives the initial
and final Gaussian profile log likelihood, update count and convergence
checks. `corr` prints the initial correlations and independence test
followed by the final correlations. For example, run
`sureg (y1 x1) (y2 x2), isure corr`. See
`examples/mma13p2bayesgibbs/sureg/iterated.md`.

Require a relative coefficient step and changes in residual scales and
correlations at most 1e-13. A failure to converge within 100 updates
clears stale estimates. The work bound is 500 million complete rows
times equations times squared total parameters times GLS solves.
The final check takes one additional solve. The Bayesian prefix does
not accept `isure` or `corr`.

Use `outcome__variable` and `outcome__intercept` in `lincom` and `test`.
The joint Wald reference is chi-square. `predict` defaults to the first
equation. Select another with `equation(outcome)`. It needs only that
equation's current predictors, plus its outcome for residuals. `stdp` and
`xb se` are equivalent. `xb interval level(90)` gives a pointwise 90%
confidence interval for the fitted mean at fixed predictors.

Allow more complete rows than coefficients in each equation. The limits
are 100,000 input rows, 32 total coefficients and 2,000,000 rows times
equations times coefficients. Rank deficiency or singular residual covariance
fails and clears the previous fit. Invalid predictions leave data and fit
unchanged.
