# heckman

Fit an IID Gaussian sample-selection model. The bare form uses joint maximum
likelihood; `twostep` explicitly requests the conventional generated-regressor
estimator:

```text
heckman y x1 x2, selectdep(d) select(z1 z2)
heckman y x1 x2, selectdep(d) select(z1 z2) twostep
heckman y x1, selectdep(d) select(z1 z2) noconstant
```

At least one outcome and one selection predictor are required. `d` is numeric
and must equal 0 or 1. A value of 1 means the outcome is observed/selected. `noconstant` removes the
intercept from both equations. Robust and cluster covariance, weights, factors,
general tests and prediction uncertainty are unavailable.
For `twostep`, `estimates store NAME` saves both stages for `estimates table`.
N counts the eligible probit sample. Inspect the selected count and the
two covariance blocks separately. There is no joint two-step likelihood.
After default joint ML, a report keeps both equations and their full
joint covariance, including `lnsigma` and `athrho`. It also retains
the selected rows, scale and correlation and the test of independence.
Use `estimates table NAME, criteria` for the coefficient count and
joint-likelihood AIC and BIC. The report limit is 64 total parameters.

## Sample and model

First require finite d and all selection regressors; reject nonbinary d on those
rows before f64 rounding of exact integers/decimals. A selected unit also needs
finite y and outcome regressors. Drop a bad selected unit from both stages.
Missing y/outcome-only X on unselected units does not exclude them. Unused
columns do not affect the sample. Ordered original row positions are retained
for the eligible selection sample and its selected outcome subset. Fitting does
not mutate data or labels; a failed fit clears stale estimation state.

The joint model is `d = 1[z'a + u > 0]`, `y* = x'b + v`, with standard-normal
u, Gaussian v with scale sigma, and correlation rho. Maximum likelihood uses
the full observed-data likelihood and a deterministic start from the explicit
two-step estimator. BFGS locates a solution. Newton refinement uses analytic
observed information, which must be positive definite. The final maximum
scaled mean score and relative Newton correction must both be at most 1e-11.
No rho clipping, ridge or pseudoinverse is used. Limits are 10,000 eligible
rows, 32 parameters per equation, 66 joint parameters and 200,000,000
likelihood-work units including curvature and line searches.

Selection and outcome designs may differ. An excluded selection predictor is
an assumption, not an automatic validity test. If none is present,
identification rests on Gaussian functional form and may be weak. Coefficients
describe latent-mean associations, not causal effects.

## Inference

Maximum likelihood reports the full joint inverse observed-information
covariance in `[outcome coefficients, selection coefficients, lnsigma, athrho]`
order, asymptotic normal 95% intervals, transformed sigma/rho intervals, the
delta-method uncertainty for lambda=rho*sigma, and the one-df LR test of
rho=0 against the same-sample independent-equations model. ML covariance uses
a correction factor of 1 and includes cross-equation terms.

The explicit `twostep` option fits a probit on all eligible units, then OLS on
selected units with the generated inverse Mills regressor. Its probit and
corrected augmented-outcome covariance blocks are separate; there is no joint
likelihood, LR test, cross-equation inference, or scale/correlation SE. Sigma
and rho are moment points only. The two methods are not interchangeable.

## Current point predictions

```text
predict latent, xb
predict selected_probability, pr
predict inverse_mills, mills
predict selected_mean, ycond
predict zero_filled_contribution, yexpected
predict latent_sd, sigma
```

If y is a natural log, request original-scale means explicitly.

```text
predict selected_dollars, expcond
predict all_dollars, expall
```

`xb` is x'b. `pr` is Phi(z'a); `mills` is phi(z'a)/Phi(z'a). `ycond` is
E[y*|d=1,x,z]=x'b+rho*sigma*phi/Phi. `yexpected` is the zero-filled
contribution E[d*y*|x,z]=Phi*x'b+rho*sigma*phi. It is not an imputation or a
causal effect, and may not equal the mean of the originally measured outcome
when zero has no meaning for an unobserved response. In the RAND illustration,
the author program explicitly cautions against interpreting zero-filled log
expenditure this way.

`expcond` gives E[exp(y*) | d=1,x,z] and `expall` gives
E[d exp(y*) | x,z]. Use the latter only when nonparticipants
contribute zero on the original scale. Write q = z'a and
m = x'b. Under joint normality the all-row mean is
`exp(m + sigma²/2) Phi(q + rho sigma)`. Divide by `Phi(q)` for the
selected mean. Exponentiating `ycond` with an unconditional variance
adjustment generally gives a different result. Both options use X
and Z and fail if the positive mean cannot be represented. Neither
option detects the log transformation or fits a new model.

`sigma` repeats the fitted latent outcome disturbance scale on every
row. It needs no current columns and is constant even on incomplete
rows. All three options support joint ML and explicit two-step fits.

Current y/d are unnecessary. Each prediction requires only the relevant
outcome and/or selection regressors; missing/nonfinite required regressors
produce NULL. Predictions are point-only and limited to 10,000 current rows.
Nonrepresented numerical values, missing/non-numeric columns, invalid targets,
or unsupported options fail before publishing a column and preserve the owned
fit, data and labels.
