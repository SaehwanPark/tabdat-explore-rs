# xtgee

`xtgee y xvars, family(gaussian) link(identity) corr(independent|exchangeable) id(group)`

Fits bounded, unweighted Gaussian identity-link population-averaged GEE models
with independent or exchangeable within-group working correlation. All four
options are required. The two log-link forms and time-keyed AR(1)
and unstructured correlations are described below. Other correlations, weights, offsets, factors
and survey design are not supported. No time variable is needed for independent
or exchangeable correlation. Complete finite outcome, predictor and group rows
are used; singletons remain. Up to 40,000 candidate rows, 32 numeric slopes,
10,000 groups and 20,000,000 row-parameter-squared units are allowed. There must
be more groups than parameters.

For independent correlation, `R=I` is fixed and no within-group pair moments
are estimated. Coefficients equal OLS on the same joint-finite rows. The working
scale is RSS/N and working covariance is `(RSS/N)(X'X)^(-1)`. The separately
reported raw group-score sandwich is
`(X'X)^(-1) sum_g (X_g' e_g)(X_g' e_g)' (X'X)^(-1)`; it has no G/(G-1) or
HC1 multiplier. Normal95 coefficient inference and the asymptotic slope
chi-square test are reported. Singleton groups are valid. The distinct native
command requires an estimable design and group sandwich. Its uncorrected
covariance differs from the Chapter21 independent SQL composition's G/(G-1)
adjusted sandwich.

Scale is residual sum of squares/N. Correlation is the sum of within-group
ordered residual cross-products divided by scale times the number of ordered
pairs for exchangeable correlation. Admissible negative correlation is
supported. Nonpositive scale, non-positive-definite working correlation,
singular design or nonconvergence fails rather than being clipped or replaced
by a random-effects model.

By default both the inverse-working-bread and **uncorrected** group-sandwich covariance
are reported separately, with normal95 coefficient inference and chi-square
slope Wald tests. No HC1/CR1, N-K or G-1 correction, likelihood or survey-design
interpretation is implied.

`predict mean`, `predict index, xb` and `predict residual, residuals` use the
owned marginal mean model and current predictor values; mean and index coincide
under the identity link. Residuals also require current y. Group IDs are not
needed for prediction. For mean uncertainty, select a covariance as described
below. Posterior group effects are unavailable. A failed Gaussian GEE fit leaves the previous estimation state unchanged.

Independent results identify `correlation_structure: independent`,
`correlation: fixed_identity` and working covariance
`rss_over_n_times_inverse_x_prime_x`. Named reports distinguish
`working_gaussian_independent` from `unit_sandwich_uncorrected`.

## Select a covariance for postestimation

```text
xtgee pat logr, family(poisson) link(log) corr(exchangeable) id(id) covariance(sandwich)
lincom _cons + 1.5 * logr - 3
test (_cons + 1.5 * logr = 3) (logr = 0.55)
predict eta_se, stdp
predict fitted, mu interval level(90)
predict mean_se, mu se
```

Append `covariance(working)` or `covariance(sandwich)` to any supported
`xtgee` fit. The report keeps both matrices and labels the choice for
`lincom`, `test`, `stdp`, `xb se`, `xb interval` and `mu` predictions.
Omitting it keeps point predictions and leaves inference unselected.
Refit to switch. Named reports require their own covariance choice.

Use `_cons` and the displayed slopes for affine restrictions. The
example compares log expected patents at LOGR 1.5 with 3, then jointly
tests that target and elasticity 0.55. `lincom` gives a normal z test
and 95% limits. `test` gives a Wald chi-square with one df per
independent restriction. The working matrix requires its variance and
correlation assumptions. The sandwich requires many independent groups
and uses exactly the fitted correction. Both assume a correct marginal
mean. Rank-deficient restrictions and zero-variance contrasts fail.

`predict m, mu` gives the marginal mean. Use `mu se` for its standard
error or `mu interval [level(95)]` for pointwise limits. On the identity
scale these agree with `xb`. With a log link the delta SE is exp(Xb)
times `stdp` and the endpoints exponentiate the normal index limits.
These limits describe uncertainty in a population mean. Future
individual outcomes and group effects are outside their scope.

Predictions use only current numeric regressors. Missing or nonfinite
regressors give NULL. Name conflicts and unrepresentable limits fail
before publishing columns. The limits are 40,000 current rows and
20,000,000 rows times squared parameter count, including the constant.
See examples/mma21p1panel/gee_intervals.md for hours and patent fits.

## Select the group correction for Gaussian identity-link models

