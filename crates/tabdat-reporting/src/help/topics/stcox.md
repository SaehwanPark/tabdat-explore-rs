# stcox

`stcox time [xvars], failure(event) [enter(start)] [strata(group)] [breslow | efron | exactp] [robust | cluster(group)] [kp] [hr | nohr]`

Choose `hr` to display hazard ratios in predictor order. `nohr` selects
the default PH coefficients. A ratio is exp(b) for a one-unit change
holding other predictor columns fixed. It uses a delta-method standard
error, the log-scale z test of HR = 1 and exponentiated 95% confidence
limits. Compound changes need all related columns, including interactions.
JSON preserves the coefficients and adds `hazard_ratios` only with `hr`.
At least one predictor is required for `hr`. See
examples/mma17p4duration/hazard_ratios.md for all four models.
Use `lincom`, `lincom expression, hr` and `test` to compare profiles
and jointly test restrictions with the retained covariance.

After `stset`, use `stcox [xvars] [, strata(group)] [breslow | efron | exactp] [robust | cluster(group)] [kp]`.
The declaration supplies exit, entry and event. `id()` checks for overlap.
Request `cluster()` explicitly for covariance grouped by subject.
For example, `stset duration, fail(failed=1)` then `stcox, kp`.

Use `strata(group)` to estimate common slopes with separate baseline
hazards. Risk sets, ties and baseline means are local to each stratum.
Keep the stratification variable out of the predictors. Compare profiles
within a stratum. A subject can switch strata at interval boundaries.
`cluster(id)` still sums the subject's scores across those strata.
The PH diagnostic uses pooled time transforms with local risk sets.

Use one numeric, Boolean or text key. Missing and nonfinite keys drop
from the fit. Predict with the same key type and current values except
for `xb`, which needs no key. A missing key gives NULL and an unseen
key fails the prediction. A stratum with no failures retains a flat
curve. Use `stcox, strata(ui) kp` after `stset` for separate unadjusted
curves with pointwise uncertainty. See examples/mma17p4duration/strata.md.

After a model-based fit, `estat phtest` uses the original tie rule and
risk sets for a joint time-interaction score test. Add `detail` for
one test per predictor. Use analysis time by default or choose
`log`, `rank` or `km`. Ranks include all exits with average ranks for
ties. The KM transform uses the estimated failure probability just
before an event. Tests require predictors, at least two failure times,
identifiable time interactions and model-based information. Explicit
robust and cluster fits cannot supply this reference. A large p-value
does not establish proportionality. See examples/mma17p4duration/ph.md.

Unweighted Cox proportional hazards with no intercept. Entry defaults
to zero. Omit the tie option or use `breslow` to count all same-time
failures and censors in the denominator throughout the step. Without
predictors this gives Nelson–Aalen cumulative hazard. Choose `efron`
to reduce the tied failures' contribution gradually.
See examples/mma17p4duration/efron.md.

For discrete times, `exactp` conditions on the count of failures within
each risk set. It compares the observed failing subset with every subset
of that size. Use model-based covariance only. Choose one tie option.
`exactm`, `robust` and `cluster()` are unavailable with `exactp`.
`hr` and `lincom ..., hr` then report conditional failure odds ratios.
The ordinary baseline and `martingale` use full Peto–Breslow exposure at
the fitted slopes. The latter is a prediction residual. The score test
uses the conditional subset moments. `kp` still solves its own equation.
See examples/mma17p4duration/exactp.md.

For `exactp` with predictors the limit per evaluation is 5 million
subset updates and 1 billion scalar updates. Each subset update counts
1 + K + K(K+1)/2 scalars. With zero entry count rows times the largest
informative tie within each stratum. With delayed entry count the sum
of risk size times failures over informative ties. A single failure
or complete depletion needs no subset table of its own.

```text
stcox spell age ui, failure(censor1) efron
estat phtest, detail
predict h, cumhaz
predict m, martingale
```

With `efron`, `cumhaz`, `survival` and `hazjump` use the full sum of
substeps. For `martingale` at a tied event with d failures, each failure
has remaining exposures 1, (d−1)/d, ..., 1/d. A same-time censor retains
full exposure. The product-limit baseline still uses its own equation
with the fitted coefficients. In a predictor-free fit it gives Kaplan–Meier.

Use `enter(start)` for risk intervals. Each retained row must have
`0 <= start < time`. It contributes exactly when `start < t <= time`.
A change at t takes effect after events at t. Covariates are constant within
each row. Split a subject at the change times and verify that the subject's
intervals do not overlap. Each row is counted separately. Gaps are allowed.
A group identifier for covariance does not enforce a subject history.

```text
stcox stop age year surgery transplant, failure(event) enter(start) cluster(id) kp
predict expected, cumhaz
predict error, martingale
predict conditional_s, survival
```

