# bayes_prefix

`bayes [, draws(1000) burnin(1000) chains(4) thin(1) seed(0) prior(name,dist)]: regress y xvars [, noconstant]`

Fit a Gaussian regression by Gibbs sampling. The numbers above are defaults.
Use ordinary numeric columns. A row enters the fit only when y and every
predictor are finite. Supply distinct predictors, excluding `Intercept` and
`sigma`. The runtime requires positive variation, full column rank and
non-negligible residual variation. Weights, cluster keys, robust covariance,
factor expansion and `bayes: logit` are unavailable here.

```text
bayes, draws(2000) seed(42) prior(educ,normal(0,2)): regress wage educ exper
estat bayes
predict wage_pp, posterior_predictive std interval level(90)
predict unused, posterior_predictive saving("draws.parquet")
```

## Priors and draws

- Slopes default to independent normals with mean 0 and SD 2.5 sy/sx
  using population SDs in the estimation sample. With an intercept, the
  prior applies at mean predictors. Its default mean is mean y and its
  variance is (2.5 sy)² plus the sum of (mean x times prior SD)² over
  default slopes. Output reports the intercept at zero predictors.
- Set a prior once per coefficient. `prior(x,normal(mean,sd))` requires
  a positive SD. `prior(Intercept,uniform(low,high))` needs increasing
  finite bounds. A bound on the centered intercept need not contain the
  reported intercept. `noconstant` skips centering and the intercept.
- The residual SD has a fixed half-Student-t prior with 4 degrees of
  freedom and scale sy. Normal coefficients are drawn together. Any
  uniform prior selects one-at-a-time conditional Gibbs updates.
- Each chain discards `burnin` sweeps (`tune` is an alias), then keeps
  every `thin`th sweep until `draws` have been retained. `seed` or
  `rseed` takes a nonnegative signed 64-bit integer. The deterministic
  stream is specific to this sampler.

## Diagnostics

Posterior SD describes the draws. MCSE measures simulation error.
Equal-tail 95% credible limits use pooled empirical quantiles.
`estat bayes` gives rank-normalized split R-hat with folding, bulk and
tail effective sample sizes (ESS) and MCSE for the mean and SD. One
chain cannot report R-hat. A Gibbs sampler has no Hamiltonian divergence
count. Both unavailable entries appear as missing. Inspect multiple chains
and increase the run length when R-hat approaches or exceeds 1.01 or
either ESS is below 100 per chain. Passing these checks cannot establish
convergence.

## Prediction

`posterior_predictive` simulates one response per draw and current row
using current predictors and the retained residual variation. The
output is the simulation mean. `interval` adds central type-7 limits
(default 95%) and `std` adds the population SD. All new columns appear
together. Missing or nonfinite predictors give NULL. Repeating the call
on identical rows reproduces values. Changing physical row order changes
which simulation stream a row receives.

With `saving(path)` alone the target name is unused. A new local
`.parquet` contains `observation_index`, `chain`, `draw` (zero-based
BIGINTs) and `value` (DOUBLE). Complete predictor rows appear in chain,
draw and current row order. A table with no complete rows produces an
empty file with the same schema. Existing files are refused. Publication
requires hard links on the destination filesystem.

## Limits

- At most 100000 source rows. N > P, P <= 24 counting the intercept and
  N times P² <= 20 million.
- 12 to 10000 retained draws per chain, 1 to 8 chains, 0 to 20000 burn-in
  sweeps and thinning 1 to 100. At most 40000 retained draws and 200000
  sweeps across chains. Total sweeps times P³ <= 300 million. Chains
  times draws² times (P+1) <= 2 billion for diagnostics.
- At most 100000 prediction rows and 12 million simulated responses
  (2 million when saving). Responses times predictor count <= 100 million.
  Unrepresentable arithmetic or exhausted rejection sampling fails the
  fit. A failed fit clears the active fit. Prediction errors preserve it.
