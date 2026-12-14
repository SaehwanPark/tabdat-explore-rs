# svy

`svy [, subpop(indicator)]: mean|total variable [variables]`

`svy [, subpop(indicator)]: regress outcome predictor [predictors]`

Use the current table's `svyset` declaration to estimate design-weighted
means, totals or linear regression coefficients. The names after `mean` or `total` must be numeric columns.

```text
svyset psu [pweight=finalwgt], strata(strata)
svy: mean age height weight
svy: total female rural
svy, subpop(female): mean age
```

A mean divides the weighted total by the sum of the selected weights.
A total uses the original weight scale. Both use with-replacement Taylor
linearization, with PSU totals centered separately inside each stratum.
Pointwise 95% t intervals use the number of PSUs minus the number of strata.
No finite population correction or correction for simultaneous tests is applied.

For a domain use `subpop` with an observed numeric 0/1 indicator. Members
with missing or nonfinite analysis variables drop listwise. Other rows
contribute zero to the domain estimate and stay in the variance design.
Dropping them before estimation can change the uncertainty. All design
columns must be valid even outside the domain. An empty domain or singleton
stratum fails. Summaries preserve the active model. All forms preserve rows.

At most 32 distinct variables, 250,000 rows and 2,000,000 analysis cells.
The JSON result includes the joint covariance, selected indices and weights.

## Linear regression

```text
svy: regress zinc age age2 weight female black orace rural
lincom age + 80 * age2
test age age2
predict fitted, xb interval
predict fitted_se, stdp
svy, subpop(female): regress zinc age age2 weight black orace rural
```

Use one outcome and 1 to 31 distinct numeric predictors, including any
squares or indicator columns you prepared. The fit adds a constant. Supply
more complete members than parameters and a full-rank design. This form
accepts no factor syntax or extra covariance options.

The fitted slopes minimize the probability-weighted sum of squared residuals.
Linearized scores give the covariance. `lincom` uses design t inference.
`test` reports adjusted Wald F. `predict` uses current predictors and
the original fit, even outside the estimation sample. Clearing the survey
declaration leaves the fitted model available. A failed regression attempt
clears the previous fit.
