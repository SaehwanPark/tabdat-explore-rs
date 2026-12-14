# bayes_prefix

`bayes [, draws(1000) burnin(1000) chains(4) thin(1) seed(0) prior(name,dist)]: regress y xvars [, noconstant] | bayes [, options]: logit y xvars [, noconstant] | bayes [, options]: sureg (y1 x1) (y2 x2)`

Sample one or two Gaussian regressions by Gibbs sampling or a Bernoulli
logit by coordinate slice sampling. All three use the prefix defaults above.

## Paired Gaussian equations

```text
bayes, chains(4) seed(10101): sureg (y1 x1) (y2 x2)
estat bayes
lincom y1__x1 - y2__x2
predict m, xb interval equation(y2)
predict future, posterior_predictive std interval equation(y2)
```

Use exactly two distinct outcomes, an intercept and one exogenous predictor
per equation. The predictors can be the same. A missing or nonfinite value
in either equation excludes that pair. Supply 1 to 10000 rows including at
least one complete pair. With proper priors, constant predictors and short
samples can be fitted but the prior can strongly affect their inference.

The four coefficients have independent zero-mean normal priors with
variance 10. Set their shared **SD** with `prior(coefficients,normal(0,1))`.
Both intercept priors refer to zero predictors. The precision has a
Wishart(5,I) prior. It starts at identity. Each sweep draws all coefficients
jointly and then the precision. `sigma11` and `sigma22` report error variances
and `sigma12` the covariance, in the supplied equation order. The classical
`corr` option is unavailable.

Use 20 to 100000 draws per chain, 1 to 8 chains, 0 to 10000 burn-in sweeps
and thinning from 1 to 100. Draws times thinning may not exceed 100000 per
chain. Across chains the limits are 100000 retained draws and 200000 total
sweeps. If an ESS calculation would exceed 200 million lagged products, the
affected metric is missing. Check mixing before interpreting the fit.

## Single-equation fits

Use ordinary numeric columns. A row enters the fit only when y and every
predictor are finite. Supply distinct predictors, excluding `Intercept` and
`sigma`. Each predictor needs positive variation. Gaussian sampling requires
full column rank and non-negligible residual variation. Logit responses
must be exactly 0 or 1 on complete rows. Proper priors permit separated
or single-outcome samples. Their results can be sensitive to the prior.
Weights, cluster keys, robust covariance and factor expansion are unavailable.

```text
bayes, draws(2000) seed(42) prior(educ,normal(0,2)): regress wage educ exper
estat bayes
predict wage_pp, posterior_predictive std interval level(90)
predict unused, posterior_predictive saving("draws.parquet")

bayes, seed(1414): logit charter lnrelp
predict probability, pr interval
predict replicated, posterior_predictive std
```

## Single-equation priors and sampling

- Gaussian slopes default to independent normals with mean 0 and SD 2.5 sy/sx
  using population SDs in the estimation sample. With an intercept, the
  prior applies at mean predictors. Its default mean is mean y and its
  variance is (2.5 sy)² plus the sum of (mean x times prior SD)² over
  default slopes. Output reports the intercept at zero predictors.
- Set a prior once per coefficient. `prior(x,normal(mean,sd))` requires
  a positive SD. `prior(Intercept,uniform(low,high))` needs increasing
  finite bounds. A bound on the centered intercept need not contain the
  reported intercept. `noconstant` skips centering and the intercept.
- The Gaussian residual SD has a fixed half-Student-t prior with 4 degrees of
  freedom and scale sy. Normal coefficients are drawn together. Any
  uniform prior selects one-at-a-time conditional Gibbs updates.
- Logit uses independent normal priors with mean zero. The centered
  intercept SD is 1.5 and each slope SD is 1/sx. Set custom priors as
  above. The sampler expands a randomized interval for each conditional
  log density, then shrinks it on rejection. Each sweep updates all
  coefficients. No residual SD is estimated.
