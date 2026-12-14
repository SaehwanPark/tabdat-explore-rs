# reg3

`reg3 (outcome predictors) (outcome predictors) [...] [, endog(variables) exog(instruments) ireg3]`

Estimate a linear simultaneous system by three-stage least squares (3SLS).
Use two to eight distinct outcomes. Each equation has an automatic intercept
and needs at least one numeric predictor. Every outcome is endogenous wherever
it occurs as a predictor. List additional endogenous predictors in `endog()`.
Every other predictor is a common instrument. Use `exog()` only for extra
instruments outside all equations. Specify at least one endogenous predictor.

```text
reg3 (y w a t) (w y b) (h c a), endog(t) exog(z)
lincom y__w - w__y
test y__w w__y h__c
predict fitted, xb interval equation(w)
predict err, residuals equation(y)
```

The instruments here are a, b, c, z and the intercept. The first equation
excludes b, c and z and instruments w and t. The third equation has only
exogenous predictors. One missing or nonfinite entry anywhere, including
in z, excludes that observation from all equations. Each equation needs
at least as many excluded instruments as endogenous predictors, full rank
and more common observations than first-stage parameters.

First-stage diagnostics give partial and Shea partial R-squared and the
conventional excluded-instrument F test for each endogenous regressor.
A dot means unavailable. These measures cannot establish instrument
validity. Require valid and relevant instruments, correctly specified
equations and independent observations with a common positive-definite
error covariance. Normal coefficient intervals and joint chi-square tests
can be unreliable with weak instruments. Weights, robust and cluster SEs,
equation-specific instrument lists and time-series corrections are unavailable.

The weighting covariance uses observed structural residuals at equation
2SLS estimates with divisor N. Add `ireg3` to update it from current 3SLS
estimates while keeping the projections fixed. Both the relative coefficient
step and changes in residual scales and correlations must reach 1e-12
within 100 updates. A failed fit clears previous estimation results.

Use `outcome__variable` and `outcome__intercept` in `lincom` and `test`.
Prediction uses the first equation by default. Use `equation(outcome)`
for another. Supply current observed predictors for `xb`, `stdp`, `xb se`
and `xb interval [level(95)]`, plus the outcome for `residuals`. Intervals
are pointwise for the structural index at fixed predictors. See
`examples/klein-reg3` for a full worked example.

Limits are 100,000 rows, 32 total coefficients, 31 instruments plus the
intercept and 2 million rows times equations times coefficients. First
stages allow 100 million rows times squared instrument width times
endogenous predictor occurrences. Iteration allows 500 million complete
rows times equations times squared coefficient count times solves,
including a final check.
