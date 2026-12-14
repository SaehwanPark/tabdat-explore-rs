# estimates

Installed syntax:
- `estimates store NAME`
- `estimates store NAME, covariance(working)` or `covariance(sandwich)` (Gaussian or Poisson GEE)
- `estimates table NAME [NAME ...] [, criteria | into(TABLE)]`
- `estimates drop NAME [NAME ...]`

Keep immutable reporting snapshots of successful current OLS, WLS,
diagonal GLS, 2SLS, two-step linear IV GMM, logit,
probit, Tobit, joint ML or two-step Heckman, Poisson, NB2, explicit-formula NLS, linear FE/RE with model-based or unit-cluster covariance, Poisson
FE/RE, equal-unit between regression, or an explicitly selected Gaussian or Poisson GEE inference, and
compare them without refitting.

To reuse the main coefficients in SQL or export them at full precision,
supply `into(TABLE)` with a new session table name. For example,

```
regress y x
estimates store ordinary
regress y x, robust
estimates store hc1
estimates table ordinary hc1, into(terms)
use terms
sql """SELECT model, term, estimate, standard_error FROM active ORDER BY model_index, coefficient_index"""
export terms.csv
```

The comparison prints as usual. Only `use terms` changes the active data.
The new table has one row per entry of each saved `coefficients` vector.
Zero-based `model_index` follows the request and `coefficient_index` follows
the fit. Absent terms have no row. Unavailable fields are SQL NULL.
`observation_count` counts retained source rows. For Between, `ss_count`
counts person means. `ss_basis` distinguishes linear, within and between
sums. Use `inference_df` for t inference and `residual_df` for residual scale.
The full report retains the covariance matrix, secondary equations and
normalized clustered FE intercept outside this projection. Existing tables
are protected. Use `criteria` in a separate comparison.

OLS, WLS, diagonal GLS and 2SLS include total, residual and model sums of squares, root
MSE and residual df. Total SS uses the fitted sample mean with a constant
and zero without one. WLS uses analytic precision and diagonal GLS uses
inverse variance. The 2SLS residuals come from the structural equation,
so model SS (total minus residual) can be negative. A cluster fit uses
N minus parameter count for residual df and G minus one for inference.
Older reports without sums leave that block unavailable.

For a structural comparison, fit both models on the same input and select
the same constant, controls, instruments and grouping. For example,

```
ivregress 2sls lpacks lrincome, endog(lrprice) iv(tdiff rtax) robust
estimates store pilot
ivregress gmm lpacks lrincome, endog(lrprice) iv(tdiff rtax) robust
estimates store twostep
estimates table pilot twostep
```

The GMM column uses normal z and the fixed-weight sandwich with row HC0
or cluster CR0 scores. It retains instrument roles, fit-time sample and
the minimized Hansen J, its df and p-value. J is NA for exactly identified
models and other estimators. The Chapter 22 author-updated objective and
SEs stay on the original fit. GMM leaves sums of squares, R², RMSE, residual
df, likelihood and information criteria unavailable. A table is descriptive.
Both IV estimators require valid instruments and conventional strong
identification for the coefficient inference shown.


After `tobit`, retain the censoring rule, counts and joint beta/log-sigma
covariance. The scale row gives sigma, its delta SE and their descriptive
ratio. There is no test of sigma equal to zero.

After `heckman ..., twostep`, N counts eligible selection rows. The outcome
coefficients include the Mills coefficient. The estimate retains corrected
outcome covariance and the selection probit as separate blocks with two
fit-time samples. Selection and outcome names count separately toward
the 64-term union limit. Only the probit has a log likelihood. There is
no joint likelihood or cross-equation test. After default `heckman`, the saved
report uses joint observed information in outcome, selection, `lnsigma`,
`athrho` order and includes the likelihood-ratio test of rho = 0.

Use `estimates table name1 name2, criteria` to display coefficient counts,
AIC = −2 log L + 2k and BIC = −2 log L + k log N. This option supports
classical OLS, model-based logit and probit, Tobit and both Heckman methods.
The MMA Table 16.1 convention counts OLS coefficients and excludes
the profiled residual variance. For Tobit and joint selection, k includes
the fitted ancillary coordinates. Two-step counts the two coefficient
blocks including the Mills coefficient, leaving both criteria unavailable.
AIC and BIC also stay unavailable when a likelihood is undefined.
Compare only models for the same response, likelihood basis and sample.
The two parts of a two-part model have different response and sample
definitions. Their individual criteria cannot rank the parts.

```text
tobit ycens lnwage, ll(0)
estimates store cens
heckman ytrunc lnwage, selectdep(dy) select(lnwage) twostep
estimates store selected
estimates table cens selected
```

