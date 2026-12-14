# mlogit

Fit an unweighted multinomial logit with a shared person-level numeric design:

```text
mlogit mode income, baseoutcome(1)
predict beach_probability, pr outcome(1) interval level(90)
predict beach_se, pr outcome(1) se
predict pier_index, xb outcome(2) interval
predict pier_se, stdp outcome(2)
estat margins
estat margins, atmeans
estat iia, exclude(1)
```

Syntax: `mlogit <outcome> [<predictors>] [, baseoutcome(integer) noconstant]`.
An intercept is included unless `noconstant` is supplied. With no predictors,
only an intercept-only fit is allowed. The lowest retained category is the
default base. `baseoutcome()` must identify a category in the estimation sample.
Outcome codes must be exact integers within ±(2^53−1); text labels and factors
are not supported. Numeric value-label metadata is not converted into codes.

The estimation sample comprises rows with finite outcome and all predictors.
Domain checks occur after joint missing/nonfinite exclusion. No weights,
robust/cluster/survey covariance, factors, interactions, alternative-specific
regressors or conditional/nested logit are implemented here.
Explicit numeric transformed columns are treated as independent design columns.

Coefficients are relative log odds against the base, grouped by ascending
nonbase category, intercept then predictor order. The full joint inverse Fisher
information supplies asymptotic normal95 inference, with no N−K correction.
The omnibus LR uses asymptotic chi-square with `(J−1)*number_of_predictors`
degrees of freedom, excluding included intercepts. The null estimates category
shares with an intercept; with `noconstant` it gives equal probabilities. An
intercept-only fit has zero LR degrees of freedom and no LR p-value.

Bounds are 2–16 retained categories, N≤10,000, K≤32 including the intercept,
P=(J−1)K≤128, and N*P²≤20million. These limit the joint numerical work. Scaled
Newton fitting requires both the full undamped Newton step and averaged score
to converge. Collinearity, degenerate information, nonconvergence or separation
fail explicitly; a failed new fit clears the prior inference cache.

`predict newvar, pr outcome(code)` writes one category probability;
`predict newvar, xb outcome(code)` writes its base-relative index (zero for the
base). The category selector is required. Prediction uses current finite
predictors, not current outcomes or estimation-sample membership, and writes
NULL where a predictor is missing/nonfinite. Existing targets, absent retained
categories and incompatible predictor schemas fail without publishing a column.

Add `se` for a delta standard error or `interval [level(95)]` to append
the estimate, `_lower` and `_upper` in one operation. Both use the full
joint fitted covariance conditional on current predictors. Probability
limits transform a pointwise normal interval for log odds against all other
outcomes back to the probability scale. Index limits are normal on the
base-relative index scale. `stdp outcome(code)` is equivalent to
`xb outcome(code) se`. The base index, its SE and its limits are zero,
while the base probability depends on all estimated coefficients.

`estat margins` averages continuous predictor-column derivatives across the
retained estimation rows for every category. `estat margins, atmeans` evaluates
the derivatives and probabilities at one vector of retained predictor means.
Both use the full joint fitted covariance for delta inference conditional on
the evaluation design. An intercept-only model returns its estimated shares
with `atmeans`. Named `estimates store/table`
reports and `lincom`/`test` are not supported for this family in this slice;
terminal fit/effect tables and structured JSON contain the results/covariance.

`estat iia, exclude(code)` runs the Hausman–McFadden test of coefficient
stability after one outcome is omitted. It requires at least three fitted
categories and one predictor. The reduced fit uses the retained estimation
rows whose outcomes remain in the choice set. If the omitted category was
the base, the test uses the smallest remaining category as the reference for
both fits. The chi-square degrees of freedom count all compared coefficients,
including intercepts when present. If the reduced-minus-full covariance
cannot support a positive-definite comparison, the test is unavailable.
