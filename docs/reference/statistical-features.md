# Supported Mathematical & Statistical Features

TabDat Explore Rust implements a curated, reference-checked set of data preparation, exploratory analysis, and graduate-level microeconometric estimators. All core computations run natively in Rust and DuckDB without Python or R runtime dependencies.

For exact JSON schemas, sample/missingness rules, and degrees-of-freedom conventions, see [Command and CLI-v1 Result Contracts](command-results.md). For textbook illustration status and numerical benchmarks, see [SPEC.md](../../SPEC.md) and the [MMA Coverage Ledger](microeconometrics-coverage.md).

---

## 1. Data Preparation, EDA & Descriptive Statistics

- **I/O & Persistence**: Local eager loading for CSV, Parquet, and fixed-width Stata `.dta` (`use`); saving labelled Stata 118 `.dta` (`save ...dta`) and native Parquet (`save ...parquet`); CSV export (`export`).
- **SQL & Relational Algebra**: Full embedded DuckDB SQL (`sql """ ... """ [into name]`), `join`, `append`, `reshape` (wide ↔ long), `collapse`, `keep`, `drop`, `select`, `rename`, `sort`, `gsort`.
- **Transformations & Labels**: Bounded `generate` / `replace` (`ln`, base-10 `log`, `sqrt`, `exp`, arithmetic, comparisons), `recode`, `encode`, `decode`, `label`, `mkspline` (restricted cubic splines).
- **Inspection & Integrity**: `describe`, `codebook`, `count`, `head`, `tail`, `missing`, `duplicates`, `isid` (key uniqueness), `datasignature` (SHA-256), `assert`.
- **Summaries & Associations**: `summarize` (mean, SD, percentiles, skewness, kurtosis), `tabulate` (one-way & two-way frequencies), `correlate` / `corr` (listwise Pearson correlation & sample covariance), `ttest` (mean comparisons), `condition` (design matrix condition indices).

---

## 2. Linear Regression, GLS & Systems of Equations

- **OLS & Weighted/GLS**: `regress` with classical, heteroskedasticity-robust (`hc1` / `robust`), and one-way cluster-robust (`cluster(var)`) covariance; WLS and diagonal GLS (`[aweight=...]`); `noconstant`; one-way factor notation (`i.var`, `ib(level).var`) and two-way interactions (`i.group##c.x`, `i.group##i.year`, `c.x#c.z`).
- **Systems of Equations**:
  - `sureg` / `isure`: Seemingly Unrelated Regression (one-step feasible GLS and iterated SUR) for 2–8 equations with Breusch–Pagan independence tests and cross-equation restrictions.
  - `reg3` / `ireg3`: Three-Stage Least Squares (one-step and iterated) with common instruments, first-stage summaries, and structural predictions.
