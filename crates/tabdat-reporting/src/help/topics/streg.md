# streg

Fit an exponential model with
`streg time_var [xvars], failure(event_var) dist(exponential) [frailty(invgauss|gamma)] [robust | cluster(group)] [hr | nohr] [noconstant]`.
After `stset` omit `time_var` and `failure()`. For a single constant rate
use `streg, dist(exponential)`. With `noconstant` give at least one predictor.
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
The ratio table omits the intercept, shape and frailty variance. With
`frailty(invgauss)` ratios are conditional on a fixed frailty value.
Predicted hazards remain marginal.

```text
stset spell, fail(censor1=1)
streg reprate ui, dist(exponential) nohr robust
predict log_rate, xb
predict rate, hazard
predict integrated, cumhaz
predict net, survival
```

Without frailty, exponential hazard is exp(X beta) at all times. At time t, cumulative
hazard is t exp(X beta). Survival is exp(-cumulative hazard). The rate
and index use only current X. Cumulative hazard and survival also
require current nonnegative time and give zero and one at time zero.
There is no fitted shape parameter.

For the ordinary exponential, the density log likelihood sums d X beta minus cumulative hazard,
where d is the event indicator. The normalized value adds the log times
of observed events. The null refits the intercept on the same sample or fixes X beta to zero with
`noconstant`. Model-based inference uses inverse observed information,
`robust` uses independent-spell scores with N/(N-1), and `cluster()`
sums scores within each group and uses G/(G-1). Include the cluster
key in eligibility. Use at least two groups. Robust fits suppress LR
p-values. Inference is asymptotic normal. A rank-deficient slope
Wald is unavailable. No observation weights or delayed entry.

Additional forms

`streg time_var xvars, failure(event_var) dist(weibull) [robust noconstant] [frailty(invgauss|gamma)]`
or `streg time_var xvars, failure(event_var) dist(gompertz) [robust noconstant]`.
Weibull and Gompertz require at least one explicit predictor.

After `stset time_var, failure(event_var)`, use `streg xvars, dist(weibull)`
or `dist(gompertz)` with the same model options. `stset time_var` counts
all exits as failures. A declaration with `enter()` cannot be used here.

Native unweighted entry-zero/single-spell Weibull proportional-hazards ML:
H(t|X)=exp(X beta)*t^a, h(t|X)=a*exp(X beta)*t^(a-1), S(t|X)=exp(-H), a>0.
Time and X/event must be numeric. Joint missing/nonfinite rows are excluded
before support checks; remaining times must be positive and events exact0/1,
with at least one failure. Original numeric event values are checked before f64
rounding: near-one DECIMAL codes are invalid on eligible rows, but do not reject
rows already excluded by joint missingness. No silent support deletion or shape clipping.

For Weibull, full joint beta/lnshape observed covariance (model-based) or independent-spell
score sandwich with N/(N-1) (robust, NOT residual-DF HC1). Normal coefficient95
and positive exponentiated-logshape95 intervals. Shape=1 tests constant hazard
within Weibull, not model adequacy. Same-sample null refits intercept+shape, or
shape only with PH index fixed0 for noconstant. Robust LR p-values withheld;
rank-guarded slope Wald remains separate. Time units affect density likelihood;
the reported Stata-normalized value adds the fixed sum of event log times.

Gompertz: h(t|X)=exp(X beta+gamma*t), H(t|X)=exp(X beta)*t*exprel(gamma*t),
S=exp(-H), exprel(z)=expm1(z)/z with exprel(0)=1. Gamma is unrestricted,
not a log/positive shape; gamma0 is the exponential limit. Full joint beta/gamma
observed inverse or independent-spell score sandwich N/(N-1); all cross terms,
natural normal95 gamma CI/z(gamma0). This tests exponential within Gompertz,
not adequacy. Same-sample null refits intercept+gamma, or gamma only at index0
for noconstant; robust LR p withheld, selected slope Wald separate. Gamma<0
implies positive survival mass at infinity: do not force the tail to0 or call it
identified causal cure. Hazard units are inverse recorded time; gamma rescales
inversely with time units. Density/normalized likelihood conventions match above.

Use `frailty(invgauss)` or `frailty(gamma)` with `dist(exponential)` or `dist(weibull)`.
It fits one independent, mean-one inverse-Gaussian multiplier per spell.
The joint covariance adds `lnfrailty` after the PH coefficients and any
Weibull `lnshape`. Clustering an exponential fit groups the scores only.
The null refits the variance. A null at zero variance suppresses the
LR p-value. A full fit needs a regular positive variance estimate.

The conditional PH index `xb` uses X alone. With variance v and
baseline cumulative hazard H including exp(xb), population cumulative
hazard is 2H/(1+sqrt(1+2vH)). Divide the conditional hazard at frailty
one by sqrt(1+2vH) for the population hazard. Both and `survival` need
current time. At time zero the exponential mixture has hazard exp(xb),
cumulative hazard zero and survival one. See
examples/mma18p1heterogeneity/duration_models.md.

Limits: N<=10000, P=number of PH coefficients+[shape]+[frailty] parameters<=64, N>P,
N*P*P<=20000000, full-rank regular information and bounded Newton convergence.
A failed new runtime fit clears stale inference, not data/labels.

Point predictions on CURRENT rows (event never needed):
- `predict index, xb`: PH X beta, also the bare predict default; time not needed.
- `predict current_hazard, hazard`: current instantaneous hazard.
- `predict cumulative_hazard, cumhaz`: current cumulative hazard.
- `predict net_survival, survival`: current net survival.

Timed modes require the fitted time name and X. Any required missing/nonfinite
input gives NULL. For complete finite inputs, negative time (or zero for Weibull)
or unrepresentable requested calculations fail before publication; representable
survival0 is valid. Gompertz time0 has h=exp(xb), H0/S1; xb is X beta, not
X beta+gamma*time. Finite-time extrapolation does not validate the infinite tail.
At most10000 current rows. Columns are DOUBLE/NULL, no replacement, no point
uncertainty, no count/binary/mean/residual prediction or auxiliary options.
Failed prediction preserves data order/labels/owned model.

Event0 includes right-censoring for the selected cause. Cause-specific net
survival is NOT all-cause survival or competing-risk incidence. Conditional UI
points are not causal effects; independent-spell/model/censoring assumptions apply.

Clustering is available for exponential only. No weights, delayed
entry/left/interval censoring, other frailty distributions or generic
margins/named storage.
Native Cox/Breslow is a separate `stcox` workflow, not a streg distribution.
See examples/mma17p4duration/native_exponential.md for the original full design.
See examples/mma17p4duration/weibull.md for the original Table17.8 full-design
workflow, independent full-covariance/source audit and limitations. The bounded
Gompertz Table17.8 workflow/status is examples/mma17p4duration/gompertz.md. R/Python are
development reference tools, not application dependencies.
