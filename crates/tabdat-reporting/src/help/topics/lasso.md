# lasso

`lasso linear y xvars [, alpha(1) noconstant]`

Lasso uses a fixed positive `alpha` on unweighted numeric data.
The penalty applies to slopes in the supplied predictor units. An included
intercept is unpenalized. Changing measurement units can change the fit.

The objective is RSS/(2N) + alpha × sum(abs(b)). A larger penalty can set
more slopes to zero. With correlated or redundant columns several minimizers
can have identical predictions. Coordinate updates follow command order.

```text
lasso linear wage educ exper, alpha(0.05)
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
Use `help postlasso` for a related fixed-penalty workflow.
