# ologit

Fit a proportional-odds logistic regression for an ordered outcome.

```
ologit outcome x1 x2
predict index, xb
predict p_middle, pr outcome(2)
estat margins
estat margins, discrete(binary_predictor)
estat proportionalodds
```

Supply one to 32 numeric predictor columns. The fit uses up to 10,000 rows with
a complete finite outcome and predictors. The outcome must have three to 16
observed integer codes within ±(2⁵³ − 1). Their numeric order determines the
category order. Nonconsecutive codes are allowed. The product of the sample
size and the square of one plus the predictor count must be at most 10,000,000.

For category `j`, the cumulative probability is
`Pr(Y <= j | x) = logistic(cut[j] - xβ)`. A positive slope shifts probabilities
toward higher categories. The increasing cutpoints provide the intercepts.
The joint slope and cutpoint covariance uses the inverse observed information.
Reports show normal 95% intervals and a likelihood-ratio test against the model
with only cutpoints. The fit assumes independent, unweighted observations.

Use `predict index, xb` or `predict probability, pr outcome(code)` with a code from
the fit. Predictions use current predictor values and leave rows with missing
or nonfinite predictors null. The outcome column is optional when predicting.

`estat margins` averages each numeric predictor's category probability
derivative over the retained estimation rows. `discrete(variable)` averages
the change from setting one retained predictor to 0 and then to 1. The
predictor must have both values and no other observed value in the fit.
Other columns stay at their retained values. Both reports use the full joint
slope and cutpoint covariance for delta-method standard errors.

`estat proportionalodds` tests whether each predictor has the same slope at
every cutpoint. It uses the retained outcomes and predictors, with expected
information for the cut-specific slopes evaluated at the fitted model. The
asymptotic chi-square degrees of freedom are
`predictor_count × (levels - 2)`.
