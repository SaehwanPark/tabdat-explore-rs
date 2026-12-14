# elasticnet

`elasticnet linear y xvars [, alpha(1) l1_ratio(0.5) noconstant]`

Elastic net uses a fixed positive `alpha` on unweighted numeric data.
The penalty applies to slopes in the supplied predictor units. An included
intercept is unpenalized. Changing measurement units can change the fit.

For `r = l1_ratio` in [0,1], minimize RSS/(2N) + alpha × r × sum(abs(b))
+ alpha × (1-r) × sum(b²)/2. At 1 this is Lasso. At 0 it is Ridge
with ridge alpha equal to N times elastic-net alpha. Interior ratios can
select variables and share weight among highly correlated predictors.

```text
elasticnet linear wage educ exper, alpha(0.05) l1_ratio(0.6)
predict fitted, xb
predict error, residuals
```

The sample excludes rows missing any candidate or the outcome, including
nonfinite entries. Up to 100,000 source rows and 64 distinct predictors
are supported, with N × P² at most 20 million on complete rows. Coordinate
descent checks relative stationarity to 1e-12 in at most 10,000 sweeps.

`predict` requires all supplied predictors, including those with zero slopes.
`xb` is the default and uses the current data. Only `residuals` needs
the current outcome. Incomplete inputs yield NULL. Prediction errors
preserve the fit. A failed estimation clears the active fit.
Penalized slopes are point estimates. No coefficient tests are reported.
Use `help lasso` for a related fixed-penalty workflow.
