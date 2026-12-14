# predict

Installed syntax:
`predict newvar [, xb | stdp | xb se | xb interval | class | xbu | u | e | theta | residuals | pearson | deviance | pr | pr se | pr interval | pr outcome(code) [se | interval] | xb outcome(code) [se | interval] | stdp outcome(code) | prcond | prcond se | prcond interval | firststage | mean | median | mills | ycond | yexpected | expcond | expall | sigma | n | positive | n interval | mu [se | interval] | hazard | hazjump | martingale | cumhaz [se | interval] | survival [se | interval] | kpsurvival [se | interval] | pmf(k) | pmf(k) se | pmf(k) interval | cdf(k) | cdf(k) se | cdf(k) interval | pmf(cutoff_variable) | pmf(cutoff_variable) se | pmf(cutoff_variable) interval | cdf(cutoff_variable) | cdf(cutoff_variable) se | cdf(cutoff_variable) interval]`

After `sqreg` specify a reported equation, for example
`predict median, equation(q50) xb interval level(90)`. Use `xb`, `stdp`,
`xb se`, `xb interval` or `residuals`. Pointwise t limits describe the
fitted conditional quantile at current X. Only residuals need the outcome.

After `sureg` or `reg3`, use `equation(outcome)` to select an equation. The first
is the default. Use `xb`, `stdp`, `xb se`, `xb interval [level(95)]` or
`residuals`. Predictions require only that equation's current predictors.
Residuals additionally require its current outcome. Limits use the normal
reference for pointwise uncertainty in the fitted mean. After `reg3`,
use observed structural predictors, including endogenous terms. No
excluded instrument is needed for these conditional predictions.

Append a DOUBLE prediction column using retained coefficients on **current rows**:
- After `ivprobit`, `xb` and `pr` use the structural equation. `prcond`
  conditions on the endogenous regressor and first-stage residual.
  Both probabilities allow `se` or `interval [level(95)]`. `firststage`
  predicts the endogenous regressor from controls and the excluded instrument.
- After `fracreg`, `mean` or `pr` gives the conditional share, `xb` the index,
  `pr se` the delta SE and `pr interval [level(95)]` pointwise confidence limits
  for the mean on current rows. Only the predictor columns are required.
- After `bayes: sureg`, select `equation(outcome)` or use the first equation
  by default. `xb` gives the posterior mean of the regression function.
  `xb interval` adds pointwise credible limits. Only the selected predictor
  is needed. `posterior_predictive` includes correlated errors. Preserve
  the current row order between requests for the two responses.
- After `bayes: logit`, `predict p, pr interval` reports the posterior
  mean of the fitted probability and pointwise equal-tail credible limits.
  Omit `interval` for the mean alone. `posterior_predictive` simulates
  binary choices, so its mean is the fraction of ones across simulations.
- After `bayes: regress`, `bayes: logit` or `bayes: sureg`, use `predict name, posterior_predictive`.
  Each retained draw contributes one simulated response per complete
  predictor row. The mean goes in `name`. Add `interval level(90)` for
  `name_lower` and `name_upper` (central 90%, default 95%) and/or `std`
  for the population SD in `name_std`. Missing or nonfinite predictors
  yield NULL in every new column. The outcome is unnecessary.
- `predict name, posterior_predictive saving("draws.parquet")` writes
  one new file and leaves the table unchanged. Omit `interval` and `std`.
  See `help bayes_prefix` for the file schema and limits.
- After `eivlogit`, use `pr`, `pr se` or `pr interval [level(95)]`.
  These integrate over the latent predictor given the current noisy
  measurement. No outcome column is required.
- After `cvlasso`, `cvridge` or `cvelasticnet`, `xb` and `residuals` use
  the selected full-sample refit and every current predictor. Reserve
  separate test rows when measuring generalization.
- After `lasso`, `ridge` or `elasticnet`, `xb` uses all current candidate
  predictors even for a zero slope. After `postlasso`, it uses only
  selected predictors and the OLS refit. `residuals` also requires
  the current outcome. Nonfinite or missing inputs give NULL.
- After `bayes linear`, `xb` (default) uses current predictors and the
  empirical Bayes slope means and plug-in intercept. `residuals` requires
  the current outcome. See `help bayes`.
