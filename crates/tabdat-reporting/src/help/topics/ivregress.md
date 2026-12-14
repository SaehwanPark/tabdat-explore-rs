# ivregress

How to invoke:
`ivregress 2sls y [exog...], endog(x1 x2) iv(z1 z2) [robust|cluster(id)|noconstant]`

`ivregress gmm y [exog...], endog(x1 x2) iv(z1 z2 z3) robust|cluster(id) [noconstant]`

The options belong after one comma, for example:
`ivregress 2sls y exog..., endog(x1 x2) iv(z1 z2) robust`

What it does:
Fits linear two-stage least squares (2SLS) or two-step IV GMM. Included
exogenous regressors also enter the instrument matrix. List excluded
instruments in `iv()`. Multiple endogenous
regressors are supported when the instrument matrix identifies the full design.

After 2SLS, `estimates store NAME` retains the fit-time sample, full selected
covariance and ordered regressor and excluded instrument lists for comparison.
Use `estimates table` to compare the structural fit with alternatives.
The original fit includes conventional first-stage F tests. Run
`estat firststage` for tests using the fitted covariance choice, adjusted
Shea partial R² and the homoskedastic Cragg–Donald minimum eigenvalue.
The command uses the retained 2SLS design, independent of later column edits.

## 2SLS sample and inference
Rows with missing or non-finite values in the outcome, regressors, excluded
instruments, or requested cluster variable are excluded together. Default
covariance is classical; `robust` requests HC1 and `cluster(id)` requests
one-way cluster-robust covariance. Results include conventional first-stage
excluded-instrument partial F tests, ordinary partial R-squared and Shea's partial
R-squared. Shea's statistic accounts for the other endogenous regressors; it is a
design diagnostic independent of the requested covariance on the same sample.
These are relevance diagnostics, **not weak-instrument-robust inference**.
`estat ar, null(b1 b2 ...)` supplies a separate weak-IV-robust joint test of all
endogenous coefficients: classical F after a nonrobust fit, auxiliary HC1/CR1
Wald asymptotic chi-square after a robust/cluster fit. See
`help estat` for null ordering, nuisance parameters and assumptions. Ordinary
coefficient p-values remain conventional. With a nonrobust fit and exactly one endogenous regressor,
`estat ar, ci [level(95)]` provides homoskedastic confidence sets,
including empty or unbounded sets; see `help estat` for numerical limits.
With multiple endogenous regressors under homoskedasticity, use
`estat ar, subset(x1 x2) null(1 2)` to test selected coefficients while
leaving at least one other endogenous slope unrestricted. For one target,
`estat ar, subset(x1) ci` inverts the asymptotic subset test and
`estat ar, ci coefficient(x1)` projects the joint F region. See `help estat`
for their different assumptions and critical values.
Overidentified nonrobust fits additionally support `estat overid`: homoskedastic
Sargan N*R² with asymptotic chi-square inference. Robust fits return a Wooldridge
residualized-instrument overidentification score with uncorrected score OPG (not
the parent's HC1 correction). Clustered fits sum those scores within the retained
groups and use uncorrected CR0 covariance (not the parent's CR1 correction).
Both use a chi-square(L-K) reference and retained structural residuals. Neither
is Hansen J or proof of instrument validity. See `help estat` for
strong-identification assumptions, group limits, DF, retained-residual and
failure semantics. `estat endogenous` additionally
provides the joint homoskedastic regression-based Wu–Hausman F test of all declared
endogenous regressors, even for just-identified models. It assumes valid
instruments and uses N-K-m augmented-regression residual DF; it is not a Durbin LM,
robust/cluster or endogenous-subset test. Robust/cluster parent fits instead
support a distinct augmented-OLS joint innovation Wald test with asymptotic
chi-square(m) inference and auxiliary HC1/CR1 corrections (Kaux=K+m), not an
exact F or weak-IV-robust test. See `help estat` for assumptions/numerical limits.
Subset/robust-score endogeneity, robust projection with multiple excluded
instruments/endogenous regressors and multi-endogenous confidence regions remain
unsupported.
`estat ar, ci` after a robust/cluster fit supports one endogenous regressor
with one through twenty-five excluded instruments. Multiple endogenous coefficients
and twenty-six or more excluded instruments are unsupported for robust confidence
sets.

## Two-step linear GMM

Choose `robust` for independent rows or `cluster(id)` for independent
groups. Both steps use uncentered scores. Include a constant by default.
All outcome, regressor, instrument and requested cluster columns share one
complete finite sample. Allow up to 10,000 retained rows, 8 structural
columns and 72 instrument columns including controls and the constant.
Independent rows or groups must outnumber instrument columns. The projected
design and both score covariance matrices need full numerical rank.
A perfect or numerically degenerate fit fails. Observation weights, iterative
weight updates and finite-sample adjustments are unsupported.

2SLS supplies the pilot residuals. The second step minimizes the quadratic
form in the instrument-residual sums with the inverse pilot moment covariance
as weight. The sandwich uses the final residual scores with that same weight
held fixed. Use `lincom` for normal contrasts and `test` for joint Wald
chi-square inference. `estat overid` reports the minimized Hansen J with
L−K asymptotic chi-square df for L instruments and K structural parameters.
An exactly identified fit has no J test. A clustered model with neither
constant nor included controls also reports the Chapter 22 updated-residual
inverse-information SEs and objective separately. `estat gmmcompare`
pairs the two conventions and structural RMSE. Add `, into(paired)` to
save an inactive table. Tests, contrasts and predictions use the fixed
weight. Valid moments and strong identification are assumed.

Use `predict ..., xb`, `residuals`, `stdp`, `xb se` or `xb interval` for
the structural equation. `estimates store` and `estimates table` compare
the GMM sandwich and fixed-weight J with other named reports. See
`help estimates`. Fit `ivregress 2sls` on the same sample for specific
first-stage and weak-instrument diagnostics. See `help estat`.

For 2SLS, `predict se_index, stdp` and `predict index, xb interval level(95)`
use the retained structural covariance and current endogenous and exogenous
predictors. These are fixed-design pointwise limits. They omit response noise
and do not give weak-instrument-robust coverage. See `help predict`.

Examples:
- `ivregress gmm lpacks lrincome, endog(lrprice) iv(tdiff rtax) robust`
- `ivregress gmm y, endog(x1 x2) iv(z1 z2 z3) noconstant cluster(id)`
- `ivregress 2sls wage age, endog(educ) iv(distance)`
- `ivregress 2sls wage76 black south76, endog(grade76 exp76 expsq76) iv(col4 age76 agesq76) robust`
