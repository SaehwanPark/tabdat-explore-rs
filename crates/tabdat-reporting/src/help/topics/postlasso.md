# postlasso

`postlasso linear y xvars [, alpha(1) robust noconstant]`

Post-Lasso uses a fixed positive `alpha` on unweighted numeric data.
The penalty applies to slopes in the supplied predictor units. An included
intercept is unpenalized. Changing measurement units can change the fit.

Select slopes larger than 1e-12 in absolute value using the `lasso`
objective RSS/(2N) + alpha × sum(abs(b)). Refit OLS on the same rows,
including an intercept unless `noconstant` is set. An empty selection
allows only the intercept-only refit. Rank failure or zero residual
degrees of freedom stops the fit.

Standard errors are classical by default. `robust` uses HC1 with N/(N-K).
The two-sided t tests use N-K residual degrees of freedom for K refit
coefficients. These results treat the chosen variables as fixed and
ignore selection uncertainty. For treatment effects see `help dml`.

```text
postlasso linear wage educ exper, alpha(0.05) robust
predict fitted, xb
predict error, residuals
```

The sample excludes rows missing any candidate or the outcome, including
nonfinite entries. Up to 100,000 source rows and 64 distinct predictors
are supported, with N × P² at most 20 million on complete rows. Coordinate
descent checks relative stationarity to 1e-12 in at most 10,000 sweeps.

After the refit, `predict` needs only selected predictors.
`xb` is the default and uses the current data. Only `residuals` needs
the current outcome. Incomplete inputs yield NULL. Prediction errors
preserve the fit. A failed estimation clears the active fit.
Use `help lasso` for a related fixed-penalty workflow.