- **Nonlinear Least Squares**: `nl` with explicit mean formulas and Gaussian joint scale inference.
- **Diagnostics & Post-Estimation**: `estat vif`, `hettest` (Breusch–Pagan heteroskedasticity), `sktest` (skewness/kurtosis normality), `estat condition`, `predict` (fitted values, residuals, pointwise SEs and Student-*t* intervals), `lincom`, `test` (Wald *F*/*chi2*), `estimates store` / `estimates table`.

---

## 3. Instrumental Variables & Weak-IV Inference

- **2SLS & GMM**: `ivregress 2sls` and `gmm` (two-step linear IV GMM with row HC0 or cluster CR0 weighting, Hansen *J* overidentification test, and `estat gmmcompare` weight-convention diagnostics).
- **Control Functions**: `cfregress` (linear control function for one endogenous regressor with stacked system, row, or cluster covariance and residual endogeneity tests).
- **Weak-IV & Specification Diagnostics**:
  - `estat firststage` (classical, HC1, or CR1 first-stage *F*, Shea partial *R*², and classical Cragg–Donald minimum eigenvalue).
  - `estat overid` (Sargan and HC1/CR0 Wooldridge score tests) and `estat endogenous`.
  - `estat ar`: Anderson–Rubin weak-instrument-robust tests and confidence sets, including homoskedastic subset AR inversion and HC1/CR1 scalar AR sets (1–25 excluded instruments) plus closed robust AR projections (2 endogenous / 2 excluded instruments).

---

## 4. Panel Data (Linear, Nonlinear & Dynamic)

- **Panel Structure & Transforms**: `panel` declaration (`id` and `time`), `xtdes` / `xtdescribe` (pattern diagnostics), `xtsum` (overall/between/within decomposition), `xtdata` (within/between transforms, exact integer-period `lag(k)`, `lead(k)`, `diff(k)`).
- **Linear Panel Models (`xtreg`)**: Fixed-effects (`fe`), Random-effects GLS & ML (`re`, `mle`), and Between (`be`) estimators with classical, HC1, or unit-clustered inference, Mundlak (1978) cluster-robust unit-effects Wald test, Hausman test, and conditional/unit-effect predictions (`xb`, `xbu`, `u`, `e`).
- **GEE (`xtgee`)**: Gaussian and Poisson GEE with independent, exchangeable, AR(1), and unstructured (`pooledpivot`) working correlations, optional group-adjusted sandwich (`sandwich(adjusted)`), `lincom`, `test`, and mean intervals.
- **Nonlinear Panels**: `xtlogit, fe` (exact conditional fixed-effects logit) and `xtpoisson` (conditional FE, gamma RE, and normal RE).
- **Dynamic Panel & Panel IV**: `xtabond` for Arellano–Bond difference GMM and Blundell–Bond system GMM (Windmeijer finite-sample correction, Hansen/Sargan overidentification, AR(1)/AR(2) serial correlation tests), plus balanced Hausman–Taylor panel IV.

---

## 5. Binary, Multinomial & Ordered Choice

- **Binary Models**: `logit` and `probit` with model-based, robust, or one-way cluster SEs, two-way factor/continuous interactions, `estat margins` (product-rule AMEs, 0/1 discrete changes, factor contrasts), `estat gof` (Hosmer–Lemeshow), and classification tables.
- **Binary Extensions**:
  - `ivprobit`: Exactly identified Gaussian IV probit with structural and conditional probability projections.
  - `fracreg`: Fractional logit and probit on $[0, 1]$ with row or cluster sandwiches.
  - `eivlogit`: Errors-in-variables logit correction for known Gaussian measurement error.
  - `maxscore`: Bounded one-predictor binary maximum-score point estimation and classification.
- **Multinomial & Ordered Choice**:
  - `mlogit`: Multinomial logit with average and at-means marginal effects, substitution contrasts, and Hausman–McFadden IIA tests.
  - `clogit`: Balanced conditional logit with own- and cross-alternative delta effects.
  - `nlogit`: Two-level nested logit (non-normalized and common-scale normalized).
  - `ologit`: Proportional-odds ordered logit with category predictions, marginal effects, and proportional-odds score test.

---

## 6. Count Data & Mixture Models

- **Core Count Models**: `poisson` (ML and QMLE) and `nbreg` (NB2) with `offset()` / `exposure()`, robust/cluster covariance, `predict` (conditional means, log-means, PMF/CDF with delta SEs and logit-Wald intervals, discrete future-count intervals, raw/Pearson/deviance residuals).
- **Zero-Modified & Hurdle Models**: `zip` and `zinb` (zero-inflated Poisson/NB2), `hurdle` (logit participation + truncated Poisson/NB2).
- **Count Diagnostics**: `estat overdispersion` (NB1/NB2-direction score tests with model/row/cluster score variance) and grouped goodness-of-fit tests.

---

## 7. Censored, Truncated & Sample Selection

- **Censored & Truncated**: `tobit` (one-limit and two-limit `ll()` / `ul()` Gaussian Tobit with observed information, predictions, and AMEs), `truncreg` (lower-truncated Gaussian regression), `clad` (local one-predictor censored least absolute deviations with IID pairs bootstrap).
- **Sample Selection**: `heckman` (joint Gaussian ML with analytic observed information and explicit two-step Heckman with corrected covariance, independence test, and original-scale `expcond` / `expall` predictions).

---

## 8. Quantile Regression

- **Single & Joint Quantiles**: `qreg` (conditional quantile regression with IID Hall–Sheather, heteroskedasticity-robust, or one-way cluster covariance) and `sqreg` (simultaneous multi-quantile estimation with cross-quantile `test` / `lincom`).
- **Visualization**: `qregplot` (quantile slope profiles with OLS reference line and pointwise or finite-grid simultaneous bootstrap bands).

---

## 9. Survival & Duration Analysis

- **Setup & Nonparametric**: `stset` (delayed entry, censoring, failure events), `stdescribe`, `stsum`, `sts list` / `sts gen` / `sts graph` (Kaplan–Meier survival, Nelson–Aalen cumulative hazard, Greenwood/log-log pointwise limits, risk tables), `sts test` (log-rank and weighted equality tests, stratified).
- **Semi-Parametric & Parametric**:
  - `stcox`: Cox proportional hazards (Breslow, Efron, and exact discrete-time partial likelihood `exactp`; `strata()`; time-varying risk intervals; `cluster()`; `estat phtest` proportional hazards score tests; martingale and Cox–Snell residuals).
  - `streg`: Exponential, Weibull, and Gompertz proportional hazards models with optional unshared inverse-Gaussian or gamma frailty (`frailty(invgauss | gamma)`), hazard ratios (`hr`), and net survival predictions.
- **Competing Risks**: `stcif` (Aalen–Johansen cumulative incidence functions with pointwise uncertainty).

---

## 10. Causal Inference & Survey Design

- **Treatment Effects & Matching**:
  - `did`: Two-way panel difference-in-differences with `estat did` diagnostics and group-mean comparisons.
  - `drdid`: Two-period doubly robust DiD (OR, IPW, AIPW, paired refits, `estat drdid`).
  - `psbalance` & `psmatch`: Propensity-score balance diagnostics, overlap checks, nearest-neighbor (with Abadie–Imbens analytical variance), radius, Gaussian kernel, and stratification matching.
  - `dml`: Double/Debiased Machine Learning (partial-linear cross-fitting with Lasso, HC1 inference, and held-out diagnostics).
- **Complex Survey Design**: `svyset` (probability weights, strata, nested PSUs, and one-stage finite-population corrections `fpc()`) with `svy: regress`, `svy: logit`, `svy: probit`, `svy: poisson`, domain/subpopulation estimation, and Taylor-linearized variance.

---

## 11. Bayesian MCMC, Multiple Imputation & Regularization

- **Bayesian Estimation**: `bayes: regress`, `bayes: logit`, and `bayes: sureg` (Gibbs/MCMC posterior simulation, empirical Bayes ridge, posterior `lincom` contrasts, credible intervals, and `bayesplot` trace/density/autocorrelation SVG panels).
- **Multiple Imputation**: `mi` (joint-normal data augmentation, completed-data OLS and logit, original Rubin and Barnard–Rubin small-sample pooling, joint *D*₁ inference, and split *R*-hat / ESS chain diagnostics).
- **Regularized Regression**: `lasso`, `ridge`, `elasticnet`, `cvlasso`, `cvridge`, `cvelasticnet`, `postlasso` (row-fold cross-validation and post-selection OLS refits).
- **Resampling**: `bootstrap` (seeded `xoshiro256++` IID and whole-cluster pairs bootstrap with BCa/percentile/normal intervals and optional `coefdraws()` export for OLS, quantile, Poisson, and GEE).

---

## 12. Nonparametric Smoothing & SVG Graphics

- **Smoothing**: `lpoly` (local polynomial regression with HC1 intervals), `lowess` (ordered-row LOWESS with `tiebounds()` sensitivity), and kernel density estimation (Gaussian, Epanechnikov, biweight, rectangular).
- **Publication-Ready SVGs**: `line` (up to 4 series), `scatter` (with fitted/line overlays), `bar` (counts and shares), `histogram` (equal-width or discrete bins, density scale, KDE overlay), `sts graph`, `qregplot`, and `bayesplot`.
