# svy

`svy [, subpop(indicator)]: mean|total variable [variables]`

Use the current table's `svyset` declaration to estimate design-weighted
means or totals. The names after `mean` or `total` must be numeric columns.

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
stratum fails. The active model and rows remain unchanged.

At most 32 distinct variables, 250,000 rows and 2,000,000 analysis cells.
The JSON result includes the joint covariance, selected indices and weights.
