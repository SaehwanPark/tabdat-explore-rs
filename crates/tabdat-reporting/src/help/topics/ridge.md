# ridge

`ridge linear y xvars [, alpha(1) noconstant]`

Ridge uses a fixed positive `alpha` on unweighted numeric data.
The penalty applies to slopes in the supplied predictor units. An included
intercept is unpenalized. Changing measurement units can change the fit.

The objective is RSS + alpha × sum(b²). This is equivalent to the
`elasticnet` objective with `l1_ratio(0)` and alpha divided by the number
of estimation rows. A positive quadratic penalty stabilizes collinear
slopes. A Jacobi singular value decomposition solves the centered problem.
Use `bayes linear` for empirical estimation of prior and noise precisions.

```text
ridge linear wage educ exper, alpha(2.5)
predict fitted, xb
predict error, residuals
```

The sample excludes rows missing any candidate or the outcome, including
nonfinite entries. Up to 100,000 source rows and 64 distinct predictors
are supported, with N × P² at most 20 million on complete rows. Unresolved
numeric directions fail.

`predict` requires all supplied predictors, including those with zero slopes.
`xb` is the default and uses the current data. Only `residuals` needs
the current outcome. Incomplete inputs yield NULL. Prediction errors
preserve the fit. A failed estimation clears the active fit.
Penalized slopes are point estimates. No coefficient tests are reported.
Use `help lasso` for a related fixed-penalty workflow.