- After `did`, `xb` (default) gives the current control and treatment
  interaction component. It excludes the absorbed unit and time effects.
  The fitted panel declaration and input columns must still be present.
- After `xtlogit`, `xb` (default) gives the slope index without a unit intercept.
  `pr` conditions on the current complete unit's event count and `residuals`
  gives current y minus that probability. Both require the fitted panel
  declaration and complete y and x. Constant units give exact 0 or 1.
- After `cfregress`, `xb` (default) includes the first-stage residual
  recomputed from current regressors and instruments. `residuals` subtracts
  this augmented fit from the current outcome. No cluster key is required.
- After `hurdle`, `xb` (default) is the count log mean before truncation.
  `pr` gives P(Y>0), `positive` gives E[Y | Y>0] and `n` gives their product.
  Use `pmf(k)` or `cdf(k)` for unconditional probabilities and `residuals`
  or `pearson` for errors on the original scale. See `help hurdle`.
- After `zip` or `zinb`, use `xb` (default) for the count-component log
  mean, `n` for the unconditional mean or `pr` for the structural-zero
  probability. `pmf(0)` includes zeros from **both** processes.
  `pmf(k)` and `cdf(k)` take a fixed count. `residuals` and `pearson`
  require the current outcome. Both equations require current predictors.
  There are no intervals or standard errors. See `help zip` and `help zinb`.
- After `clad`, the default or `xb` gives the latent median index.
  `predict target, median` returns the observed median clipped from below at
  the fitted censoring limit. Both use the current predictor alone. Missing
  or nonfinite input gives NULL. See `help clad`.
- Explicit-formula NLS: default/xb/mean is the nonlinear formula mean on current
  X, not a latent linear index; residuals additionally require current y. Missing
  required inputs give NULL, arithmetic failure is atomic. Parameter-only means
  need no X. No auxiliaries or uncertainty; see help nl.
- After `qreg`, xb is the fitted conditional quantile. Residuals use the
  current outcome. `stdp` or `xb se` reports the pointwise SE. `xb interval`
  with optional `level(95)` gives normal confidence limits for the fitted
  quantile at current X. Missing or nonfinite predictors yield NULL for
  uncertainty requests. The limits exclude future outcome variation.
- Maximum score: `class` writes 0/1 values from the retained threshold rule;
  missing/nonfinite current predictors write NULL. This is sign classification,
  not a probability prediction or inferential interval.
- Supported regress/2SLS/linear GMM: xb (default) or residuals (outcome minus xb).
- After `xtreg ..., be`, classical `fe`, `re` or `mle`, use `stdp` or `xb se`
  for the pointwise standard error, or `xb interval [level(95)]` for the
  fitted index and limits at current X. Between and classical FE use t,
  RE uses normal limits. No unit or time key is needed. Missing or nonfinite
  predictors yield NULL. The limits exclude unit effects and future errors.
  Clustered FE lacks normalized common-intercept covariance and rejects
  index uncertainty. See `help xtreg`.
- Between (`xtreg ..., be`) uses current predictors for xb and current
  y minus xb for residuals. Missing required values give NULL. Fit-time
  mean predictions remain in the JSON regression report.
- Within FE: xb (normalized common intercept + current X beta), xbu (retained
  unit intercept + current X beta), u (normalized unit deviation), or e / residuals
  (current outcome minus xbu). **Use xbu for conditional fitted levels.**
- Linear RE (`xtreg ..., re` or `mle`) uses xb (default) for the population
  prediction. `residuals` gives current y minus xb, including the unit effect.
  Use `predict unit, u` for the retained random intercept, `predict fitted, xbu`
  for xb plus u, or `predict idio, e` for current y minus xbu.
  `predict weight, theta` returns the fitted quasi-demeaning coefficient.
  Use it with the original sample means to reproduce the transformation.
- For any `xtgee` fit with `covariance(working)` or `covariance(sandwich)`,
  `stdp` or `xb se` gives the index SE and `xb interval [level(95)]` gives
  normal pointwise limits. Use `mu`, `mu se` or `mu interval` for the
  population mean. The identity link preserves the index. A log link
  exponentiates the endpoints and multiplies the SE by the mean.
  These quantify parameter uncertainty at current predictors.
  For Poisson GEE use `n` for a point mean even without a selection.
  Future-count intervals and count probabilities remain unavailable.