- Each chain discards `burnin` sweeps (`tune` is an alias), then keeps
  every `thin`th sweep until `draws` have been retained. `seed` or
  `rseed` takes a nonnegative signed 64-bit integer. The deterministic
  stream is specific to this sampler.

## Diagnostics

Posterior SD describes the draws. MCSE measures simulation error.
Equal-tail 95% credible limits use pooled empirical quantiles.
`estat bayes` gives rank-normalized split R-hat with folding, bulk and
tail effective sample sizes (ESS) and MCSE for the mean and SD. One
chain cannot report R-hat. These samplers do not produce a Hamiltonian divergence
count. Both unavailable entries appear as missing. Inspect multiple chains
and increase the run length when R-hat approaches or exceeds 1.01 or
either ESS is below 100 per chain. Passing these checks cannot establish
convergence.

`lincom` evaluates each linear combination on every draw. The report gives
the posterior mean, sample SD, MCSE of the mean, 95% credible limits and
the fraction strictly above zero. Use the parameter names as displayed.
For example, `lincom y1__x1 - y2__x2` compares the two slopes in a system.

## Prediction

After `bayes: sureg`, select `equation(outcome)` or use the first equation
by default. Only the selected predictor is required. `xb` averages the
conditional mean and `xb interval` adds pointwise credible limits.
`posterior_predictive` simulates a new paired response. The two equations
use the same innovation pair for the same current row, chain and draw.
Keep row order unchanged between requests. Join saved files on all three
indices to compare the two outcomes. Missing predictors can differ.

`posterior_predictive` simulates one response per draw and current row
using current predictors. Gaussian draws include residual variation.
Logit draws are 0 or 1. Interpolation at a jump in the empirical
distribution can give a fractional endpoint. The
output is the simulation mean. `interval` adds central type-7 limits
(default 95%) and `std` adds the population SD. All new columns appear
together. Missing or nonfinite predictors give NULL. Repeating the call
on identical rows reproduces values. Changing physical row order changes
which simulation stream a row receives.

For logit, `predict p, pr interval level(90)` instead averages the
conditional probabilities and reports their pointwise 90% credible
interval on the probability scale. The same predictors give the same
summary even if the row order changes. Omit `interval` for just the
probability. `se`, `std` and `saving()` are unavailable with Bayesian `pr`.

With `saving(path)` alone the target name is unused. A new local
`.parquet` contains `observation_index`, `chain`, `draw` (zero-based
BIGINTs) and `value` (DOUBLE). Complete predictor rows appear in chain,
draw and current row order. A table with no complete rows produces an
empty file with the same schema. Existing files are refused. Publication
requires hard links on the destination filesystem.

Use `help bayesplot` to inspect the retained draws in a local SVG.
For example, `bayesplot trace, saving("trace.svg") noopen` shows
one line per chain for every parameter. Density and autocorrelation
views use the same retained draws. A trace file includes all samples.

## Single-equation fitting limits

- At most 100000 source rows. N > P, P <= 24 counting the intercept and
  N times P² <= 20 million.
- 12 to 10000 retained draws per chain, 1 to 8 chains, 0 to 20000 burn-in
  sweeps and thinning 1 to 100. At most 40000 retained draws and 200000
  sweeps across chains. Chains times draws² times (P+1) <= 2 billion
  for diagnostics.
- Let S count all sweeps across chains, including warmup. Gaussian
  sampling requires S × P³ <= 300 million. Logit requires S × N × P
  <= 40 million and S × N × P² <= 400 million. Likelihood evaluations
  consume a separate budget of 400 million row contributions.

## Prediction limits and failures for all prefix fits

- At most 100000 prediction rows and 12 million simulated responses
  (2 million when saving). Responses times predictor count <= 100 million.
  Unrepresentable arithmetic or exhausted rejection sampling fails the
  fit. A failed fit clears the active fit. Prediction errors preserve it.
