# hurdle

`hurdle y xvars, positive(zvars) [nb2] [robust | cluster(unit)] [noconstant]`

Fit a logit for observing any positive count and a zero-truncated
Poisson (default) or NB2 for its size. All zeros come from the first
equation. With p = inverse_logit(Z*gamma), mu = exp(X*beta) and f the
untruncated count mass, P(Y=0) = 1-p, P(Y=k) = p*f(k)/(1-f(0)) for k>0.
NB2 has variance mu + alpha*mu² before truncation.

```text
hurdle visits age income, positive(age insured) nb2 cluster(person)
estat gof
predict any_visit, pr
predict if_positive, positive
predict expected, n
predict no_visit, pmf(0)
predict r, pearson
```

Each equation needs numeric predictors and full rank. Predictors can
be shared. `noconstant` removes both intercepts. Estimation uses the
same complete finite rows for y, X and Z in source order. Counts must
be exact integers in 0..100000 with at least one zero and one count
above one. Only positive counts identify the count equation. Cluster
keys must be complete numeric, text or boolean values on the joint
sample. Weights, offsets, exposure and factor syntax are unsupported.

Reported parameters are count slopes and intercept, positive logit
parameters and, for NB2, lnalpha. Each intercept precedes its slopes.
Default inference inverts joint observed information. `robust` uses
independent row scores with N/(N−1). `cluster(unit)` sums scores by
group with G/(G−1), requires G>=2 and assumes many independent groups.
Both sandwiches retain cross-equation covariance. Tests use asymptotic
normal z and 95% intervals. `estat gof` uses the retained sample. Null
likelihood and pseudo R² require an identified two-intercept fit.

Two deterministic starts seek an interior local maximum. Positive
observed information and small scaled scores and steps are required.
A global optimum is not guaranteed. Separation or boundary dispersion
can prevent a fit. N>P, N<=100000, P<=40, N*P²<=25000000, with P all
parameters. Each start has at most 100 iterations. A failed fit clears
prior inference.

Prediction uses current X and Z. `xb` (default) is log(mu), `pr` is p,
`positive` is mu/(1-f(0)) and `n` is the unconditional mean p*mu/(1-f(0)).
`pmf(k)` and `cdf(k)` use fixed k in 0..100000 and at most 10000000 prefix
terms per command. `residuals` and `pearson` require current y and use the
unconditional mean and variance. No prediction intervals are available.
Missing or nonfinite inputs yield NULL. Invalid counts or unrepresentable
moments (including underflow to a zero mean) fail before adding a column.

See `examples/mma20p1count/hurdle.md` for the RAND workflow.