- Gaussian GEE (`xtgee`): default/xb is the population marginal mean under the
  identity link. With the log link default/xb gives the log mean and
  `predict mu, mean` gives exp(Xb). Residuals subtract the response
  mean from current y. Prediction uses
  current numeric predictors without requiring group or time keys.
  Missing/nonfinite required inputs give NULL;
  unrepresentable finite-input results fail atomically. See help xtgee.
- Conditional Poisson FE (`xtpoisson ..., fe id(group)`): default/xb is the
  slope-only index; n and residuals use retained fitted-group normalization on
  current X, never renormalize the current subset. Unseen/missing/zero-total IDs
  give NULL means/residuals; xb does not require ID. The group logical type must
  match the fit. These are conditional predictions, not new-group/population
  forecasts. Point-only; see help xtpoisson for sample and work bounds.
- Shared-gamma Poisson RE (`xtpoisson ..., re id(group)`): xb includes the
  intercept; n and residuals use the marginal population mean, not posterior
  group effects. No current ID is required. Point-only, with atomic failures
  for unrepresentable finite-input results; see help xtpoisson.
- Logit: pr (probability) or xb (log odds). Factor indicators and their
  interaction products use the retained typed levels on current rows.
  Missing factor values or levels absent at fit time yield NULL.
  `pr se` writes the pointwise delta-method SE for the current-row probability.
  `pr interval [level(95)]` appends the point estimate and
  `<newvar>_lower`/`<newvar>_upper` columns from a normal interval on the
  retained latent-index scale transformed through the logit link.
- Probit: pr (Gaussian probability) or xb (latent index), with the same
  retained factor-level prediction rules and `pr se`/`pr interval` uncertainty
  options as logit; interval endpoints use the probit inverse link.
- After `mlogit`, select the outcome with `pr outcome(code)` or
  `xb outcome(code)`. Add `se` or `interval [level(95)]`. The index
  is relative to the base and `stdp outcome(code)` gives its SE.
  The base has a fixed zero index and an estimated probability.
- After `clogit`, `pr`, `pr se` and `pr interval [level(95)]` use
  complete current choice sets. One missing predictor blanks the whole set.
  Both choice models use the full fitted covariance and current predictors.
  Probability limits invert a pointwise normal interval for log odds against
  all other alternatives. `interval` appends the estimate plus `_lower` and
  `_upper` together. These limits describe parameter uncertainty.
- Ordered logit: `xb` writes the slope-only index and `pr outcome(code)` writes
  the probability of a retained outcome code. Both use current numeric
  predictors and leave missing or nonfinite rows NULL. See help ologit.
- Lower-censored Gaussian Tobit: xb (latent mean), pr (uncensoring probability),
  mean (observed censored mean E[max(lower,Y*)|X]). Not a truncated mean or count n.
  Missing/nonfinite current predictors give NULL; numerical failure aborts before
  publication. Current outcome values are unused. At most10000 current rows.
  No auxiliary prediction options; retained-X effects use `estat margins`.
- Lower-truncated Gaussian regression: xb (underlying latent mean), pr
  (population retention P(Y*>lower|X), NOT conditional probability1), mean
  (conditional truncated mean E[Y*|Y*>lower,X], NOT censored mean).
  Current X only; missing/nonfinite predictors give NULL. At most10000 current
  rows, point-only without auxiliary options. Unrepresentable conditional means
  fail atomically; finite xb/pr do not require an unnecessary Mills division.
  Retained-X conditional-mean effects use `estat margins`; see help truncreg.
- Heckman ML or explicit two-step: xb (latent X beta), pr (selection
  probability), mills (selection inverse Mills ratio), ycond
  (conditional-selected outcome mean) and yexpected (zero-filled
  contribution) use the modeled outcome scale. With a natural-log
  outcome, expcond gives the selected mean in original units, expall
  gives the all-row mean with zeros for nonparticipants. Sigma repeats
  the fitted latent error scale and needs no current variables.
  Current y/d are unused. xb needs only outcome X, pr and mills only Z.
  The four conditional or contribution means require both designs.
  Missing or nonfinite required regressors give NULL. A numerical range
  failure aborts atomically. At most 10,000 current rows, point estimates
  only. See help heckman for the Gaussian assumptions and formulas.
