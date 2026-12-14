# zinb

`zinb y xvars, inflate(zvars) [robust | cluster(unit)] [noconstant]`

Fit a zero-inflated NB2 model by joint maximum likelihood. A structural
zero occurs with probability `pi = logit_inverse(Z*gamma)`. Otherwise a
NB2 count has mean `mu = exp(X*beta)` and variance `mu + alpha*mu^2`.
Both components can generate zeros. The overall mean is `(1-pi)*mu`.
Dispersion is estimated as `lnalpha = log(alpha)`, with size `1/alpha`.
The z test for lnalpha=0 compares alpha to 1. It does not test Poisson.

```text
zinb visits age income, inflate(age disability) cluster(person)
estat gof
predict expected, n
predict structural, pr
predict zero, pmf(0)
predict r, pearson
```

Each equation takes at least one numeric predictor. Sharing a predictor
between equations is allowed. `noconstant` removes both intercepts.
Estimation retains joint complete finite rows in order. Counts must be
exact integers from 0 to 100000, including zero and positive outcomes.
A cluster key must be numeric, text or boolean and complete on those
rows. Weights, offsets, exposure and factor syntax are unsupported.

Use inverse joint observed information by default. `robust` uses independent
row scores and N/(N−1). `cluster(unit)` uses joint scores summed by group
and G/(G−1). It requires two or more groups and assumes many independent
clusters. Tests use normal z and 95% intervals. Robust covariance cannot
validate the assumed component distributions or identify structural zeros.

Two deterministic starts seek an interior local maximum. The fit requires
positive observed information and small scaled scores and Newton steps.
Separation, weak identification, rank failure and numerical limits can
prevent a fit. A global optimum is not guaranteed. For P total parameters,
N>P, N<=100000, P<=40 and N*P²<=25000000. Limit 100 iterations per start.
Estimated log dispersion must be strictly inside (−12, 12).

`estat gof` reports descriptive diagnostics on the retained sample.
The null and pseudo R² are unavailable without intercepts or a reliable
interior two-intercept fit. Prediction uses current rows with all X and Z
variables. `xb` (default) gives the count log mean. `pmf(k)` and `cdf(k)`
give unconditional probabilities at fixed k from 0 to 100000, with at most
10000000 prefix terms per command. Raw `residuals` and `pearson` use the
unconditional mean and require current y. Missing or nonfinite inputs
produce NULL. Invalid current counts or unrepresentable moments fail
without adding a column. Failed estimation clears prior inference.

See `examples/mma20p1count/zero_inflated.md` for the RAND workflow.
