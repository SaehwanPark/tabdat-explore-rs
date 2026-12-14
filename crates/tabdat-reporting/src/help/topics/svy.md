# svy

`svy [, subpop(indicator)]: mean|total variable [variables]`

`svy [, subpop(indicator)]: regress outcome predictor [predictors]`

Use the current table's `svyset` declaration to estimate design-weighted
means, totals or regression coefficients. The names after `mean` or `total` must be numeric columns.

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

## Binary regression

`svy [, subpop(indicator)]: logit|logistic|probit outcome predictor [predictors]`

```text
svy: logistic highbp height weight age female
lincom 10 * age
test height weight
predict risk, pr interval
predict risk_se, pr se
svy, subpop(female): probit highbp height weight age
predict index_se, stdp
```

The complete domain rows must contain both 0 and 1 and no other outcome.
Use the same numeric predictor rules as for survey linear regression.
Fisher scoring uses probability weights. Covariance uses the inverse
expected information and Taylor-linearized PSU totals. Separation,
singularity, nonconvergence or exceeding the work limit fails the fit.

`logit` reports log odds coefficients. `logistic` exponentiates them
and the t limits, giving odds ratios for slopes and baseline odds for
the intercept. The SE uses the delta method. `lincom` and `test` use
the linear index coefficients for every model. If the design cannot
support the joint slope test, the report marks it unavailable.

Use `xb` (default), `stdp`, `xb se`, `pr` or `pr se` on current rows.
The `interval` option with `xb` or `pr` accepts `level(95)`. Probability
limits transform the design t interval for the index. Use `subpop()`
for domains. Quote column names such as `if` or `in` with backticks.

## Poisson regression

`svy [, subpop(indicator)]: poisson outcome predictor [predictors]`

```text
generate others = houssiz - 1
svy: poisson others age female rural
test age female
lincom 10 * age
predict fitted, mu interval
predict uncertainty, mu se
svy, subpop(rural): poisson others age female
```

Use integer counts from 0 through 100,000 with at least one positive
count among the complete members. Supply 1 to 31 numeric predictors.
The fit adds a constant. Offsets and exposures are unavailable here.

Coefficients, contrasts and tests use the log conditional mean. Use `mu`
or `n` for a point mean. `mu se` uses the delta method and `mu interval`
exponentiates design t limits for the index at the current predictors.
The interval measures uncertainty in the mean. The default is `xb`.
Index options include `stdp`, `xb se` and `xb interval`.

Weighted mean deviance and mean squared Pearson residual summarize
in-sample discrepancies. They have no reference p-values and leave
the design covariance unchanged.