For a start-stop fit, `cumhaz`, `survival`, `kpsurvival` and `martingale`
use current entry and exit. Integrate the retained steps over the current
interval only. These survival predictions condition on reaching entry.
Multiply successive conditional survivals for a complete covariate path.
`hazjump` requires current exit, X and any stratum key. `martingale` also requires the
current exact binary event and returns event minus the integrated hazard at its effective exposure.
A missing required input produces NULL. A finite invalid interval or event
fails before publishing any column. See `examples/heart-cox`.

Joint finite time/event/X rows enter the sample before positive-time and exact
binary event validation; invalid retained support errors rather than silently
deleting observations. Include entry and the cluster key in this common
sample when specified. Missing or nonfinite cluster keys exclude their row.
Use numeric, text or Boolean groups. Delayed entry also limits N times
distinct failure times and the sum of risk counts times K squared to
20 million each. At least one failure and full centered-design rank are
required; constant design directions are not identified. N<=10000, K<=64, N>K,
N*K*K<=20000000; robust additionally needs N>=2. Bounded strict Newton convergence
and regular undamped information are required; separation/identification failures
do not publish a fit. Executed fit attempts clear stale inference, not data/labels.

Model-based inverse partial-likelihood observed information or robust full
efficient martingale-score sandwich times N/(N-1), independent-spell asymptotic
normal 95% coefficient intervals. Use `cluster(group)` in place of `robust`
to sum complete row scores within G independent groups before forming the
sandwich. The multiplier becomes G/(G-1). Require G >= 2. Withhold the
joint Wald test for K >= G. For repeated rows per subject, `cluster(id)`
allows dependence within subjects. `robust` alone treats rows as independent. Zero-slope Wald uses the selected covariance
and withholds rank-limited references. The same-sample zero-beta null gives a
partial-likelihood ratio; robust fits withhold its p-value/reference. Partial
likelihood is not a duration density or a cross-family AIC comparison.

The retained baseline reports failure knots, risk/event counts, log/natural
increments and cumulative H, and exp(-H). Its reference vector is all retained
predictor means within the risk stratum (including dummy means), in predictor order, not dummy-zero R
centering. Unrepresentable natural quantities are NA/JSON null; log values remain
finite. The predictor-free model offers pointwise uncertainty as described below.

The optional `kp` flag also retains a Kalbfleisch–Prentice product-limit baseline
at each failure time. Use `predict target, kpsurvival` after this fit to score
current X and time (including entry if specified). The prediction uses the same
right-continuous step convention and centered reference as the other modes.
At a terminal all-at-risk failure, survival is exactly zero and
log(-log(survival)) is unavailable; JSON reports this as null. Without `kp`,
`kpsurvival` is rejected and ordinary `survival` remains the
exp(-H) prediction.

`predict target [, xb | cumhaz | survival | kpsurvival | hazjump | martingale]` uses CURRENT X; cumhaz/survival/kpsurvival also
use CURRENT time but never event. Only martingale needs event. `hazjump` also needs the current time and
returns the fitted cumulative-hazard increment scaled to current X at an exact
failure time, zero elsewhere. Each tied row gets the same baseline increment. The retained baseline is right-continuous,
including ties; on entry-zero fits, time zero or a time before first failure gives H0/S1 and times after the last
failure hold the final step, not a validated tail extrapolation. Missing/nonfinite
required inputs yield NULL; negative finite time, schema/support/overflow or
existing-target errors publish nothing and preserve fit/data/labels/order.
Survival0 is valid even if cumulative H is unrepresentable. xb needs no time or
event column. At most10000 current rows; typed DOUBLE/NULL output.

After `stcox time, failure(event)` without predictors, `robust` or `cluster()`, add `se` or
`interval [level(95)]` to `cumhaz` or `survival`. Add `kp` at fit time for
`kpsurvival` with the same options. With d failures among Y at risk, Nelson–Aalen
H sums d/Y and Aalen variance sums d/Y² for Breslow ties. With `efron`,
add the reciprocals of Y, Y−1, ..., Y−d+1 to H and their squares to the
variance. Pointwise normal limits use log H.
For exp(-H) multiply the SE by survival and transform the limits in reverse order.
Kaplan–Meier uncertainty uses Greenwood variance S² sum[d/(Y(Y-d))] and log-log
limits. At an all-failure time S=0 with NULL SE and limits. Before the
first failure SE is zero and both limits equal the estimate.
`interval` writes target, target_lower and target_upper together. The level must
be strictly between 0 and 100. Intervals are pointwise for independent spells. With `enter()`, accumulate hazards, products and
variances over the current interval. Conditional product limits can be
positive after an earlier risk set was exhausted.

```
stcox dur, failure(failed) kp
predict cumulative, cumhaz interval
predict step, hazjump
predict km, kpsurvival interval level(90)
predict km_se, kpsurvival se
```

There is no instantaneous `hazard` from baseline jumps, covariate-adjusted or
robust prediction uncertainty, margins/named reports, weights or multiple strata keys,
other censoring/truncation or frailty.
Net cause-specific survival is not all-cause survival or competing-risk incidence;
conditional UI associations are not causal effects. See
examples/mma17p4duration/cox.md for the exact bounded source-analysis contract.