```text
xtgee y x, family(gaussian) link(identity) corr(independent) id(person) sandwich(adjusted)
estimates store adjusted, covariance(sandwich)
```

Append `sandwich(adjusted)` to any Gaussian identity-link form below or
above to multiply the full unit-score covariance by G/(G−1), with G the
number of retained groups. The option applies to independent, exchangeable,
AR(1) and both unstructured methods. Coefficients, scale, working covariance
and point predictions stay fixed. Sandwich standard errors multiply by the
square root of that factor. Normal z tests, intervals and the slope Wald
chi-square test use the adjusted matrix. The correction does not supply
Student t or few-cluster inference.

Omit the option for the raw sandwich. `estimates store` uses the fitted
choice. Both log-link models already specify their group correction and
reject the identity-link option.

## Gaussian log link with independent working correlation

`xtgee y xvars, family(gaussian) link(log) corr(independent) id(group)`

The population mean exp(Xb) solves the unweighted nonlinear least-squares
equations. The response can be signed and must include a positive value.
The initial intercept is log(mean(max(y,0))) and the initial slopes are zero.
The guarded Gauss-Newton solver checks a regular local minimum, normalized
score and relative step at most 1e-13. It makes no global uniqueness claim.

The working covariance uses RSS/N times the inverse Jacobian cross-product.
The group-score sandwich multiplies by G/(G-1) with no other df correction.
Both report normal z, 95% intervals and chi-square tests of the slopes.
Working inference assumes constant variance and independent observations.
Both rely on a correctly specified mean and independent groups. Neither
supplies a Gaussian likelihood, a count distribution or a few-cluster test.

Use `predict mu, mean` for exp(Xb), default or `predict eta, xb` for Xb and
`predict e, residuals` for y minus exp(Xb). Current group IDs are unnecessary.
Use `estimates store NAME, covariance(working)` or `covariance(sandwich)`.

This form allows up to 10,000 candidate rows and 1–31 numeric slopes.
The intercept is required. Complete finite rows must supply more groups than
parameters. Singletons and unequal group sizes are allowed. The NLS work
limits apply to the exponential expression (2 plus 4 nodes per slope).
An unidentified fit, nonpositive scale, indeterminate group variance or
failed convergence leaves the previous model unchanged.

## Gaussian identity-link: AR(1) correlation

`xtgee y xvars, family(gaussian) link(identity) corr(ar1) id(group) time(timevar)`

Every entity must have one complete row for each of the same 2–10 consecutive
integer time values. Time is checked before conversion to floating point.
There must be more entities than coefficients, including the intercept. The
other Gaussian candidate and parameter limits apply.

The estimator orders periods by time within entity, permits either sign of
lag-one rho, and estimates it from adjacent residual products divided by the
pair count and Pearson RSS/N scale. The working matrix has entries
`rho^abs(t-s)`. Success requires an estimable GLS design, positive scale,
nonsingular working correlation, estimable sandwich inference and a converged
score. Failed fits preserve the data and retained model.

The default report gives working and uncorrected entity-score covariance, normal95
intervals and slope Wald chi-square inference. Use
`estimates store NAME, covariance(working|sandwich)` to choose one covariance
report. The model supports current-row marginal means, linear indices and residuals
and uses no time or entity keys for those predictions. The Chapter 21
historical-comparison composition applies a G/(G−1) sandwich multiplier.
Use `help bootstrap` for a whole-entity pairs bootstrap that refits rho.

## Gaussian identity-link: unstructured correlation

`xtgee y xvars, family(gaussian) link(identity) corr(unstructured) id(group) time(timevar)`

By default this retains a period-standardized unstructured fit. It requires complete finite
outcome, predictor, entity and numeric time rows; unique entity/time pairs; and
the same balanced grid of 2..10 ascending time values for every entity. It
allows up to40,000 rows,32 numeric slopes and10,000 entities under the same
row-parameter resource bound. Missing model/time/entity values, duplicate keys,
incomplete groups, a rank-deficient design or a non-positive-definite moment
correlation fail without changing the active dataset or previous estimate.

This TabDat variant standardizes the residual cross-product matrix by its
period-specific diagonal moments and fixes the correlation diagonal at1. It
differs from the pooled residual-square denominator in the current Stata
`xtgee` manual and does not reproduce the original author log on MOM.dat; do not
use it as evidence of Stata estimator parity. The Gaussian scale is residual
sum of squares/(N−K), where K includes the intercept. No clipping, shrinkage or
projection repairs a failed working matrix. The default report retains the full
correlation matrix, working covariance and **uncorrected** panel-cluster
sandwich covariance. It applies no G/(G−1), HC1 or separate sandwich multiplier
and uses normal95 coefficient inference.

