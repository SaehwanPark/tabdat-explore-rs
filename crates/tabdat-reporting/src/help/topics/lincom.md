# lincom

After `ivregress gmm`, `lincom lrprice + 1` tests a unit price elasticity
in a log-log model. Contrasts use the full fixed-weight sandwich and a
standard normal reference. Use `intercept` for an included constant.

After `xtgee` with `covariance(working)` or `covariance(sandwich)`,
`lincom _cons + 1.5 * logr - 3` compares a population linear index
with 3 at LOGR 1.5. With a log link this compares log means.
The selected covariance gives a normal z test and 95% limits.
A zero-variance contrast fails. See `help xtgee`.

After `sqreg`, `lincom q75__x - q25__x` uses paired draws to compare
slopes. A difference of fitted profiles can also include constants such
as `q75__intercept`. Approximate t inference uses N−K df per equation
or G−1 under cluster resampling. See `help sqreg`.

After `qreg`, `lincom farm + hhsize` estimates the difference between
two profiles that differ by one in each regressor. It uses the fitted
quantile's full covariance and normal 95% limits. Use `intercept` or an
unclaimed `_cons` for the constant. Zero sampling variance fails.

After `streg` or `stcox`, use `lincom expression` for an affine
combination of PH coefficients with normal inference. Include `intercept`
for a fitted constant. Additional covariance coordinates are `lnshape`
for Weibull, `lnfrailty` for the optional log frailty variance in an
exponential or Weibull fit and `gamma` for Gompertz. The fitted covariance includes their cross terms.

Use `lincom ui + 0.5 * rr_ui + 0.1 * dr_ui, hr` when moving UI receipt
from 0 to 1 at replacement 0.5 and disregard 0.1. Supply a nonzero change
in slope columns only. No offset, intercept or ancillary weights. The
result includes the log ratio, ratio, delta SE, 95% limits and two-sided
normal test of HR = 1. With frailty it conditions on a fixed frailty value.
After `stcox ..., exactp` the ratio compares conditional failure odds
within a risk set. See examples/mma17p4duration/ui_contrasts.md. The active model and sample
are reused, even if current data change. Singular contrasts fail.

After `bayes: regress`, `bayes: logit` or `bayes: sureg`, use the displayed
parameter names. The contrast is calculated on each joint posterior draw.
Results include the mean, SD, MCSE of the mean, equal-tail 95% credible
limits and the proportion strictly above zero. A constant contrast with
no sample variation fails. For logit the coefficients are on the log-odds
scale. `lincom y1__x1 - y2__x2` compares two Bayesian system slopes.

After `sureg`, use `outcome__variable` or `outcome__intercept`.
For example, `lincom y1__x1 - y2__x2` compares two slopes using the full
system covariance and an asymptotic standard-normal reference.

After `svy: regress`, `svy: logit`, `svy: logistic`, `svy: probit` or `svy: poisson`, use `intercept` or `_cons` for the constant.
Pointwise t inference uses design df (PSUs minus strata). For age and its
square age2, `lincom age + 80 * age2` estimates the slope at age 40.
Binary contrasts use coefficients on the linear index scale, including
log odds after `svy: logistic`. Survey Poisson contrasts use the log mean.

After `did`, use `did_interaction` and any fitted control names.
The absorbed effects are excluded. Unit CR1 uses G−1 degrees of freedom.

After `xtreg ..., re` or `mle`, `lincom _cons + 2 * x` uses the population
coefficient covariance and normal 95% limits. `intercept` names the
constant, with `_cons` as an alias unless it names a slope. Zero-variance
contrasts fail. Unit effects and variance components are excluded.

After `xtreg ..., be`, both `intercept` and `_cons` name the constant.
Inference uses the selected classical or HC1 mean-row covariance and
G-p-1 denominator df for G retained units and p slopes.

How to invoke:
`lincom <affine expression>`

What it does:
Estimate an affine combination of coefficients from the last supported fit.
Linear estimators use their covariance-based standard error, Student-t
statistic, two-sided p-value, reference degrees of freedom and 95% confidence
interval.
After `xtpoisson`, use FE slopes or RE slopes and `_cons`. Include `lnalpha`
for gamma RE or `lnsigma2` for normal RE to combine a log variance with
other parameters. `lincom x + lag1` uses the full retained covariance with a
normal z reference and 95% interval. A log variance of zero means variance one.
After Poisson or NB2, use the selected covariance with asymptotic standard-normal
z inference, a two-sided p-value and a 95% normal confidence interval;
`df_residual` is null. NB2 uses the mean block of the full joint beta/lnalpha
covariance, and `lnalpha` is not a mean coefficient.
After logit or probit, use the selected model-based, row-robust or one-way
clustered covariance with asymptotic standard-normal z inference and no residual
degrees of freedom. The combination is on the fitted linear index: log odds for
logit and the latent probit index for probit. It does not calculate odds ratios,
probabilities, contrasts or marginal effects; use `estat margins` for
probability-scale effects.
Use the displayed coefficient names; for regress/2SLS the constant is named
`intercept`. Native classical within FE additionally exposes its normalized
common intercept as `_cons`, including full intercept–slope covariance and
N-G-p DF. Unit-cluster FE retains slope-only inference/G-1 DF; common inference
is withheld, not replaced by a classical SE. See help xtreg; current-data changes do not refit these restrictions.

Examples:
- `lincom x`
- `lincom x1 - x2`
- `lincom intercept + 2 * x`
- `lincom 2 + x`
- `lincom _cons + 2.5 * lnwg` (after classical FE)

A prior successful supported fit is required. Nonlinear coefficient products,
unknown coefficient names and invalid expressions fail without changing the
fitted model or active data. A new failed regression clears the prior model.
Undefined inference (for example zero standard error) displays as `NA`.
This does not implement inference for parser-only estimator families.