- Ordinary exponential `streg` uses `xb` for log hazard and `hazard` for its
  exponential. Both need only current X. `cumhaz` and `survival`
  also require current nonnegative time. They return zero and one at
  time zero. With `frailty(invgauss)`, `xb` remains the conditional PH index.
  The population hazard also requires time, reaching exp(xb) at zero.
  Cumulative hazard and survival integrate over the frailty distribution.
  These predictions use the retained fit without a refit.
- Native Weibull/Gompertz streg: xb (PH X beta), hazard (instantaneous hazard), cumhaz
  (cumulative hazard), survival (net exp(-H)). Timed modes require current X and
  the original time name, never event; xb requires current X only. Missing/nonfinite
  required inputs give NULL; complete finite negative time (or zero for Weibull)
  or unrepresentable requested results fail atomically. Gompertz time0 gives
  h=exp(xb), H0/S1; its xb excludes gamma*time, and negative gamma retains a
  positive infinite-tail survival mass, not identified causal cure. Genuine
  survival0 is allowed. At most10000
  rows, points only, no auxiliaries; no count n/binary pr/mean/residual semantics.
  With `streg ..., dist(weibull) frailty(invgauss)`, hazard/cumhaz/survival are
  marginal population predictions rather than posterior frailty-effect values.
  Net survival is not all-cause survival or competing-risk incidence. See help streg.
- Native Cox stcox: xb (raw PH X beta), cumhaz (Breslow or Efron cumulative hazard),
  survival (net exp(-H)), and kpsurvival (Kalbfleisch–Prentice product-limit
  survival, only after `stcox ..., kp`); no instantaneous hazard from baseline
  jumps. `xb` needs only current X. `martingale` subtracts the current
  integrated hazard from the current binary event. With Efron ties a
  failing row receives fractional exposure at a tied exit. `cumhaz`,
  `survival` and `hazjump` use full steps. For `exactp`, use Breslow
  steps at the conditional slopes. The resulting `martingale` is an
  exposure residual. `kpsurvival` uses the separate product limit.
  A model fitted with
  all exits as failures always uses 1 for this event. Other modes do not
  need the event. With `enter(start)`, use current entry and exit for
  cumulative hazards, both survival modes and martingales. Include failure
  knots strictly after entry through exit. `hazjump` uses exit and X.
  With `strata(group)`, every mode except `xb` also requires the current
  group with its fitted type. It selects the within-stratum baseline and
  reference means. An unseen key fails before publication.
  Time0/before-first gives H0/S1; after-last holds its last step, not a
  validated tail extrapolation. A terminal all-at-risk KP step has survival 0.
  Negative finite time/schema/numerical failures publish nothing; required
  missing/nonfinite inputs yield NULL. The reference includes all retained
  predictor means in the relevant stratum, including dummy means. `hazjump` gives the fitted increment
  at an exact failure time and zero elsewhere. After a predictor-free fit
  without `robust` or `cluster()`, `cumhaz`, `survival` and optional `kpsurvival` accept `se`
  or `interval [level(95)]`. Intervals add _lower and _upper atomically.
  At zero product-limit survival the SE and limits are NULL. See help stcox.
- Poisson and NB2: n (conditional mean exp(xb)), xb (log conditional mean),
  residuals (current outcome minus the current conditional mean), pearson
  (unscaled Pearson residual), or deviance (signed square root of the family
  unit deviance). Pearson uses `(y-mu)/sqrt(mu)` for Poisson and
  `(y-mu)/sqrt(mu+alpha*mu^2)` for NB2, with retained alpha. Deviance uses the
  Poisson unit deviance `2*(y*log(y/mu)-(y-mu))` or NB2 unit deviance
  `2*(y*log(y/mu)-(y+1/alpha)*log((1+alpha*y)/(1+alpha*mu)))`; the `y=0`
  terms use their zero-count limits. These are scored on current rows using
  retained mean coefficients, current outcome/predictors and any current fixed
  offset/exposure. Missing/nonfinite inputs and undefined residuals give NULL;
  a present outcome outside the exact supported count domain fails atomically.
  A zero fitted mean gives NULL Pearson, zero deviance when y is zero, and NULL
  deviance when y is positive. Covariance selection does not change residuals;
  they are not standardized/studentized residuals or leverage diagnostics.