After `xtreg ..., be`, N counts jointly finite source rows. Between mean
rows, R-squared, TSS, RSS and root MSE refer to G equally weighted units.
Likelihood uses RSS/G. The saved t reference uses G-p-1 df for p slopes.
Both classical and mean-row HC1 covariance are retained as fitted.
Example:

```
regress outcome score
estimates store linear
logit outcome score
estimates store binary
estimates table linear binary
```

Names are case-sensitive ASCII identifiers, 1–32 bytes (letter/underscore first,
then letters/digits/underscores). At most 32 reports, 64 coefficients per report,
and 1–8 unique explicit names in a table; its coefficient-name union cannot
exceed 64. No implicit all/latest, wildcards, formatting options or abbreviations.
A name is never silently replaced: deliberately `estimates drop NAME` before
reusing it. A multi-name drop validates the entire request before deleting any.

Store copies selected coefficients, SEs, test statistics/p-values, full selected
covariance/parameter order, fit-time sample positions/counts/groups and applicable
fit statistics. It does not store predictor designs, fitted values or residuals.

Panel reports retain entity name, optional key name, group count and intercept
convention in optional JSON `panel` metadata. Model-based FE uses its
retained normalized common intercept and Student t(N-G-p) inference.
Native `_cons` (FE/GEE) aligns with `intercept` in comparisons. Conflicting
predictor names are rejected. FE uses observation-weighted zero effects.
RE/GEE population-mean intercepts have a different interpretation.

For `xtreg` with unit clustering, use plain `estimates store NAME`.
The fit already selects the covariance. `panel.linear_cluster` records the
finite-sample multiplier. The rows of the table distinguish three cases.

- FE stores only the slopes and their full covariance with Student t(G-1)
  inference. Its normalized common intercept appears separately as a point
  with no cluster SE. Residual df remain N-G-p.
- RE GLS includes the intercept. Both FE and GLS multiply the unit sandwich
  by G/(G-1) times (N-1)/(N-k), with k the number of reported coefficients.
- Gaussian RE ML uses the full joint unit scores, observed information and
  G/(G-1). The mean-parameter block supplies coefficient inference. The joint
  covariance supplies uncertainty for the component standard deviations.

G counts independent units. Cluster inference assumes many such units.
Linear RE reports copy native GLS/ML beta covariance and **normal z**.
Swamy–Arora, equal-group-between and marginal Gaussian ML are labelled
separately. Only ML supplies the actual marginal Gaussian likelihood. See
`examples/mma21p1panel/clustered_reports.md` for a worked comparison.

Linear FE stores within R-squared, TSS and RSS about group means and
root MSE based on N-G-p. Gaussian RE ML stores unit and residual standard
deviations with joint delta-method SEs and descriptive SD / SE ratios.
At zero unit variance its SD is zero and the associated SE and ratio are
unavailable. These values live in optional JSON `linear_panel_statistics`.
Use the native ML variance-component test for inference about a zero effect.

Panel Poisson reports additionally retain `panel_poisson` conventions and the
number of groups with zero totals. Conditional FE drops those groups and has
no common intercept. Its conditional likelihood and the RE integrated likelihood
have different meanings. Gamma RE uses a mean-one multiplier. Normal RE uses
a mean-zero log effect, so the population log mean adds variance/2. Joint
covariance includes `lnalpha` (gamma) or `lnsigma2` (normal) as the final
parameter. Their z statistics test unit variance. All use normal z and
leave R-squared and residual df unavailable.

Choosing `covariance(sandwich)` or `covariance(working)` on `xtgee`
controls subsequent tests and prediction uncertainty. Selecting a named
report here makes an independent choice and leaves the fitted choice intact.

Gaussian and Poisson GEE retain both inference variants, so **plain store is an
error**. Choose `covariance(working)` for working inference or
`covariance(sandwich)` for the unit sandwich. Gaussian identity-link GEE uses an uncorrected unit sandwich (multiplier 1) by default.
Fitting with `sandwich(adjusted)` multiplies that matrix by G/(G−1). The
stored sandwich retains that choice and the table identifies the multiplier.
Gaussian log-link GEE uses working scale RSS/N. Poisson GEE uses fixed working
scale 1. Both log links use group sandwich correction G/(G−1).
Each uses asymptotic normal z. This selector is invalid for other estimators. It does not refit GEE, force positive working correlation or select
a covariance for subsequent active-model operations. Missing provenance,
malformed dimensions and weighted panel states fail without registry effects.

