# fracreg

`fracreg logit|probit share xvars [, robust | cluster(group)] [noconstant]`

Model the conditional mean of a proportion. Use fractions between 0 and 1,
including exact zeros and ones. Keep proportions on their original scale.
Each retained row contributes once, even when cell sizes differ.

```text
fracreg logit share insured mean_age, cluster(commune)
predict expected, mean
predict index, xb
predict uncertainty, pr se
predict fitted, pr interval level(90)
```

Supply at least one predictor. The same numeric, factor and two-way
interaction terms as `logit` are available. An intercept is included unless
`noconstant` is supplied. Missing or nonfinite fields, including a required
cluster key, exclude a row. Shares must vary in the resulting sample.
An invalid retained share, singular design, failed convergence or
unavailable coefficient inference clears the current fit.

The Bernoulli quasi-log likelihood uses a logistic or normal CDF mean.
Default `robust` uses a row score sandwich with N/(N-1). `cluster(group)`
sums scores within each group before the outer product and uses G/(G-1).
Both use observed curvature, asymptotic normal inference and a joint Wald
test of slopes when available. Few independent groups can give unreliable
inference. The null mean is the sample mean, or 0.5 without an intercept.
The model has no trial weights, survey design or binary classification.

`mean` and `pr` give the fitted share on current predictor rows. `pr se`
gives a delta-method SE. `pr interval` appends the estimate and pointwise
link-scale confidence limits transformed back to [0, 1]. The default
level is 95%. `xb` gives the linear index. No outcome or group is needed
for prediction. Missing predictors and unfamiliar factor levels give NULL
across all requested columns. A confidence interval describes the conditional mean.

See `help predict` and `examples/mma24p2poiscluster/fractional.md`.