**Bare predict remains xb for regression families.** Maximum score requires
explicit `, class`. Request binary probabilities with `, pr` or count means with
`, n` explicitly. Count means are not probabilities
or integer draws; do not clip at one. `pr` is not Poisson prediction and `n` is
not supported after linear/binary fits. NB2 also supports n/xb and explicit pmf(k)/cdf(k), not binary pr. Prediction kinds cannot be combined.

Example (after loading numeric x/y):
- `regress y x`
- `predict fitted`
- `predict fitted_explicit, xb`
- `predict fitted_se, stdp`
- `predict fitted90, xb interval level(90)`
- `predict residual, residuals`
- `head 8`
- `export predictions.csv`

## Maximum-score example

Load data with a binary `charter` outcome and a numeric `lnrelp` predictor.

- `maxscore charter lnrelp`
- `predict predicted_charter, class`
- `head 5`

Count example:
- `poisson visits age income, robust`
- `predict expected_visits, n`
- `predict response_residual, residuals`
- `predict pearson_residual, pearson`
- `predict deviance_residual, deviance`
- `predict log_mean, xb`
- `predict p0, pmf(0)`
- `predict p0_se, pmf(0) se`
- `predict p0_interval, pmf(0) interval`
- `predict at_most_two, cdf(2)`
- `predict at_most_two_se, cdf(2) se`
- `predict at_most_two_interval, cdf(2) interval level(90)`
- `predict future_count, n interval level(90)`

Data and model notes:
- No refitting or estimation-sample filtering: excluded rows can receive
  predictions if their current predictors are available. Outcome values do not
  matter except for residuals. Poisson/NB2 response residuals use the current
  outcome and fitted conditional mean. Weight/cluster columns are not needed,
  except the fitted unit identifier for FE conditional predictions.
- xb requires the original predictor names. Renaming/dropping a required column
  does not rewrite the model: restore it or deliberately refit. Retained-X
  `estat margins` remains separate from these current-row predictions.
- A clustered Poisson/NB2 prediction still needs mean predictors only, not the
  outcome or current cluster ID. Original groups/covariance remain retained for
  `estat margins` and pointwise mean inference.
- Within-FE xbu/u/residuals/e and linear RE xbu/u/e/theta require the
  original ID name and exact logical type,
  but no current time column. Missing/nonfinite/unestimated IDs yield NULL, not
  zero effects. Both u and theta need only the ID. xb needs no ID. Effects
  and centers come from the joint estimation sample and never change with current
  rows. Unsupported options, missing columns or ID type mismatch fail atomically.
  Missing/nonfinite required panel values and overflowing calculations yield NULL.
- Plain numeric OLS/2SLS/linear GMM/quantile points retain native SQL NULL/NaN/infinity arithmetic. Binary/count
  nonfinite or unrepresentable indices yield NULL. Stable binary links avoid
  exponential overflow. With plain `n`, Poisson/NB2 overflowing means yield
  NULL and exponential underflow gives zero. The `mu` checks below are stricter.
- `newvar` must not exist. Choose a fresh name or deliberately drop an output;
  there is no replacement. A prediction failure leaves data/labels/model intact.
  A failed new runtime fit clears stale estimation, so successfully refit before
  predicting again.
- Terminal/--text confirms dataset dimensions. CLI-v1 `PredictionResult` contains
  dataset metadata, not vectors; inspect with head/tail or save/export values.

After `poisson` and `nbreg`, use `mu` for the fitted conditional mean.
`mu se` gives the delta SE and `mu interval [level(95)]` exponentiates
the pointwise normal limits for the log mean. `stdp` and `xb se` give
the log-mean SE and `xb interval` gives its confidence limits. Use the
selected model, robust or cluster covariance, including the mean block
of the joint NB2 covariance. The current offset or log exposure is fixed.
Missing or nonfinite inputs and nonpositive exposures produce NULL.
An unrepresentable mean, SE or endpoint fails the request atomically.
The work limit is 100 million current rows times squared mean parameter
count. Use `n interval` for discrete future-count quantiles.

