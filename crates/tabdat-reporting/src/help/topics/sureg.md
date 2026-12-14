# sureg

`sureg (outcome predictors) (outcome predictors) [...] [, corr]`

For paired Bayesian sampling with one predictor per equation see
`help bayes_prefix` and `bayes: sureg (y1 x1) (y2 x2)`.

Estimate two to eight seemingly unrelated linear regressions by one-step
feasible GLS. Each equation needs a distinct numeric outcome and at least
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
normal limits. No iteration, instruments, weights, cluster adjustment or
automatic factors are available here.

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