`predict index, xb` and `predict residual, residuals` use the retained marginal
mean model and current predictor values; residuals also require current y.
Named reports require the same explicit `covariance(working|sandwich)` choice
as exchangeable Gaussian GEE. The original MOM source reports N=5,320,
G=532, lnwg slope0.0910023, working SE0.0137712 and panel-robust SE0.0501344.
Its table number conflicts between the source header (21.6) and executable
output (21.7); the source's unstructured bootstrap is commented out and its
final listing fails, so no bootstrap result is provided.

### Pooled sensitivity fit

`xtgee y xvars, family(gaussian) link(identity) corr(unstructured) id(group) time(timevar) moments(pooledpivot)`

Use this option to examine a common denominator across periods. The
off-diagonal moments are period-pair residual products averaged over groups
and divided by RSS/N. The diagonal is one. If this candidate matrix is
indefinite, the fit can give some periods zero weight in the estimating
equation. Check the printed times and score row count before interpreting
the result. Every period still contributes to the moments, scale and
predictions. This option is never selected automatically.

At each update, choose the largest positive remaining diagonal pivot,
breaking exact ties by earliest time, and stop at 1e-12. At least two
periods, a full-rank weighted design and a stable final selection are
required. Working and raw unit-sandwich inference condition on the chosen
block and omit uncertainty from period selection. Neither gives a nominal
coverage guarantee at a change in the selected periods. The historical
implementation is unverified.

Run `bootstrap y xvars, model(gaussian_pooled_pivot_gee) diagnose cluster(group) time(timevar) seed(10001) reps(500)`
to inspect selection frequencies and failed refits on the current data.
See `help bootstrap` for how successful attempts are counted.

## Named comparisons

Immutable reports require an explicit covariance choice.
`estimates store pa, covariance(working)` or
`estimates store pa_robust, covariance(sandwich)`. Plain store is rejected because
both inference variants are retained, not implicitly selected. Table comparison
labels normal inference and the covariance; it supplies no GEE likelihood/R² or
fit restoration. The active GEE model/predictions are unchanged. See `help estimates`.

## Poisson log-link: balanced selected groups

`xtgee y xvars, family(poisson) link(log) corr(exchangeable) id(group)`

Fits a bounded count marginal mean exp(X beta). Uses the same joint-finite
sample and candidate resource caps as Gaussian GEE, but requires selected
integer counts0..100000, positive total count and **balanced selected groups of
common size T>=2**. Missingness may make selected groups unbalanced; such data
fail, not silently become complete firms. Zero-total groups remain; G must exceed
the intercept-plus-slopes count. Negative admissible rho is supported.

With Pearson residuals e=(y-mu)/sqrt(mu), legacy balanced normalized correlation
is (sum_g(sum_t e)^2-sum e^2)/((T-1)*sum e^2). Pearson RSS/N only normalizes
correlation: **working variance scale is fixed1**. Both inverse-expected-GEE-bread
working covariance and separate **G/(G-1) group-score sandwich** are reported,
with normal95/z and chi-square slope-Wald inference. No extra N-K correction or
G-1 t distribution. Sandwich interpretation requires independent groups/correct
mean; working inference additionally needs its variance/correlation assumptions.
Few-group reliability or causal interpretation is not established.

Uses an internal pooled Poisson start and at most100 full expected-Fisher steps,
fit index restricted to[-40,40]. Reports final relative RMS-coordinate step and
coordinatewise score normalized by one plus absolute whitened row contributions.
Degenerate/near-boundary correlation, roundoff-dominated Pearson/sandwich variance,
singular design, nonfinite updates or nonconvergence fail; no clipping, ridge,
pseudoinverse or fallback model. No joint likelihood, LR, R² or nuisance-rho SE.

`predict mean, n`, `predict index, xb`, `predict residual, residuals` use actual
owned GEE coefficients and current numeric predictors; residuals need current y.
Current IDs are not required. Missing/nonfinite predictors yield missing output;
unrepresentable mean/residual fails before adding a column. No group effects,
PMF/CDF, future-count intervals, `std` or saved draws. To store one or both reports
from this fit, use `estimates store work, covariance(working)` and
`estimates store robust, covariance(sandwich)`. The sandwich uses G/(G−1).
Plain store is rejected. A failed new Poisson
GEE fit clears stale estimation but preserves data/labels/stored reports; parser,
prediction and store errors preserve the current fit. Gaussian behavior is not
changed. The bounded original patents companion is independently validated;
historical slope/stopping/bootstrap and remaining textbook illustrations are
separate unresolved requirements.