After `svy: poisson`, `mu` gives the fitted count mean. Use `mu se` for
its delta-method standard error or `mu interval [level(95)]` for confidence
limits on this mean. The limits exponentiate the pointwise design t
limits for `xb`. `n` alone is an alias for the point mean. Future-count
`n interval` is unavailable after survey Poisson. `xb` is the default.

After `svy: logit`, `svy: logistic` or `svy: probit`, use `pr` for a
probability, `pr se` for its delta-method standard error or `pr interval`
for transformed pointwise design t limits. The default is `xb`, the
linear index. Survey binary models also accept the index options below.

After `ivregress gmm`, `stdp` and `xb se` use the full fixed-weight
sandwich. `xb interval [level(95)]` gives pointwise normal limits at
the current structural regressors. Only `residuals` also needs the outcome.
The limits condition on supplied endogenous values and omit future noise.
They assume strong instruments and valid moments.

After `regress`, `ivregress 2sls` or `svy: regress`, use `stdp` or `xb se` for sqrt(x'Vx).
`xb interval [level(95)]` publishes the index, _lower and _upper columns
together using a Student t critical value with N−K degrees of freedom,
G−1 for a clustered fit or PSUs minus strata after survey regression.
Survey predictions include current rows outside the original domain.
The original domain, weight and survey keys are unnecessary for scoring
unless they are predictors. Use a level strictly between 0 and 100.
These pointwise limits measure coefficient uncertainty at fixed current x.
They omit individual outcome variation. For 2SLS they describe the
structural index at the supplied endogenous regressor. They do not supply
weak-instrument-robust coverage. The fit keeps its original covariance,
intercept, factor coding and interactions. Current weights, groups, instruments
and outcomes are unnecessary unless also regressors. Missing or nonfinite x,
unseen levels or nonfinite products give NULL. Overflow of the estimate, SE
or limits fails before publication. Work is limited to 100 million current
rows times squared parameter count. An intercept counts as one parameter.

Binary `se` and `interval` require explicit `pr`; they cannot be combined.
The retained model-based, independent-row robust or one-way clustered
covariance is used as selected at fit time. Predictors are treated as fixed;
these are parameter-uncertainty measures, not future-outcome prediction
intervals, simultaneous bands or covariate-distribution uncertainty. Bounds
remain in [0,1] and can be asymmetric. A zero delta variance returns zero SE
and point bounds. Missing/nonfinite predictors and unseen factor levels produce
NULL in each requested output. Target/bound collisions or numerical/publication
failures leave data and fit unchanged. Current rows excluded during fitting can
still be scored when their predictors are available.

Not installed for the other families: binary residuals, spatial_lag,
general std/interval/level()/saving() prediction, or
count cutoffs beyond the bounded integer 0..100000. Only the documented
family-specific uncertainty modes are available.
`probabilities` is not an accepted option spelling. Discovery/parser breadth does not
imply an installed workflow for other families.

Count response residuals:
- After native Poisson/NB2, `predict residual, residuals` writes the raw current-row
  response residual `y - exp(xb)`. It uses the retained mean coefficients and
  current predictors plus the fitted offset/exposure. It does not use covariance
  or dispersion uncertainty and is not a Pearson, deviance or standardized
  residual.
- The current outcome column must be present and numeric. Missing/nonfinite
  outcomes or model inputs produce NULL. Finite outcomes must be exact counts in
  the family domain (Poisson 0..2^53-1; NB2 0..100000); other finite values fail
  atomically. Predictions cover current rows, including rows excluded at fit.

Count distributional probabilities:
- After Poisson/NB2, `predict p, pmf(k)` means P(Y=k); `cdf(k)` means P(Y<=k),
  conditional on current X and any fitted offset, using retained coefficients
  and NB2 alpha. k may be an integer literal0..100000 or the name of a current numeric
  cutoff variable. Choose one prediction kind. Missing cutoff values produce NULL;
  noninteger, negative or greater-than100000 values fail before adding the column.
- `predict p_se, pmf(k) se` writes the pointwise delta-method SE for P(Y=k)
  instead of the probability; `predict cdf_se, cdf(k) se` does the same for
  P(Y<=k). Use separate commands for point values. The `se` option is also
  supported with a current cutoff variable. SEs use the covariance selected by
  the retained fit, including NB2's joint beta/lnalpha covariance. Current
  predictors and fixed offsets/exposure are treated as known. This is parameter
  uncertainty for the conditional probability, not future-count variation or a
  confidence interval.
- Add `interval [level(95)]` to a PMF/CDF request to append the point estimate
  and two columns named `<target>_lower` and `<target>_upper`. These are
  pointwise logit-Wald intervals using an asymptotic normal critical value and
  the same retained covariance as the SE. Current predictors and fixed
  offsets/exposure are treated as known. Levels must be strictly between 0 and
  100 and yield a finite normal critical value. Endpoints remain in [0,1]; separate
  PMF intervals need not sum to one, and CDF intervals need not be monotone
  across cutoffs. They are parameter-uncertainty intervals, not future-count
  prediction intervals, simultaneous bands or a guarantee of the fitted law.
  Zero means and zero transformed variance return the point estimate at both
  endpoints. Name collisions among the point/lower/upper columns fail before
  any of them are published.
- Add `interval [level(95)]` to `n` after Poisson/NB2 to append the conditional
  mean and `<target>_lower`/`<target>_upper` columns atomically. Bounds are the
  discrete equal-tail quantiles under the fitted Poisson/NB2 law, with mean and
  NB2 alpha fixed and current predictors plus offsets/exposure held fixed. The
  lower endpoint is the first count whose CDF reaches `(100-level)/200`; the
  upper endpoint is the first count whose survival above it is at most that
  tail. Discreteness makes attained coverage at least nominal. This interval
  describes future-count variation and does not include parameter uncertainty
  from the retained covariance. Count bounds are integers stored as DOUBLEs;
  they are limited to 0..100000, and requests beyond that support fail before
  publication. Missing/nonfinite current model inputs give NULL in all three
  columns. Search work is capped at 10,000,000 CDF-prefix terms across current
  rows. Levels must represent two distinct equal tails.
- For cutoffs above 99, a single prediction may add at most 10,000,000 cutoff
  increments across rows with usable model inputs. SE requests count recurrence
  and gradient work; NB2 CDF SEs can charge up to four cutoff passes. Intervals
  can charge up to seven passes for NB2 CDFs. Exceeding
  the limit fails before adding the column. `estat countprob` keeps its separate
  1..100 tail limit.
- These assume the full fitted law, not merely a valid conditional mean or
  robust covariance. PMF/CDF SEs and intervals use that selected covariance
  but do not establish the distributional law; calibration guarantees and
  formal tests are not provided. `estat countprob` remains an ORIGINAL
  retained-sample summary; these predictions apply to current rows, including
  rows excluded at fitting.
- Current outcome/cluster columns are unnecessary; fitted offsets are required.
  Missing/nonfinite or overflowing indices/means produce NULL. Exponential
  underflow to zero uses a point mass at zero. Probability or gradient numerical
  failure aborts before publication, leaving data/labels/fit unchanged. Empty data works.
- Example: `poisson visits age, offset(log_time)` then
  `predict future_count, n interval`, `predict p0, pmf(0)`,
  `predict p0_se, pmf(0) se`, or `predict p0_interval, pmf(0) interval`.
  Also try `predict at_most_two, cdf(2)` and
  `predict at_most_two_interval, cdf(2) interval level(90)`. For current
  cutoffs, generate a numeric integer column and use
  `predict at_most_k_interval, cdf(k) interval` or
  `predict p_k_interval, pmf(k) interval`.
  Inspect/export the appended DOUBLE columns.
  See examples/count-probability/README.md for a complete Poisson/NB2 workflow.
- After either `logit` or `probit`, use `predict p_se, pr se` or
  `predict p_interval, pr interval level(90)`. The interval command appends
  point/lower/upper DOUBLE columns; inspect them with `head` or `export`.
  These are current-row conditional-on-X parameter intervals using the fit's
  selected covariance.
