# clad

`clad y x, ll(number) seed(integer) [reps(100) dropboundary]`

Fit a local lower-censored median regression with one continuous predictor
and an intercept. Supply the observed outcome clipped at the lower limit.
A value below that limit is invalid. Use a full, unweighted sample of
independent observations. No factors, interactions or upper censoring.

```text
clad hours logwage, ll(0) seed(10101) reps(100)
predict latent, xb
predict observed, median
```

Begin with all complete finite pairs. Fit a linear median regression
and permanently remove observations whose fitted index falls below the
limit. The default keeps ties. `dropboundary` also removes ties at the
limit. Values within 128 double epsilons times the largest absolute
intercept, slope contribution or limit count as ties. Repeat until no
further removal. Previously removed rows stay out even if their final index
exceeds the limit. Check the reported count and how often this happens
in the bootstrap. The final pseudo R² uses absolute losses on that final
sample relative to a constant median. The censored loss uses all complete
rows, comparing each outcome with max(limit, index).

This procedure can stop at a local fit. The report warns when a line
through two observations has a materially smaller full loss. That line
is a diagnostic. The retained fit and bootstrap always follow the
requested trimming rule. An absent warning gives no global guarantee.

Every IID pairs sample starts from the full set of complete rows, using
the same generator as `bootstrap`. The covariance uses B−1. Read three
95% intervals per coefficient. The symmetric interval uses t(B−1).
Percentile and bias-corrected (BC) endpoints use type-2 empirical quantiles.
BC uses the proportion of replicates strictly below the original estimate.
If this proportion is zero or one, BC is unavailable. No acceleration or
studentization is applied. Results can be sensitive to ties and small B.

Default prediction or `xb` returns the latent median index on current
predictors. `median` returns the observed median clipped at the fitted
limit. A missing or nonfinite predictor gives NULL. No outcome is needed.
No prediction intervals are installed. Failed prediction keeps data
and fit. A failed new fit clears the previous prediction state.

Bounds are 10,000 candidate or prediction rows, 3–500 complete pairs,
2–500 replications, 50 passes per fit and 500,000 cumulative rows
across median regressions. A failed or non-isolated fit stops without
redrawing. JSON includes the pass history, full covariance, retained
positions, ordered draws and both interval probabilities for BC.