NLS reports additionally retain the explicit typed mean expression and its ordered
parameter/predictor bindings, the selected covariance correction, plus
centered response-scale R-squared when defined. Ordinary NLS inference assumes
independent rows and the stated conditional mean; working covariance additionally
assumes homoskedasticity, while HC1 permits heteroskedasticity.
`nl ..., gaussian` adds a final `sigma` row, its full joint covariance with the
mean, and the Gaussian working log likelihood at ML variance RSS/N. The scale
has no zero-null test. Its robust option uses joint scores and N/(N-1).
NLS `include_intercept` is false because no intercept is inserted implicitly;
an intercept-like term may still appear in the explicit formula. Transformed
responses and scale columns remain named as fitted, not relabeled as weighted
original-scale estimates.

WLS and diagonal GLS retain the input variable and the effective weight on each
fitted row. For `wls(w)` the weight is w. For `gls(v)` the weight is 1/v.
Weighted R-squared depends on those weights. 2SLS retains the ordered exogenous
regressors, endogenous regressors and excluded instruments. Structural R-squared
uses the observed endogenous variables. Regressing on first-stage predictions
generally gives different residuals and invalid IV standard errors. Weak
instruments can invalidate ordinary 2SLS inference. None of these three
estimators supplies a stored likelihood. Refit old weighted states missing
the weight variable. Unknown linear estimator provenance fails explicitly.

Try the complete comparisons in examples/mma04linear/weighted.td and iv.td.

Poisson reports retain the fixed offset variable (coefficient one), count-likelihood
coefficient, null-model likelihood/convention, zero/total counts, McFadden
pseudo-R-squared and selected covariance
correction. Independent-row robust uses N/(N−1); clustered uses G/(G−1).
Both use asymptotic normal inference, not G−1 t or a few-cluster guarantee.
The offset remains fixed in the null model. Count likelihood is descriptive
under QMLE and its LR reference is not robust.
NB2 reports retain the full joint beta/lnalpha covariance, with `lnalpha` as the
last covariance/coefficient name; it is dispersion, not an ordinary mean-model
predictor, and no two-sided normal-Wald z/p is invented for it. They also retain
the fixed offset, selected joint-score correction (1, N/(N−1), or G/(G−1)),
zero/total counts, refitted-dispersion null convention/likelihood, alpha and its
delta-method SE/exponentiated interval, McFadden pseudo-R-squared and the
one-sided Poisson-boundary LR test when available. Robust/clustered boundary-LR
p-values remain unavailable; a robust covariance does not make that LR reference
robust. The 64-coefficient report bound includes `lnalpha`.
Old serialized linear states without estimator metadata remain readable but must
be refitted before storing. Ambiguous duplicate parameter names are rejected;
rename a predictor that conflicts with the intercept name and refit.

Tables preserve requested model order and align coefficients by exact name in
first-seen order. Missing terms/statistics are NA/null, never zero. Binary,
Poisson and NB2 statistics are normal z. OLS, WLS, diagonal GLS and 2SLS use
Student t with residual df or G−1 for one-way clustering. Ordinary NLS uses its
approximate Student t with N−P df. Gaussian NLS mean coefficients use normal z.
Selected covariance and reference are disclosed per column. No model is refitted
and no cross-model test is made. Common-intercept inference requires the
retained classical normalized FE model.
OLS R-squared, NLS centered response-scale R-squared and binary/Poisson
McFadden pseudo-R-squared are different measures; transformed NLS R-squared refers to
the transformed response. Panel reports leave the common OLS-labelled R-squared
row unavailable rather than substituting within/conditional/quasi-GLS measures.
No panel key asserts calendar-time semantics. Gaussian marginal ML likelihood
cannot be compared as if it were GEE or FE likelihood.
Gaussian working-model RSS/N, Bernoulli and Poisson/NB2 count likelihoods are descriptive, not a
cross-family or robust likelihood-ratio test. NB2 alpha intervals exponentiate
the log-alpha interval; the Poisson-boundary LR is a separate one-sided test.
Zero/nonfinite OLS variance has no reported likelihood or convention.

Reports survive current-data edits/reloads, refits and failed fits. Storing,
reading or dropping reports does not change the active estimator, predictions,
AME, data, labels or row order. A failed new fit still clears the active model
under existing semantics; it does not delete named reports. Names are local to
the current session and are not written into saved datasets.

Samples/outcomes may differ between columns: equal N does not prove equal rows.
Sample positions refer to candidate rows at fitting time, not current-data IDs;
no dataset fingerprint, staleness test or current-data correspondence is implied.
JSON includes full coefficients/selected covariance/sample provenance; terminal
output shows the aligned coefficient/standard-error/statistic comparison, NLS
formula and model conventions.
Both contain potentially sensitive names/sample/group metadata; review before
sharing. Terminal output is tab-separated with six-decimal display values, not
a configurable publication-layout or exact historical Stata formatting surface.

These are reports, not restorable model caches. `estimates restore`, disk
persistence, arbitrary post-estimation on a stored name and general Stata
estimates/options parity are not installed. Continue prediction or margins using
the ordinary active model, or explicitly refit it when needed.
