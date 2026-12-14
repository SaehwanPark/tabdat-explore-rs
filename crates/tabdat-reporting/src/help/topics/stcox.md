# stcox

`stcox time [xvars], failure(event) [robust] [kp]`

Unweighted entry-zero single-spell Cox proportional hazards with Breslow ties.
No intercept; omitting xvars fits a baseline-only Nelson–Aalen cumulative hazard.
Its exp(-H) survival is not the Kaplan–Meier product estimate. At a tied time all
failures and censors remain at risk. Efron/exact ties are not installed.

Joint finite time/event/X rows enter the sample before positive-time and exact
binary event validation; invalid retained support errors rather than silently
deleting observations. At least one failure and full centered-design rank are
required; constant design directions are not identified. N<=10000, K<=64, N>K,
N*K*K<=20000000; robust additionally needs N>=2. Bounded strict Newton convergence
and regular undamped information are required; separation/identification failures
do not publish a fit. Executed fit attempts clear stale inference, not data/labels.

Model-based inverse partial-likelihood observed information or robust full
efficient martingale-score sandwich times N/(N-1), independent-spell asymptotic
normal95 coefficient intervals. This is not failure-only score covariance, OLS
HC1, clustered or survey inference. Zero-slope Wald uses the selected covariance
and withholds rank-limited references. The same-sample zero-beta null gives a
partial-likelihood ratio; robust fits withhold its p-value/reference. Partial
likelihood is not a duration density or a cross-family AIC comparison.

The owned Breslow baseline reports failure knots, risk/event counts, log/natural
increments and cumulative H, and exp(-H). Its reference vector is ALL retained
predictor means (including dummy means), in predictor order, not dummy-zero R
centering. Unrepresentable natural quantities are NA/JSON null; log values remain
finite. The predictor-free model offers pointwise uncertainty as described below.

The optional `kp` flag also retains a Kalbfleisch–Prentice product-limit baseline
at each failure time. Use `predict target, kpsurvival` after this fit to score
current X and time (event is never required). The prediction uses the same
right-continuous step convention and centered reference as the Breslow modes.
At a terminal all-at-risk failure, survival is exactly zero and
log(-log(survival)) is unavailable; JSON reports this as null. Without `kp`,
`kpsurvival` is rejected and ordinary `survival` remains the Breslow
exp(-H) prediction.

`predict target [, xb | cumhaz | survival | kpsurvival | hazjump]` uses CURRENT X; cumhaz/survival/kpsurvival also
use CURRENT time but never event. `hazjump` also needs the current time and
returns the Breslow cumulative-hazard increment scaled to current X at an exact
failure time, zero elsewhere. Each tied row gets the same baseline increment. The retained baseline is right-continuous,
including ties; time0/before first failure gives H0/S1 and times after the last
failure hold the final step, not a validated tail extrapolation. Missing/nonfinite
required inputs yield NULL; negative finite time, schema/support/overflow or
existing-target errors publish nothing and preserve fit/data/labels/order.
Survival0 is valid even if cumulative H is unrepresentable. xb needs no time or
event column. At most10000 current rows; typed DOUBLE/NULL output.

After `stcox time, failure(event)` without predictors or `robust`, add `se` or
`interval [level(95)]` to `cumhaz` or `survival`. Add `kp` at fit time for
`kpsurvival` with the same options. With d failures among Y at risk, Nelson–Aalen
H sums d/Y and Aalen variance sums d/Y². Pointwise normal limits use log H.
For exp(-H) multiply the SE by survival and transform the limits in reverse order.
Kaplan–Meier uncertainty uses Greenwood variance S² sum[d/(Y(Y-d))] and log-log
limits. At a terminal all-failure time S=0 with NULL SE and limits. Before the
first failure SE is zero and both limits equal the estimate.
`interval` writes target, target_lower and target_upper together. The level must
be strictly between 0 and 100. Intervals are pointwise for independent spells.

```
stcox dur, failure(failed) kp
predict cumulative, cumhaz interval
predict step, hazjump
predict km, kpsurvival interval level(90)
predict km_se, kpsurvival se
```

There is no instantaneous `hazard` from baseline jumps, covariate-adjusted or
robust prediction uncertainty, residual/margins/general tests/named reports, weights/cluster/strata,
delayed entry, other censoring/truncation, frailty or PH-adequacy diagnostic.
Net cause-specific survival is not all-cause survival or competing-risk incidence;
conditional UI associations are not causal effects. See
examples/mma17p4duration/cox.md for the exact bounded source-analysis contract.
