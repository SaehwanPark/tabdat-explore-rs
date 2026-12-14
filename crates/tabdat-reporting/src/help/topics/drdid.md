# drdid

`drdid y [covariates], treat(var) post(var) [method(or|ipw|aipw) robust bootstrap(n) seed(n)]`

Estimate the average treatment effect on the treated (ATT) in a declared
two-period panel. Use a fixed binary treatment **group** in both periods
and a common post indicator, 0 then 1. A binary time key can serve as post.
Use distinct variables otherwise.

```
panel person year
drdid earnings age schooling, treat(treated) post(post)
estat drdid
drdid earnings age schooling, treat(treated) post(post) method(or)
drdid earnings age schooling, treat(treated) post(post) bootstrap(200) seed(42)
```

Each observation for estimation is one person's change from pre to post.
Keep complete pairs with finite outcomes, binary flags and finite baseline
covariates. Post covariates are unused. Both groups need at least two
complete units. Without covariates the estimate is the raw difference of
mean changes.

- `method(or)` fits a linear regression of changes on controls in the
  untreated sample and averages treated prediction errors.
- `method(ipw)` uses logit odds to weight untreated changes. Both sums
  are divided by the treated count.
- `method(aipw)` is the default. Compare treated mean prediction errors
  with the odds-weighted mean untreated error. Each group has total weight
  one. The nuisance fits include intercepts.

`estat drdid` reports counts, method and, for weighted fits, propensity
scores, trimming and weight concentration. Control odds are set to zero at
a fitted probability of 0.995 or higher. The extreme-score screen flags
values at or beyond 0.0001 and 0.9999. Check exposure distributions by
group even if it passes. Trimming can change the target. Inspect sensitivity
before interpreting these estimates. Causal interpretation requires
conditional parallel untreated trends, overlap and no anticipation.

Analytic SEs use independent unit influences, including nuisance estimation,
with trimming indicators held fixed. Both `robust` settings use this same
variance. Report two-sided normal z tests and 95% intervals. The paired
bootstrap samples complete units in first-seen order with replacement
and refits from scratch. Its SE is the interquartile range divided by the
standard normal IQR. Its symmetric interval uses the 95th percentile of
absolute deviations from the original ATT. A failed draw stops the fit.
Seed defaults to 0. Use 2–5,000 draws and check simulation precision.
Zero SE leaves tests and intervals unavailable.

Limits are 100,000 source rows, 32 covariates, 20 million units × parameters
squared per fit, and 100 million across requested refits. Count the
intercept. Use `did` for more periods under common adoption.
