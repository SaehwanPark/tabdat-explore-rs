# MMA chapter 21: pooled, between, first-difference within-FE, RE-GLS and interior RE-ML hours/wages analyses

[Start with the six-model comparison](compact.md) for Table 21.2. It
reports three wage SEs per design and distinguishes the 532 person means
from the original 5,320 records. Nine printed differences remain explicit.

**Partial empirical coverage.** Cameron–Trivedi (2005), §21.3 pp.709–714,
Table21.2 p.710: POLS/first-difference, Between/RE-GLS classical and Within slope/conditional-prediction
portions of the March2005 author
[`mma21p1panfeandre.do`](https://cameron.econ.ucdavis.edu/mmabook/mma21p1panfeandre.do)
and [output](https://cameron.econ.ucdavis.edu/mmabook/mma21p1panfeandre.txt).
The header's “Table21.1” is inconsistent with the explicit Table21.2 labels in
the POLS/FD sections and final table block; the latter identifies this slice.
[Compare unit-clustered FE and RE](clustered_reports.md) with classical
FE, preserving the fitted sample, covariance and three prediction targets.
The [three comparison tables](comparisons.md) retain eleven named estimates
across levels, person means and annual differences, with a common keyed export.
The [six bootstrap matrices](bootstrap_matrices.md) compare uncertainty on
the same ordered person draws and test sensitivity to duplicate labels.
The [source-pinned first-program inventory](inventory.md) separates its 20
analysis/reporting requirements, links current workflows and independent evidence,
and records the remaining historical-parity requirements. It is not a complete chapter
or book inventory. The [residual-program inventory](residual_inventory.md) maps
its distinct level, pooled/FE/RE/FD and individual analyses; the separate
[Table21.3 pooled residual matrix](pooled_residual_correlations.md) and
[Table21.4 within-FE residual matrix](within_residual_correlations.md) each
validate all100 year-pair correlations and5,320 source/prediction rows against R,
with45 separate printed-log facts per matrix. The [RE idiosyncratic residual
matrix](random_effects_residual_correlations.md) uses native `predict ..., e`
and validates the same 100 cells against plm `ranef` and 45 logged values.
Separate [observed-level matrices](level_correlations.md)
validate all200 lnhr/lnwg correlations against R and90 author-log values. The
[annual-FD matrices](fd_residual_correlations.md) validate243 cells and108 logged
values using explicit calendar pairs; the historical external `mom` binary's
identity remains unknown. The separate [individual lag-one composition](individual_autocorrelation.md)
validates all532 within-person correlations and both logged examples. A separate
[1979 cross-sectional fit](cross_section_1979.md) checks classical OLS inference
and all source/prediction rows. The [combined residual snapshot/report](residual_summary.md)
validates all5,320x30 source/prediction cells and55 summaries; one near-zero
historical RE mean's last printed digit remains unresolved. The [GLS companion
inventory](gls_inventory.md) maps the four working correlations, bootstrap and
reporting blocks; the separate [independent-working Gaussian GEE composition](independent_gee.md)
validates all5,320 source/prediction rows, working and person-sandwich matrices
and normal inference against R. The [P4 exchangeable report](exchangeable_p4.md)
adds the source-specific G/(G-1) person sandwich and normal/chi-square inference,
validated against R gee/dense matrices and25 printed facts. The separate [AR1
GEE composition](ar1_gee.md) validates keyed annual pairs, full working/unit
covariances and all source/prediction rows against R gee/dense matrices. The
[native AR(1) workflow](native_ar1_gee.md) retains a fitted GEE model and
checks its uncorrected sandwich, working inference and predictions against
the same dense R reference. The [explicit-time AR(1) bootstrap](ar1_gee_bootstrap.md)
also validates 500 distinct-copy refits, the draw stream, covariance and
percentile intervals. A separate [exchangeable bootstrap](exchangeable_gee_bootstrap.md)
refits coefficients, scale and exchangeable correlation on every draw.
The [native four-fit comparison](gee_comparison.md)
assembles eight named covariance reports on the common source cohort and
exports predictions from all four fitted models. The source-specific SQL
compositions retain pooled OLS.
The separate native [independent `xtgee` workflow](native_independent_gee.md)
keeps the raw uncorrected group-score sandwich distinct from the SQL P4
composition's `G/(G-1)` adjustment and independently checks the original MOM
sample, full covariance matrices, inference and predictions. The native
[unstructured `xtgee` workflow](unstructured_gee.md) keeps its selected
period-standardized fit for prediction and named reporting, with full Base-R
calculation checks. That method differs from the current Stata formula and the
historical author output, so exact Stata unstructured parity, the historical
72-of-500 discrepancy and historical bootstrap reporting remain open.
The [pooled sensitivity fit](pooled_pivot.md) recovers the displayed
unstructured estimates and explains which years carry score weight.
The [fourth program comparison](gee_p4.md) saves eight working and adjusted
sandwich reports, with source summaries and ordered predictions.
[Compare the four columns of Table 21.7](pooled_gls.md) in one export.
Inspect 500 separate unstructured refits and the years entering each score.
[Review the three bootstrap matrices](gee_bootstrap_matrices.md) and
compare the paired refits with the original log.
The [manual-program inventory](manual_inventory.md) now
separates29 auxiliary-OLS/reporting requirements, resolves the actual companion
filenames, and records the source/log GLS-HC1 row stored under an ML label.
[Run all four manual comparisons](manual_comparisons.md) to export the
prepared `MOM2.csv`, compare the two quasi-demeaning weights, and inspect
the working and person-clustered extra-slope tests together.
[Inspect four fixed-design bootstrap matrices](manual_bootstrap_matrices.md)
and compare individual resamples with `coefdraws`.
The [manual FE auxiliary covariance workflow](manual_fe_covariance.md) now validates
its three IID/HC1/person-CR1 rows, full covariance/slope intervals, named reports
and all5,320 predictions. Working5318/cluster531 DF and centered-intercept artifacts
are explicitly distinguished from canonical FE4787/normalized-intercept inference.
The [manual fixed-GLS-theta covariance comparison](manual_gls_covariance.md) now
validates its three auxiliary covariance rows/both coefficient intervals against
R/plm on all5,320 rows; native population/normal versus quasi-intercept/Student-t
scaling and valid negative raw unit-variance/theta0 controls are explicit.
The [manual fixed-ML-theta comparison](manual_ml_covariance.md) separately
validates ordinary/person-CR1 auxiliary matrices and both intervals against
independent ML likelihood/QR, including constrained theta0. These fixed-design
comparisons have different covariance targets from native ML. The distinct
[fixed-ML-theta whole-person bootstrap](manual_ml_bootstrap.md) validates its
B500 native-stream auxiliary uncertainty and original predictions against
independent likelihood/QR and indices, without re-estimating theta per draw.
The separate [balanced RE-ML whole-person bootstrap](random_effects_ml_bootstrap.md)
now audits500 component-refitting replications and266,000 native-stream draws
against independent R/Python, retaining the original native prediction model;
it is not a general ML bootstrap API or historical Stata draw replay. A separate
[component-refitting RE-GLS bootstrap](random_effects_gls_refit_bootstrap.md)
now audits500 per-draw Swamy–Arora component/theta refits,266,000 draws and
population-scale intercept/slope uncertainty against R/plm, with a readable/
CLI-v1 uncertainty table and preserved original prediction state.
The bounded [Gaussian PA GEE composition](gaussian_pa.md) now validates legacy
Pearson exchangeable correlation/RSS-N scale, full working and uncorrected
unit-sandwich covariance/normal95, all5,320 predictions/532 unit scores and12
printed author facts against R gee/dense matrices. Positive and negative
correlation controls pass. This source-specific composition retains pooled
OLS; the separate native `xtgee` command owns independent, exchangeable, AR(1)
and bounded period-standardized unstructured fits, with the independent and
unstructured estimators documented in [their workflows](native_independent_gee.md)
and [this workflow](unstructured_gee.md). The original report has no p-values, while
the P4 extension above supplies them. Explicit GEE prediction columns and
readable/CLI-v1 reports are provided. The distinct [normalized FE
level-intercept bootstrap](fe_level_bootstrap.md)
now refits500 within slopes/sample normalizations, validates full B-1 coefficient
covariance/type7 intervals against raw-copy R QR and retains all native original
FE predictions. Zero empirical slope variance is retained. The distinct native
[classical common-intercept workflow](classical_intercept.md) now validates full
normalized intercept/slopes covariance, Student-t95 and `_cons` lincom/test
against independent full dummy QR, including all5,320 original predictions.

POLS/FD/Between are **composed native SQL/OLS workflows**. `within.td` executes bounded
native `xtreg ..., fe id(id) time(year)`. All load, guard keys, fit, test the wage
slope, compute its 95% interval, summarize predictions/residuals and export usable
data through text/CLI-v1/scripts. POLS/FD compare three immutable named reports;
FE reports classical and unit-cluster results with a new `FixedEffectsResult`,
not `ols`. Between compares classical and HC1 named reports on person means. [Declared keys and
native transforms](declared.md) add a manual comparison on the same people.
The [conditional logit extension](panel_logit.md) studies disability
status on this panel and checks every current-row probability.
Whole-table coverage remains open. Interior ML is documented below.
The separate [Figure21.2 between-person source-data adaptation](between_figure.md)
uses exact-source-scale means, native LOWESS and an independently audited SVG;
the [Figure21.1 pooled adaptation](pooled_figure.md) validates all 5,320
person-year rows and SVG geometry. The [Figure21.4 first-differences adaptation](fd_figure.md)
validates all 4,788 raw-lag annual pairs and SVG geometry. The [Figure21.3
within adaptation](within_figure.md) validates all 5,320 exact-source-scale
transformed rows, distinct FE/auxiliary-OLS cluster inference and actual SVG
geometry. Historical tied-curve parity remains unresolved.

## Data and exact samples

Download the authors' public [MOM.dat](https://cameron.econ.ucdavis.edu/mmabook/MOM.dat).
It has 5,320 records of eight numeric fields: `lnhr lnwg kids ageh agesq disab id year`;
532 men, IDs1–532, each observed in 1979–1988 in person/year order. Source logs
have **two decimal places**; do not substitute chapter22's `MOMprecise.dat`.
Public access is not a redistribution license: no author dataset/program/log or
book pages are bundled. Download and use under the source's applicable terms.

`prepare.sh` invokes the strict AWK token-stream converter, preserves decimal
spellings and adds 1-based original-record `source_row` (not person ID). It accepts
CRLF, wrapped records and an unterminated last line. It rejects empty/incomplete,
malformed/nonfinite data and noninteger/out-of-range MOM keys **before** key
rounding; it stages beside the output, cleans up on failure and never overwrites
an existing file. Output parent directories must exist. CSV inference can store
`.00` keys as DOUBLE; their bounded integer **values** remain exact.

- **POLS:** unweighted `lnhr ~ 1 + lnwg`, all5,320 source rows. No optional
  covariates, year dummies, winsorization or further sample restriction.
- **FD:** compute `LAG` on raw rows, partitioned by `id`, ordered by `year`;
  retain only `year = previous_year + 1`, then fit `dlnhr ~ 1 + dlnwg`.
  Exactly4,788 annual pairs/532 people, ordered by id/year. The estimated FD
  constant is retained as in the author program; it is not the level intercept.
  Exports include current/previous source rows and years for sample audit.
- **Between:** one equally weighted person-mean row for each of 532 people,
  `mean_lnhr ~ 1 + mean_lnwg`. Both means use jointly finite outcome/wage
  pairs; on modified input, retain singleton people, omit people with no usable
  pairs, and never weight means by T_i. The export records each person's usable
  count and first/last usable year; these bounds do not imply gap-free input.
- **Within FE:** unweighted `lnhr ~ lnwg` with 532 absorbed person intercepts,
  all5,320 rows, no year effects or additional covariates. Unit centers are
  computed only after jointly finite outcome/predictor selection; singleton
  units are retained and counted on modified input. FE is not FD at T>2.
- All scripts reject duplicate/missing person-year keys before fitting and check
  nonempty numeric integer IDs1–532/years1979–1988 without altering source data.
  Unsorted/interleaved rows work; gaps are not bridged and no lag crosses people.
  Missing model values propagate through differences before finite-case fitting;
  exported adjacent-pair rows need not all be estimation rows on modified input.
  `RegressionResult.sample` distinguishes relation rows from dropped model cases.
  The explicit-key scripts use no panel declaration. The companion
  [calendar workflow](calendar.md) uses `xtdata`, keeps all person-years
  and separately verifies the same 4,788-pair FD regression.

## C21-P1-DATA: source summaries

[`data_summary.td`](data_summary.td) reproduces the bounded data-inspection
block in the first author program: ten year counts, all 18 source and generated
variable summaries, balanced-panel `xtdes` facts, and six overall/between/within
rows for `lnhr lnwg kids ageh agesq disab`. It requires the complete finite
5,320-row source sample, unique keys, 532 people and each year from 1979–1988;
it stops if the cohort or ten-year balance changes. The ten generated year
indicators are numeric `TINYINT` 0/1 columns, with the original `source_row`
removed from the author-style inventory after the provenance check.

The reusable `xtdes` result reports the balanced structure and all-one
ten-period pattern. It uses observed time keys and makes no calendar-step
inference. The `xtsum` rows use pooled sample moments for overall, sample moments of
person means for between, and `x_it - xbar_i + overall_mean` for within. Thus
the within min/max remain on the outcome scale. The Base R reference reports
the native raw-double calculations and a separate float32-rounded path for
checking the historical Stata log. The checker verifies the raw source,
converter token/order preservation, native results, published log values and
changed-cohort failures; all source hashes are pinned in
[`data_summary.md`](data_summary.md).

From the repository root, this reproduces the complete-source audit (requires
Rust/Cargo, R and Python 3):

```sh
repo=$(pwd)
work=$(mktemp -d)
curl -fsSL https://cameron.econ.ucdavis.edu/mmabook/MOM.dat -o "$work/MOM.dat"
curl -fsSL https://cameron.econ.ucdavis.edu/mmabook/mma21p1panfeandre.do -o "$work/mma21p1panfeandre.do"
curl -fsSL https://cameron.econ.ucdavis.edu/mmabook/mma21p1panfeandre.txt -o "$work/mma21p1panfeandre.txt"
sh examples/mma21p1panel/prepare.sh "$work/MOM.dat" "$work/MOM.csv"
(cd "$work" && cargo run --locked --manifest-path "$repo/Cargo.toml" -- --json -f "$repo/examples/mma21p1panel/data_summary.td" > data_summary.jsonl)
Rscript examples/mma21p1panel/data_summary_reference.R "$work/MOM.dat" "$work/reference"
python3 examples/mma21p1panel/check_data_summary.py \
  "$work/data_summary.jsonl" "$work/reference" "$work/MOM.dat" "$work/MOM.csv" \
  "$work/mma21p1panfeandre.do" "$work/mma21p1panfeandre.txt"
```

This is a source-specific workflow layered on reusable, read-only `xtdes` and
`xtsum` commands. It does not establish persistent panel state, Stata DTA
type/label parity, or the author's `save mom.dta` behavior.

## POLS/FD inference and interpretation

K=2 includes the intercept. Classical covariance is `(RSS/(N-K)) (X'X)^-1`;
HC1 is `N/(N-K)` times the independent-row score sandwich. Person clustering uses
`G/(G-1) * (N-1)/(N-K)` times the grouped-score sandwich with G=532. Coefficient,
`lincom` and one-restriction F=`t²` inference uses N−K Student-t/F denominator DF
for classical/HC1, and **G−1=531** for clusters. `RegressionResult.df_residual`
remains fit residual DF5318/4786; `lincom`/`test` expose the inference DF instead.
Finite-DF references are conventions, not exact robust/few-cluster coverage.

Classical and HC1 columns are comparison baselines, **not panel-robust**: row
independence is generally implausible, especially after differencing. Cluster
inference assumes independent people and permits arbitrary dependence within
person; it is not household/survey/multiway inference or a model for that
correlation. Differencing removes time-invariant additive person effects, not
all endogeneity; strict-exogeneity/identification assumptions remain necessary.
FD is not within-FE for T>2. Neither clustering nor differencing proves causality.

Native float64 results (rounded here):

| Model | Wage slope | Classical SE | HC1 SE | Person-cluster SE | Cluster p |
| --- | ---: | ---: | ---: | ---: | ---: |
| POLS | 0.0827435453 | 0.0091251365 | 0.0203041511 | 0.0292711464 | 0.0048788984 |
| FD | 0.1089851494 | 0.0213351420 | 0.0688513527 | 0.0837266162 | 0.1935906805 |

The FD cluster result illustrates why the classical significant t-test cannot
simply be interpreted as panel-robust evidence. Residual summaries/exports are
descriptive diagnostics, not serial-correlation or specification tests. Gaussian
working likelihood uses RSS/N, not a true panel likelihood; do not compare a
level-response likelihood with a differenced-response likelihood as an LR test.
Named reports are separate within each cohort, not restorable model caches.

## Within FE: inference, retained effects and predictions

`xtreg lnhr lnwg, fe id(id) time(year)` absorbs G person intercepts but reports
only p=1 slope. Classical covariance uses RSS/(N-G-p), residual/inference
**DF4787**. `cluster(id)` or its FE-specific alias `robust` uses grouped within
scores, correction **G/(G-1)*(N-1)/(N-p)** (R plm Arellano `sss`, nested-unit
convention), and slope/test t/F **DF531**. This is deliberately not OLS HC1 or an
N-G-p cluster correction. Other cluster variables are unsupported. Finite-DF
robust calibration and independence across people remain assumptions, not a
few-cluster guarantee. General native FE allows numeric/text/boolean unit IDs,
exact integer/decimal time keys and gapped/unbalanced/interleaved input; all raw
keys are audited before model-case deletion. Use integer/DECIMAL types for wide
IDs: DOUBLE cannot recover precision lost before fitting.

| Native float64 Within result | Value |
| --- | ---: |
| Wage slope | 0.1676754886 |
| Classical SE | 0.0188700064 |
| Unit-cluster SE | 0.0849626112 |
| Cluster p (DF531) | 0.0489542761 |
| Common-intercept normalization point | 7.2198919797 |
| Classical common-intercept SE | 0.0493433967 |
| Within R² | 0.0162265699 |

The common intercept c=mean(y)-mean(X)beta retains its explicit normalization:
unit deviations u have estimation-observation-weighted mean zero and total unit
intercepts are c+u. [Classical analytic inference](classical_intercept.md) now
reports its SE/t/p/95CI and full cross-covariance with slopes, conditional on the
retained cohort/design; this is not pairs-bootstrap composition uncertainty.
Unit-cluster fits explicitly withhold common inference. No individual unit-effect
coefficient SEs are reported. A conventional
nonclustered FE fit additionally reports the classical F test that all unit
intercepts are equal, comparing pooled and within RSS on the same sample with
F(G-1,N-G-p) degrees of freedom. It assumes independent homoskedastic errors;
exact finite-sample calibration also requires normal errors. Clustered FE
withholds this classical test. It does not provide a cluster-robust unit-effects
test, sigma-u/rho inference or likelihood. Conditional level-fit R² includes
fitted unit effects and is **not** Stata overall/between R². `lincom`/`test`
include `_cons` for available classical normalized inference, otherwise retained
slopes only; residual summaries are not Hausman,
serial-correlation or other specification tests. FE removes additive
unit-constant effects, not all endogeneity; strict-exogeneity/identification
assumptions still matter.

Predictions use **current rows, retained coefficients and estimation-sample
centers**, without refitting:

- `xb` (also bare predict): c+current X beta, **not conditional fitted levels**.
- `xbu`: retained total unit intercept+current X beta; use for fitted levels.
- `u`: retained normalized unit deviation, independent of current y/X.
- `residuals`: current y minus xbu.

Conditional modes require the original ID name/type, but not time. Missing,
nonfinite or unestimated IDs produce NULL, never a zero effect. An entirely
excluded unit has no retained effect. Missing/nonfinite required values and
unrepresentable calculations produce NULL. xb needs no ID. Changing current
rows/order does not change the retained effects/covariance. Missing columns,
ID type mismatch, unsupported modes/intervals or existing targets fail without
publishing a column or changing fit/data. A failed runtime FE fit clears stale
estimation; syntax errors preserve it. No named FE report snapshots are supplied.

## Reproduce

From the repository root, using pinned Rust/Cargo1.99.1:

```sh
root=$(pwd)
cargo build --locked
work=$(mktemp -d)
cd "$work"
curl -fsSL https://cameron.econ.ucdavis.edu/mmabook/MOM.dat -o MOM.dat
printf '2fe194d6113e5790a008adcac1ca168be5531924b40349a810a6683aef800d77  MOM.dat\n' | shasum -a 256 -c -
sh "$root/examples/mma21p1panel/prepare.sh" MOM.dat MOM.csv
"$root/target/debug/tabdat-explore-rs" --json -f "$root/examples/mma21p1panel/pooled.td" > pooled.jsonl
"$root/target/debug/tabdat-explore-rs" --json -f "$root/examples/mma21p1panel/first_difference.td" > fd.jsonl
# Development-only reference; installed TabDat requires neither R nor Python.
Rscript "$root/examples/mma21p1panel/reference.R" "$work/MOM.dat" "$work/reference"
python3 "$root/examples/mma21p1panel/check_reference.py" "$work" "$work/reference" "$work/MOM.dat"
"$root/target/debug/tabdat-explore-rs" --json -f "$root/examples/mma21p1panel/within.td" > within.jsonl
Rscript "$root/examples/mma21p1panel/within_reference.R" "$work/MOM.dat" "$work/within_reference"
python3 "$root/examples/mma21p1panel/check_within_reference.py" "$work" "$work/within_reference" "$work/MOM.dat"
```

Use a **fresh** directory for reruns: exports intentionally refuse existing
paths. For readable results, copy MOM.csv to another fresh directory and run the
same scripts with `--text` instead of `--json` (save stdout to `.txt`). Default
batch/script success is quiet. Paths inside scripts resolve from the process's
working directory. A script stops on error; it is not a transaction rolling back
all earlier session effects. Source files are never rewritten.

## Independent evidence and limits

R4.6.1 `lm` (QR), sandwich3.1.1 `vcovHC(type='HC1')` / `vcovCL(type='HC1',
cadjust=TRUE)`, independent grouped-score correction algebra and Student-t/F
reference functions validate **180 scalar quantities**: both designs, all three
covariances, coefficients/SEs/tails, full covariance, fit statistics, tests and
slope intervals/DF. All **10,108 exported rows /111,188 numeric cells** are audited,
including original source values/keys, every difference and fitted/residual value.
Absolute tolerance is1e-9; nonzero p-values use relative1e-8 (zero tails must be
zero); row/year/person identities compare exactly. No algorithm or tolerance is
changed to fit the author log.

The author's `describe` explicitly records float32 variables. Its POLS displayed
slope0.0827436 differs in the last displayed digit from rounding native float64
slope0.0827435453. R separately reproduces the float32 ingestion **and generated
differences**, checking24 coefficient/SE facts in `author_printed.csv` within
half a unit of their original printed precision. These float32 facts are not
the native numerical oracle. Author files' SHA256:

- `.do`: `775890ef25903477e5be24027c070705910247daf46f9ed7b13d0ed0b48cc44a`
- `.txt`: `3c4e65bdfcd6fe8f77fe32361bc29e041ad7caf9268ba35ecf52e2c78d5b88f6`

`tests/mma21_panel_workflow.rs` runs the actual scripts on a small synthetic,
reverse/interleaved, gapped/incomplete panel, checks exact previous-row identity,
NULL propagation, estimation/cluster DF, identical JSON/text exports, key-error
stopping, input preservation, refused exports and converter failure cleanup.
The synthetic fixture protects semantics but is not textbook evidence by itself.
Verified on macOS arm64; no broader platform claim follows.

For FE, R4.6.1/plm2.6.7, explicit LSDV and independent grouped-score algebra
validate **64 scalar quantities**, all **5,320 exported rows/90,440 cells** and
**1,064 recovered unit-intercept comparisons** (532 units under both covariance
choices). Every original field/key, common/conditional fit, normalized effect,
residual, slope covariance/SE/tail/test/interval/DF and advertised fit statistic
is checked. Separate float32 ingestion reproduces **six printed Within facts**
(slope, classical SE, common-intercept point, sigma-e, within R² and slope F) at
half a unit of original printed precision. Author bootstrap SEs are not the
native analytic cluster oracle. The new classical unit-effects F diagnostic is
separately compared with `plm::pFtest` across balanced, unbalanced and interleaved
synthetic fixtures; the original MOM source is not bundled. No individual
unit-intercept coefficient covariance or cluster-robust unit-effects test is
claimed. The same absolute1e-9/nonzero-tail relative1e-8 tolerances apply; native
float64 is never rounded to mimic Stata8.

Synthetic numerical fixtures add **855 R/plm/LSDV comparisons** across balanced,
unbalanced/singleton and interleaved designs, including two slopes/full
covariance, shifts and post-estimation. Runtime tests cover exact UBIGINT keys,
joint-case centers, current-vs-retained semantics and failure atomicity. The
actual within script also runs on the small gapped/incomplete CLI fixture, with
absorbed/inference DF, all prediction modes, source order, identical text/JSON
exports and refused overwrites checked. Full-source text/JSON exports were also
byte-identical. No author data/program/log is bundled by these references.

**Still required:** remaining illustrated ML inference, Hausman and panel-specific
residual/model-comparison diagnostics beyond the bounded conventional unit-effects
F test, bootstrap/RNG, optional richer designs,
lowess/Figures21.1–21.4, remaining Table21.2/book outputs and other panel
illustrations. This slice completes neither the panel family nor MMA-PANEL.

## Between: mean-response inference and reproduction

`between.td` audits all raw keys before case deletion, selects joint-finite
lnhr/lnwg rows, and groups by ID in ascending order into `between_means`.
The active relation becomes the person means, leaving the input CSV intact.
It fits an intercept and wage slope, stores classical/HC1 reports, tests the
slope, computes its interval, summarizes fitted means/residuals and exports
`panel_between_predictions.csv`. Its OLS result reports **N=532 mean rows**,
not 5,320 original records. The initial key audit reports original counts.
Predict/residual values describe person means, not individual-year hours or
recovered individual effects. Other model values/covariates are outside this
design. Empty/rank-deficient mean designs fail without a completed fit/export;
existing exports are never replaced. Earlier script effects are not rolled back.

Classical covariance is RSS/(G-2) times inverse mean-design crossproduct;
HC1 is G/(G-2) times the sandwich of independent-person mean-row scores.
Both use Student-t/F DF530 on the original sample. The wage slope is
0.0668378461, classical SE0.0196634913/p0.0007270164 and HC1
SE0.0243184885/p0.0061921439; between R²0.0213344794 and residual
SD0.1772554957. HC1 assumes independent people, permits heteroskedastic mean
errors, and is an analytic comparison, **not the author's panel bootstrap**.
There is one score row per person, so no additional person-cluster fit is needed.
Neither averaging nor HC1 removes correlation between wages and person effects;
this is not FE or a causal identification argument. The Gaussian working
likelihood is for mean responses, not a panel likelihood or a valid cross-design
LR comparison. The reported R² is mean-response OLS R², not within/overall R².

Append these commands to the fresh-directory reproduction above:

```sh
"$root/target/debug/tabdat-explore-rs" --json -f "$root/examples/mma21p1panel/between.td" > between.jsonl
Rscript "$root/examples/mma21p1panel/between_reference.R" "$work/MOM.dat" "$work/between_reference"
python3 "$root/examples/mma21p1panel/check_between_reference.py" "$work" "$work/between_reference" "$work/MOM.dat"
```

R4.6.1/lm and sandwich3.1.1 independently validate **60 scalar quantities**:
coefficients/SEs/tails, full covariance, fit statistics, tests and slope
intervals/DF under both covariances. All **532 exported rows/4,256 cells**
compare person identity, counts, year bounds, means and predictions/residuals.
The checker pins the original source hash; tolerance is absolute1e-9 for numeric
values, relative1e-8 for nonzero tails, exact identities/counts/year bounds.
Separate float32 ingestion reproduces **seven author printed classical facts**
at half their printed precision; float64 is never rounded to match the old log.
The synthetic CLI case checks unequal row counts, a singleton, an entirely
excluded person, missing outcome/predictor pairs, exact mean membership,
equal-person weighting, inference DF, identical text/JSON exports and overwrite
refusal. Bad keys, no usable pairs and rank-deficient designs fail before export.
No original data, program or log is redistributed. The separate
[native `xtreg ..., be` comparison](native_between.md) retains the panel sample
and validates the manual program's stored classical and HC1 comparison.

## RE-GLS: balanced Swamy–Arora workflow

`random_effects.td` executes the classical coefficient/inference portion of
Table21.2's RE-GLS column: guard original MOM keys, fit native
`xtreg lnhr lnwg, re id(id) time(year)`, inspect normal coefficient intervals
and joint zero-slope Wald inference, predict population xb/residuals, summarize
and export `panel_re_gls_predictions.csv`. Source order and all original fields
remain in the export. This is a separate `RandomEffectsResult`, not OLS or FE.
There is no production R/Python dependency.

The exact published design is lnhr~1+lnwg on all5,320 rows/532 people/T10.
This author-table fit audits raw unit/time keys before joint finite-case
selection. Retained groups must have equal counts T>=2; G>p+1; both within and
between preliminary designs must identify every slope. Entirely excluded units
are omitted. Interleaved/gapped data are allowed; equal counts do not promise
common years. Time-invariant predictors, weights, arbitrary cluster variables
and alternative component estimators are not supplied. The separate unbalanced
Swamy–Arora extension below covers unequal retained counts.

Variance and inference are explicit:

- sigma_e² = within RSS/(N-G-p).
- raw sigma_u² = between mean-row RSS/(G-p-1) − sigma_e²/T;
  sigma_u²=max(0,raw sigma_u²). The raw estimate is reported, including negatives.
- theta=1−sqrt(sigma_e²/(sigma_e²+T*sigma_u²)); quasi-demean outcome, slopes
  **and intercept**. A zero unit component gives theta0/pooled OLS coefficients.
- Model-based covariance = transformed RSS/(N-p-1) times inverse transformed
  crossproduct, matching balanced R/plm and the author GLS output. The final
  covariance scale is distinct from the preliminary sigma_e² estimate.
- Coefficients use normal z/two-sided tails/95% intervals; the joint slope Wald
  uses asymptotic chi-square(p). Residual DF5318 describes the transformed scale,
  **not a Student-t reference**. Zero/nonfinite sigma_e², rank/DF failure,
  numerically degenerate covariance/intervals or a lost transformed intercept
  fail without a published fit. No within/between/overall R² or panel likelihood
  is reported. General `test`/`lincom` and named RE reports are not installed.

Native float64 wage slope0.1193322439 has SE0.0136312206 (normal inference);
component SDs are about0.23278339/0.16124733 (idiosyncratic/unit), rho0.32424354.
RE assumes unit effects exogenous to regressors and the specified error-component
covariance with independent units; model-based SEs are not panel-robust or a
few-unit guarantee. These assumptions require judgment, not inference from the
successful fit. The analytic SE is not the author's panel bootstrap SE.

`predict ..., xb` (also bare predict) evaluates the retained common intercept
and slopes on **current X**, with no ID/time needed. `residuals` is current y
minus population xb, including the unit component. For [keyed linear RE
predictions](random_effects_residual_correlations.md#predict-after-fitting) use
`theta` for quasi-demeaning, `u` for the fitted random intercept, `xbu` for the
conditional level and `e` for the idiosyncratic residual. Missing/nonfinite required cells or arithmetic yield NULL.
Data edits/reordering do not refit the model. Prediction/unsupported restriction
failures preserve fit/data; failed explicit-key RE fit attempts clear stale
estimation and preserve data. Legacy bare RE unsupported requests and parse
errors preserve the previous fit. Exports refuse existing destinations.

From the fresh reproduction directory above:

```sh
"$root/target/debug/tabdat-explore-rs" --json -f "$root/examples/mma21p1panel/random_effects.td" > random_effects.jsonl
Rscript "$root/examples/mma21p1panel/random_effects_reference.R" "$work/MOM.dat" "$work/re_reference"
python3 "$root/examples/mma21p1panel/check_random_effects_reference.py" "$work" "$work/re_reference" "$work/MOM.dat"
```

R4.6.1/plm2.6.7 plus explicit independent matrix algebra validate **30 scalar
quantities** (full covariance, coefficient z/tails/intervals, component variances,
transformation, fit scale and Wald) and **58,520 exported cells/5,320 rows**
covering every original field/key and population prediction/residual. Absolute
1e-9/nonzero-tail relative1e-8 tolerances and exact row/person/year identity
remain unchanged. Separate float32 ingestion reproduces **eight author printed
GLS facts** at half-unit printed precision. Synthetic R/plm/matrix fixtures add
**352 numerical comparisons**, including two slopes/full covariance,
interleaving, outcome shifts and negative raw unit variance truncation. Runtime
and CLI tests check joint-case membership/balance, fully excluded units, current
predictions after edits/dropped IDs, normal reporting, identical text/JSON exports,
raw-key/unbalanced/sample failures, atomic errors and export/source preservation.
Full-source text/JSON exports are also byte-identical.

See [the inventory](inventory.md) for separate ML, Hausman, bootstrap
and table evidence and the outstanding historical discrepancies.
This bounded balanced classical RE-GLS portion does not complete
the column/table, panel family or textbook target.

## Pooled whole-person bootstrap

The separate [pooled bootstrap workflow](pooled_bootstrap.md) uses the original
5,320 person-years and 532 people, with 500 seeded whole-person pairs draws and
an explicitly distinct native RNG from the author's Stata run. R independently
validates all bootstrap summary/covariance quantities and every exported
prediction row; the wage bootstrap SE is 0.02881286627. The current OLS fit
remains available for prediction. This is not a few-cluster guarantee or an
automatic FE/RE bootstrap.

## First-difference whole-person bootstrap

The separate [first-difference bootstrap workflow](fd_bootstrap.md) forms
consecutive-year differences before finite-pair filtering and resamples the
532 people in whole blocks for 500 seeded draws. Independent R validates the
4,788 original annual pairs, full bootstrap covariance and predictions; wage
bootstrap SE is 0.08284363321. The native RNG differs from Stata's historical
run. Missing levels and year gaps are not bridged; bootstrap metadata describes
the retained pair frame, with candidate/excluded counts reported separately.
This is not automatic FE/RE refitting or a finite-sample coverage guarantee.

## Unit-cluster RE extension

`random_effects_cluster.td` supplies both explicit `cluster(id)` and equivalent
`robust` fits on the same balanced MOM design. Neither changes sample,
components, theta, coefficients or population predictions. The clustered
sandwich uses scores of the **quasi-demeaned** design/residuals and multiplier
**G/(G-1)*(N-1)/(N-K)** with K=p+1 including the transformed intercept.
This is R/plm Arellano `sss`, not FE's nested-effect N-p denominator, independent-row
HC1 or a substitution of preliminary sigma_e². Score groups are summed in key
order to make repeated fits/aliases reproducible; this also stabilizes the shared
OLS/IV/FE cluster path without changing its formulas.

Coefficient intervals/tails remain normal and the omnibus zero-slope Wald uses
chi-square(p), not G-1 t/F. A singular slope covariance yields unavailable Wald
statistic/p and an explicit reason, preserving requested p, positive marginal SEs
and predictions; no pseudoinverse or reduced-rank test is invented. Zero/nonfinite
marginal variances remain a fit failure. Component diagnostics and residual DF
retain their meanings under the selected covariance.

The original wage slope remains0.1193322439; cluster SE0.0514015848,
normal p0.0202562407 and 95% interval[0.0185869889,0.2200774990]. The much
larger SE than model-based0.0136312206 demonstrates the inferential consequence
of allowing arbitrary within-person dependence. It assumes independent people
and exogenous unit effects; it is not the author's bootstrap, household/site,
survey/multiway inference or a few-cluster guarantee. It supplies no additional
claimed Table21.2 bootstrap output or whole-column/table completion.

From the fresh reproduction directory above:

```sh
"$root/target/debug/tabdat-explore-rs" --json -f "$root/examples/mma21p1panel/random_effects_cluster.td" > random_effects_cluster.jsonl
Rscript "$root/examples/mma21p1panel/random_effects_cluster_reference.R" "$work/MOM.dat" "$work/re_cluster_reference"
python3 "$root/examples/mma21p1panel/check_random_effects_cluster_reference.py" "$work" "$work/re_cluster_reference" "$work/MOM.dat"
```

R4.6.1/plm2.6.7 and explicit grouped-score matrix algebra validate **31 scalar
quantities per alias /62 across both fits**, with identical native alias results,
and all **69,160 exported cells/5,320 source/design/prediction rows**. Absolute
1e-9/nonzero-tail relative1e-8 tolerances and exact source identity stay unchanged.
Text/JSON full-source exports are byte-identical. Synthetic fixtures add **438
R/plm/group-score comparisons**, including two slopes/full covariance, shifts,
interleaving, zero unit variance and estimable designs with singular clustered
slope covariance. Runtime/CLI tests exercise alias equality, unchanged point fit,
sample/components/predictions, arbitrary-cluster errors/cleared stale fits,
current prediction preservation, unavailable-Wald text/JSON and normal prediction
from that retained fit, as well as source/export/error contracts. Unbalanced GLS
and its unit-cluster covariance are documented in the separate sensitivity
workflow below.
The [inventory](inventory.md) separates the remaining printed inference
and resampling gaps from this clustered comparison.

## Interior RE-ML coefficient/likelihood workflow

`random_effects_ml.td` executes `xtreg lnhr lnwg, mle id(id) time(year)` on
all5,320 MOM rows/532 people/T10, reports normal coefficient uncertainty and
joint slope Wald, marginal likelihood and a re-estimated intercept-only null/LR,
then summarizes and exports population xb/residuals. This is Gaussian marginal
ML, not REML. Assumptions include exogenous unit effects, independent people and
the specified Gaussian error-components distribution; a fit does not establish
identification. Do not use level-versus-FD likelihoods as an LR comparison.

Covariance is the beta block of the inverse joint observed information for beta,
log(sigma_e²), log(sigma_e²+T*sigma_u²). R4.6.1/nlme3.1.169 validates point fits
and marginal likelihoods; independent matrix information is numerically checked
with base-R `optimHess`. The exact-stationary float64 fit has slope0.1195474024,
SE0.0137485749, LL−266.9114970638, null LL−304.9798136110 and slope LR76.1366330945.
The nlme default conditional coefficient SE (about0.0136506997) is a different
convention and is not substituted. Under float32 ingestion, point estimates and
likelihood reproduce author precision, but several printed Stata8 SEs differ
slightly from exact stationary joint information. That historical discrepancy
remains unresolved; this does not validate the published uncertainty column or
whole Table21.2. Tolerances are not widened to match it.

The original-MOM fit is interior; the supported workflow is **balanced**: retained T>=2, G>p+1,
full within rank, no weights/time-invariant predictors. The profile
scans eta in[0,24] at0.5 spacing, polishes detected positive-to-negative score
crossings, and compares their likelihoods with the zero-component boundary.
This is not proof of a global maximum for arbitrary designs. Unresolved upper
tails, nonstationarity and nonpositive
joint information fail explicitly, clearing stale model state without altering
data. Zero-unit-variance fits use the constrained inference below. If either the
full or intercept-only null fit is on that boundary, the ordinary slope LR
p-value is withheld with a reason. The one-sided unit-variance LR test is reported
with its boundary-mixture reference. On the original MOM sample it gives
LR=1147.0828086 and mixture p=9.6575701e-252; this method extension is not an
author-reported Table21.2 result.

For positive interior fits, `ml.variance_component_inference` transforms the joint
observed-information covariance to delta-method SEs on the variance scale and
exponentiated 95% log-Wald intervals. Balanced ML stores log(sigma_e²) and
log(sigma_e²+T*sigma_u²), so unit-variance uncertainty uses both covariance
coordinates. At a zero-unit-variance boundary, its SE/interval is null with a
reason; no regular normal or profile interval is claimed. This inference is
model-based and does not provide a robust LR reference.

Reproduce after preparing MOM.csv and checking the source hash as above:

```sh
cd "$work"
"$root/target/debug/tabdat-explore-rs" --json -f "$root/examples/mma21p1panel/random_effects_ml.td" > random_effects_ml.jsonl
Rscript "$root/examples/mma21p1panel/random_effects_ml_probe.R" "$work/MOM.dat" float64 "$work/re_ml_reference"
python3 "$root/examples/mma21p1panel/check_random_effects_ml_reference.py" "$work" "$work/re_ml_reference" "$work/MOM.dat"
# Optional separate historical-storage audit:
Rscript "$root/examples/mma21p1panel/random_effects_ml_probe.R" "$work/MOM.dat" float32
```

The full-source audit compares **48 scalar quantities** and **58,520 exported
cells/all5,320 source/design/prediction rows**, including complete joint and
coefficient covariance, intervals, normal tails, both likelihoods and LR, with
absolute1e-9/nonzero-tail relative1e-8 and exact source identity. Text/JSON exports
are byte-identical. **495 synthetic comparisons** cover two slopes/full covariance,
the unit-variance boundary-mixture test, shifts/interleaving and the boundary-null
reference policy. The latter also
exercises a negative score at eta=0 with a higher interior optimum; an independently
initialized nlme fit checks that interior solution. Runtime/CLI tests cover joint
sample mapping, current-data predictions, unavailable-mode errors and data/state
preservation, including zero-component fit failure. No production R/Python is used.

The precise historical ML inference remains open. See the
[household profiles](../mma24p1olscluster/profiles.md) for current
population coefficient restrictions. A manual core-only original
probe remains available via `TABDAT_REML_SOURCE` (the historical variable name):

```sh
(cd "$root" && TABDAT_REML_SOURCE="$work/MOM.dat" cargo test --locked -p tabdat-stats --test random_effects_ml_original_source -- --ignored --nocapture)
```

### Zero-unit-variance ML extension

The same `mle` workflow now accepts a selected eta=0/sigma_u²=0 profile maximum,
checking the nonpositive inward score instead of demanding interior stationarity.
The point fit equals pooled Gaussian ML, with sigma_e²=RSS/N, theta=rho=0.
This is not an automatic OLS-report fallback: coefficient covariance uses the
observed information constrained to beta/log(sigma_e²), with normal rather than
Student-t inference and no RSS/(N-K) correction. There is no regular normal-Wald
unit-variance SE. The one-sided profile LR test uses the asymptotic 50:50
chi-square(0,1) mixture (Self and Liang 1987
[doi:10.1080/01621459.1987.10478472](https://doi.org/10.1080/01621459.1987.10478472));
it is not a finite-sample or few-unit correction. The existing bounded
profile still does not prove global optimality for arbitrary designs.

CLI-v1 marks `ml.unit_variance_boundary`, uses
`constrained_observed_information` at the boundary, and gives the matching K+1
joint parameter names/covariance. Interior fits retain the K+2 representation.
Ordinary slope LR references are withheld if either full or null variance is on
the boundary, with full/null/both reasons. The strict interior-only Rust entry
point and public result-struct fields remain compatible; its boundary rejection
is preserved. Metadata derives the flag from eta, without adding a required Rust
construction field. GLS/cluster behavior remains unchanged.

Three small balanced designs validate **378 base-R Gaussian lm ML quantities**:
coefficients, normal uncertainty/intervals/Wald, complete constrained and beta
covariance, every fitted/residual value, ML variance and both likelihoods/LR.
Base-R `optimHess` independently checks constrained information; `nlme` checks
interior null fits, and base-R intercept-only Gaussian ML checks a boundary null.
Cases include shifted/interleaved input and full/null/both boundary combinations
across this extension and the existing interior fixtures. Tolerances stay
absolute1e-9/nonzero-tail relative1e-8; all447 baseline interior comparisons remain
intact, with40 added variance-component uncertainty values and eight unit-variance
test values.
Runtime/CLI checks protect successful model replacement, unchanged raw data,
population prediction/export, explicit constrained JSON/text, identical text/JSON
CSVs, and genuine degenerate fit failure clearing stale state while preserving data.
This adds synthetic boundary-method evidence; it does not add a published
Table21.2 row or resolve the historical Stata8 SE discrepancy.

### Unbalanced Gaussian ML sensitivity workflow

The workflow targets the same lnhr~1+lnwg analysis on an explicit sensitivity cohort: omit
(id divisible by3, year1980 or1985) and (id divisible by7, year1981–1983),
retaining original source-row identity/order. The audited source gives4,738 rows,
532 people and retained counts5–10. This changes the published sample and is
method/sensitivity evidence, not another author-table replication.

Use per-unit quasi-demeaning and determinant terms for v_g=sigma_e²+T_g*sigma_u²,
with a bounded scalar profile eta=log(1+T_min*sigma_u²/sigma_e²). Re-estimate the
intercept-only null with the same unequal-count likelihood; its intercept is
variance-weighted, not automatically the grand mean. The full beta /
log(sigma_e²) / log(sigma_u²) observed information is checked against independent R/nlme and
numerical Hessians, including singleton/interleaved/shifted and boundary cases.
Balanced/strict-interior APIs and outputs are preserved. Reports give unequal counts and
theta ranges explicitly, with a distinct unbalanced JSON result; keep the
zero-unit boundary constrained and ordinary LR-reference withholding intact.
The script provides load/guard/cohort/fit/report/predict/export. The full native
MOM audit compares65 reported scalars and52,118 exported cells/all4,738 rows;
text/JSON CSVs are byte-identical. The source comparison includes the 10
variance-component uncertainty values and both unit-variance LR values. Across
fixtures, the531 synthetic comparisons include singletons, shifts,
interleaving, interior and zero-unit boundary fits; 65 compare component SEs and
log-Wald intervals across balanced, unbalanced and boundary cases. Runtime tests check actual
joint-case counts, retained metadata after current-data changes, and failed fit
state. Tolerances remain absolute1e-9/nonzero-tail relative1e-8. No production
R/Python dependency is added.

Reproduce in a fresh directory containing prepared MOM.csv (paths as above):

```sh
"$root/target/debug/tabdat-explore-rs" --json -f "$root/examples/mma21p1panel/random_effects_ml_unbalanced.td" > random_effects_ml_unbalanced.jsonl
mkdir unbalanced_reference
Rscript "$root/crates/tabdat-stats/tests/fixtures/random_effects_ml_unbalanced_reference.R" unbalanced_reference/reference.csv unbalanced_reference/predictions.csv "$work/MOM.dat"
python3 "$root/examples/mma21p1panel/check_random_effects_ml_unbalanced_reference.py" . unbalanced_reference "$work/MOM.dat"
```

The full/null LL are−268.1239288317/−306.7565090109 (slope LR77.2651603583).
The log-wage slope is0.124026401777 with joint-information SE0.0141569248153.
Unequal ML JSON uses `UnbalancedRandomEffectsMlResult`, null common T/theta,
actual count/theta ranges and eta reference T_min. The Rust group_size=0 sentinel
uses retained-sample range methods, with no new required result-struct fields.
The bounded profile, covariance assumptions, boundary LR withholding and original
printed-Stata8 uncertainty discrepancy remain as documented above.

### Classical FE–RE Hausman comparison — §21.4.3 p.719

[`classical_hausman.td`](classical_hausman.td) and its
[contract and reference audit](classical_hausman.md) implement the separate
model-based balanced one-slope FE–RE covariance-difference test. On the original
5,320 observations, chi-square(1)=13.7259113889, p=0.0002115161044; independent
R/plm checks12 quantities and58,520 export cells. `estat hausman` uses the
retained RE sample and rejects invalid covariance differences. This classical
comparison requires RE efficiency under the null and is **not cluster robust**;
the robust auxiliary workflow below is distinct. General multivariate,
unbalanced, clustered and ML native comparisons remain unsupported.

### Ordinary auxiliary Hausman comparison — §21.4.3

The separate [ordinary auxiliary workflow](iid_hausman.md) validates the manual
nonrobust H=t² on balanced joint cases against R/plm/QR. It reports a working
F(1,N-3) tail, not the asymptotic chi-square tail, and its contrast is
within-minus-Between, not direct FE-minus-RE or covariance subtraction.

### Robust auxiliary Hausman comparison — §21.4.3 p.719

[`robust_hausman.td`](robust_hausman.td) implements block7 of the authors'
March2005 [manual panel program](https://cameron.econ.ucdavis.edu/mmabook/mma21p2panmanual.do)
and [output](https://cameron.econ.ucdavis.edu/mmabook/mma21p2panmanual.txt),
on all5,320 MOM rows/532 people/T10 with lnhr~1+lnwg. The first author program
warns that conventional FE-minus-RE covariance subtraction is invalid when
residual within-person dependence makes RE inefficient. This workflow uses the
preferred auxiliary regression, not that conventional test.

After auditing all raw keys and unique integer source_row1..5320, select joint
finite lnhr/lnwg cases. Compute unit means and balanced Swamy–Arora components:
sigma_e²=within RSS/(N-G-1); raw sigma_u²=between RSS/(G-2)-sigma_e²/T,
truncated at zero. Require balanced T>=2/G>3, identified within/between designs,
positive finite sigma_e² and finite theta in[0,1). The complete MOM sample has
no exclusions; an entire excluded unit is allowed, while residual imbalance
fails. Ordered window/aggregate inputs preserve deterministic source/design
values across text/JSON. No panel declaration or implicit lag operation is used.

Regress quasi_lnhr=lnhr-theta*mean_lnhr on an intercept,
quasi_lnwg=lnwg-theta*mean_lnwg and within_lnwg=lnwg-mean_lnwg, clustered by id.
The restriction within_lnwg=0 is the comparison: use the existing OLS group-score
multiplier G/(G-1)*(N-1)/(N-K), K3, and t/F reference DF G-1. The one-restriction
F equals the author's displayed H=t², **1.649507405254**, with native F(1,531)
p=**0.199586037144**. Its asymptotic chi-square(1) tail would be0.199025989128;
these references are not silently interchanged. `lincom` supplies the auxiliary
coefficient interval; predictions/residuals belong to the auxiliary regression,
not the original lnhr equation. Raw and every transformed column are exported.

This is asymptotic panel-robust inference under independent units and the
maintained linear/exogeneity conditions, not a few-cluster or finite-sample
exact guarantee. The generated transformation is treated as fixed in the
auxiliary covariance, following the author program. Failure to reject does not
prove RE exogeneity or automatically select a model. It is not a test that the
unit variance is zero. No general native `estat hausman`, arbitrary-model
comparison, unbalanced auxiliary workflow or bootstrap is installed.

Reproduce in a fresh directory containing prepared MOM.csv (root/work as above):

```sh
"$root/target/debug/tabdat-explore-rs" --json -f "$root/examples/mma21p1panel/robust_hausman.td" > robust_hausman.jsonl
Rscript "$root/examples/mma21p1panel/robust_hausman_reference.R" MOM.csv hausman_reference
python3 "$root/examples/mma21p1panel/check_robust_hausman_reference.py" . hausman_reference "$work/MOM.dat"
# Separate selected printed-fact audit; never round native float64 references:
Rscript "$root/examples/mma21p1panel/robust_hausman_reference.R" MOM.csv hausman_float32 float32
```

R4.6.1/plm2.6.7/sandwich3.1.1 and independent grouped-score algebra audit
**39 coefficient/covariance/inference/fit quantities and95,760 exported cells /
all5,320 rows**, including complete raw/source/mean/within/quasi/prediction data.
Tolerances remain absolute1e-9/nonzero-tail relative1e-8 with exact identities.
Text/JSON exports are byte-identical. Separate float32 ingestion reproduces8
selected printed coefficient/SE/H/theta facts at half a printed unit; this does
not claim every Stata intermediate storage operation or printed column.

The committed24-row independent R fixture (plus4 excluded-unit raw rows) covers
interleaving, exact joint-case means and full inference/export. CLI checks also
cover empty/bad/duplicate keys, missing-case imbalance, within/between rank,
extreme theta failure, source ordering and refused-overwrite byte preservation.
Only small synthetic fixtures are bundled; no production R/Python dependency.
Earlier successful script effects are not rolled back after a later error.

### Seeded Between IID pairs bootstrap

The separate [first-program B500 Between workflow](between_bootstrap_b500.md)
now validates500 native pairs refits via18 independent R summary fields and all
532 person mean/design/prediction records, without replacing the manual B200
workflow below. Exports have distinct names and historical Stata draw parity
remains unclaimed.

[`between_bootstrap.td`](between_bootstrap.td) implements the Between-bootstrap
analysis of the March2005 manual program on all5,320 MOM observations/532 people.
First select joint-finite lnhr/lnwg cases, compute person means (ordered by year)
and order the532 means by person. Resample these independent mean-response/design
records, not individual person-years, B200 with explicit native seed10001.
Unweighted OLS supplies the original intercept and wage slope.

`bootstrap mean_lnhr mean_lnwg, reps(200) seed(10001)` reports point estimates,
replicate means/bias, B-1 SE/full covariance and fixed95% percentile intervals
with R-type7 interpolation. It is read-only: the existing OLS fit remains usable
for prediction/export. Every replicate must identify all coefficients; any rank
or numerical failure aborts with its index, with no dropped/redrawn samples.
There are no analytic normal/t p-values, BCa/basic/studentized intervals or
finite-sample/nominal-coverage guarantee. Finite B has Monte Carlo error.

The local xoshiro256++/SplitMix64 stream restarts on every explicit unsigned64-bit
seed, using the versioned u64 rejection mapping documented in `help bootstrap`.
The seed is decimal text in CLI-v1 JSON, preserving all64 bits in JavaScript.
The canonical backend preserves insertion order for the plain projection used
by the sampler; reproducibility requires the same physical sample order/design.
Script context-only seed directives do not initialize this command. This does
not introduce generic command prefixes, raw panel/cluster/residual/parametric
resampling, weights or survey inference. The author's Between block did not
specify this native stream: no equality to its particular random draw or printed
bootstrap SE is claimed. IID person-mean resampling is not a FE/RE panel bootstrap.

Reproduce in a fresh directory containing prepared MOM.csv:

```sh
"$root/target/debug/tabdat-explore-rs" --json -f "$root/examples/mma21p1panel/between_bootstrap.td" > between_bootstrap.jsonl
Rscript "$root/examples/mma21p1panel/between_bootstrap_reference.R" "$work/MOM.dat" between_bootstrap_reference
python3 "$root/examples/mma21p1panel/check_between_bootstrap_reference.py" . between_bootstrap_reference "$work/MOM.dat"
```

Independent Python unsigned-integer reference draws and R4.6.1 lm/cov/quantile
validate18 bootstrap quantities and4,256 person-mean/design/prediction cells,
with all5,320 loaded raw rows pinned to the original source. Native bootstrap
SEs are0.0623527028813 (intercept) and0.0231855272708 (wage slope). Absolute1e-9
numerical tolerances and exact raw identity are retained; text/JSON exports are
byte-identical. Synthetic fixtures validate1,440 exact indices and76 R quantities
for two-slope/no-intercept/shifted designs, plus repeatability, exact64-bit seeds,
joint missingness/sample mapping, original/replicate failure and unchanged
labels/data/model/named reports. The actual script runs on a small inspectable
interleaved-person fixture and refuses existing exports. Native RNG support adds
only rand_xoshiro0.7.0/rand_core0.9.5, with no production R/Python/native dependency.
Current bounds are B2..5000 and N*B*K²<=100,000,000 (K includes the intercept).

### Whole-unit pairs bootstrap of within-transformed OLS

[`within_bootstrap.td`](within_bootstrap.td) implements March2005
mma21p2panmanual.do block4 (§21.3 pp709–714/Table21.2): form joint-finite
lnhr/lnwg within-person deviations, fit ordinary transformed OLS with intercept,
then resample532 whole people with replacement per replication, B500/explicit
native seed10001. All5,320 original MOM rows are retained. Original within-person
row order and repeated whole-unit blocks are preserved. The original transformed
OLS fit remains usable for prediction/export; this is a read-only report.

`bootstrap within_lnhr within_lnwg, cluster(id) reps(500) seed(10001)` reports
B-1 covariance/SE, replicate means/bias and type7 percentile95 intervals. The wage
slope bootstrap SE is0.0849753799988. The centered intercept is numerical zero;
its tiny floating-point variability is not FE nuisance-intercept inference.
For the distinct normalized **level** intercept, use the [FE refitting composition](fe_level_bootstrap.md);
it recomputes sample means/normalization per draw and retains original native FE
state, rather than reinterpreting this centered auxiliary intercept.
These fixed input transformations match the manual program; there is no automatic
FE/RE refit, RE variance-component re-estimation, residual/wild bootstrap or
few-cluster/nominal-coverage guarantee. No equality to the historical Stata draw
stream or printed bootstrap SE is claimed.

Reproduce in a fresh directory containing prepared MOM.csv:

```sh
"$root/target/debug/tabdat-explore-rs" --json -f "$root/examples/mma21p1panel/within_bootstrap.td" > within_bootstrap.jsonl
Rscript "$root/examples/mma21p1panel/within_bootstrap_reference.R" "$work/MOM.dat" within_bootstrap_reference
python3 "$root/examples/mma21p1panel/check_within_bootstrap_reference.py" . within_bootstrap_reference "$work/MOM.dat"
```

Independent Python group draws and R4.6.1 lm/cov/type7 validate18 quantities and
47,880 identity/design/prediction cells; all loaded raw rows are pinned separately.
Text/JSON exports are byte-identical. Absolute1e-9 numerical tolerances are retained;
the mathematically zero centered intercept is checked as numerical zero, not
relative SE accuracy. Synthetic balanced/unbalanced/no-intercept/shifted cases
check640 exact group indices and285 R numerical/size quantities. Runtime tests
cover joint exclusions, first-seen order, exact decimal/wide keys, signed zero,
nonfinite floating keys, variable draw sizes and unchanged models/data/reports.
The actual script also runs on an interleaved-person fixture and refuses existing
exports. Any failed replication aborts without redraw/drop. Work is bounded by
G*largest_cluster_size*B*K²<=100,000,000; IID stream/API behavior is preserved.

### Fixed-transform RE-GLS whole-person bootstrap

For per-draw component/theta refits and population-scale intercept uncertainty,
use the separate [component-refitting workflow](random_effects_gls_refit_bootstrap.md).
The two workflows answer different resampling targets and are not interchangeable.

[`random_effects_gls_bootstrap.td`](random_effects_gls_bootstrap.td) implements
March2005 mma21p2panmanual.do block5 on all5,320 MOM rows/532 people. Guard raw
person/year/source keys and balanced joint-finite lnhr/lnwg cases (T>=2,G>2).
Estimate balanced Swamy–Arora theta once using within N-G-1 and Between G-2
variance denominators, with negative unit variance truncated at zero. Require
identified within/between wage designs, positive finite within variance and
finite theta in[0,1). Compute ordered means/quasi response/design, fit ordinary
transformed OLS with intercept, then resample532 whole people with replacement,
B500/explicit native seed10001. The retained transformed fit supplies predictions.

The transformed intercept is **(1-theta) times the population RE intercept**.
Theta stays fixed across draws, matching this manual program. The bootstrap wage
slope SE is0.0512913829732 and transformed-intercept SE is0.0568585013273.
This is conditional fixed-transform inference; it does not re-estimate RE variance
components or provide unconditional native RE-GLS uncertainty. No equality to
historical Stata draws/printed SEs, few-cluster accuracy or nominal coverage is
claimed. The report uses B-1 covariance and type7 percentile95 intervals, without
analytic p-values; every replicate must succeed without redraw/discard.

Reproduce in a fresh directory containing prepared MOM.csv:

```sh
"$root/target/debug/tabdat-explore-rs" --json -f "$root/examples/mma21p1panel/random_effects_gls_bootstrap.td" > regls_bootstrap.jsonl
Rscript "$root/examples/mma21p1panel/random_effects_gls_bootstrap_reference.R" "$work/MOM.dat" regls_bootstrap_reference
python3 "$root/examples/mma21p1panel/check_random_effects_gls_bootstrap_reference.py" . regls_bootstrap_reference "$work/MOM.dat"
```

R4.6.1/plm independently estimates theta, checks the original population/quasi
intercept scaling and slope, then uses independent Python group draws and R
lm/cov/type7 summaries. Full-source evidence:19 quantities (18 bootstrap plus
theta),95,760 identity/design/prediction cells, all5,320 loaded raw rows pinned;
text/JSON CSVs are byte-identical. Scalar/cell absolute tolerances are1e-9 and
theta is checked at1e-12. The inspectable shared panel fixture adds18 quantities
and432 cells across24 retained interleaved rows, plus four excluded raw rows.
Duplicate/bad/empty keys, imbalanced joint cases, degenerate within/between designs,
extreme theta failure and existing exports are tested. Only scripts, development
references/tests and status docs change; no production Rust/API/dependency change.

## Unbalanced RE-GLS sensitivity workflow

`random_effects_gls_unbalanced.td` fits Table21.2's log-hours on log-wage
random-intercept specification on the deterministic MOM sensitivity cohort. It
removes years1980/1985 for IDs divisible by3 and years1981–1983 for IDs divisible
by7 from the original ordered source rows. The cohort retains4,738 rows/532
people with unit counts5–10. This extends the balanced book analysis; it is not
an author result or a new published Table21.2 row.

Balanced Swamy–Arora components and strict balanced APIs remain unchanged.
Unbalanced components use a T_i-weighted between regression and trace correction
`(sum_i T_i ebar_i² - (G-p-1) sigma_e²) /
(N-tr((Z'WZ)^-1 Z'W²Z))`, with W=diag(T_i) and Z containing the intercept and
unit means. Quasi-demeaning uses one theta_i per unit and transforms
the intercept by1-theta_i. The final classical GLS covariance uses transformed
RSS/(N-K), K=p+1, not the preliminary within variance. Negative raw unit variance
is clipped at zero and retained diagnostically; singleton units are allowed when
within/between rank and residual degrees of freedom suffice. The result is
`UnbalancedRandomEffectsGlsResult` with retained count/theta ranges and null common
T/theta.

`cluster(id)` and the RE-specific `robust` alias use grouped quasi-demeaned scores
and multiplier G/(G-1)*(N-1)/(N-K). Coefficients and components are unchanged;
coefficient inference is asymptotic normal and slope Wald inference is
chi-square, not few-cluster t/F. Independent clusters and exogenous unit effects
remain assumptions. This GLS slice adds no variance-component uncertainty or ML
covariance. Time-invariant predictors, variance-component restrictions and
automatic FE/RE bootstrap remain unsupported.

R4.6.1/plm2.6.7 and explicit original-source equations validate **9,515 scalar
references** on the 4,738-row/532-person cohort. The native workflow checks all
retained source identities, inputs and population predictions/residuals in
**71,070 cells**. Classical and clustered covariance/inference, transformed fits,
unit-specific theta and weighted trace components are compared; explicit
`cluster(id)` and `robust` JSON results are identical. The original source hash
is pinned, and text/JSON data exports match byte-for-byte. Three synthetic
unequal/interleaved/boundary designs add **321 R/plm/matrix comparisons**.
Runtime tests cover joint-case counts, retained state, current-row prediction,
alias equality, target collisions and failed-refit data preservation. Tolerances
remain absolute1e-9/nonzero-tail relative1e-8; no author data or program is
bundled.

Reproduce from fresh directories containing prepared `MOM.csv`:

```sh
mkdir re_gls_json re_gls_text re_gls_reference
cp MOM.csv re_gls_json/MOM.csv
cp MOM.csv re_gls_text/MOM.csv
(cd re_gls_json && "$root/target/debug/tabdat-explore-rs" --json -f "$root/examples/mma21p1panel/random_effects_gls_unbalanced.td" > random_effects_gls_unbalanced.jsonl)
(cd re_gls_text && "$root/target/debug/tabdat-explore-rs" --text -f "$root/examples/mma21p1panel/random_effects_gls_unbalanced.td" > random_effects_gls_unbalanced.txt)
Rscript "$root/crates/tabdat-stats/tests/fixtures/random_effects_gls_unbalanced_reference.R" re_gls_reference/reference.csv re_gls_reference/inputs.csv "$work/MOM.dat"
python3 "$root/examples/mma21p1panel/check_random_effects_gls_unbalanced_reference.py" re_gls_json re_gls_text re_gls_reference "$work/MOM.dat"
```

This sensitivity estimate does not replace the published balanced estimate.
Original printed-Stata8 uncertainty differences, ML profile limitations
and broader panel-diagnostic gaps remain as described above.


## Interior Gaussian ML unit-score inference

[`random_effects_ml_cluster.td`](random_effects_ml_cluster.td) extends the existing
Table21.2 mean design, lnhr~1+lnwg on all5,320 MOM records/532 people/T10. It fits
`xtreg lnhr lnwg, mle id(id) time(year) cluster(id)`, reports full joint unit-score
inference, predicts population means/residuals and exports the original fields
and source index. `robust` is an exact alias for unit clustering. The unclustered
point fit, sample, components, theta and predictions are unchanged. This does
not reproduce an additional printed uncertainty column or resolve the documented
old Stata8 model-based SE difference.

The sandwich uses the full inverse joint observed information and marginal
Gaussian likelihood scores per person, with G/(G-1), no N-K multiplier. It is not
conditional GLS or beta-only bread. Balanced coordinates are beta/log(sigma_e²)/
log(sigma_e²+T*sigma_u²); unequal retained counts use beta/log(sigma_e²)/
log(sigma_u²). Normal coefficient/95% inference and selected full-covariance
log-variance delta/log-Wald intervals are supplied. Slope Wald uses asymptotic
chi-square(p); rank-limited restrictions are unavailable without dropping slopes
or discarding positive marginal uncertainty.

This follows the independent-unit sandwich construction for the marginal working
likelihood ([Stata methods](https://www.stata.com/manuals/xtxtreg.pdf)), with an
explicit native correction rather than a claim of every software default. Units
must be independent, and many-group asymptotics and conditional mean/exogeneity
assumptions remain necessary. Within-person heteroskedasticity/dependence is
allowed; a correct Gaussian law and causal identification do not follow. Under
misspecification the variance-component intervals concern working covariance
parameters, not automatically true latent/idiosyncratic variances. Small synthetic
G validates arithmetic, not nominal coverage. There is no few-cluster guarantee.

Raw likelihoods and the slope LR remain descriptive. Both ordinary slope LR and
the model-based unit-variance mixture p-values are withheld with explicit reasons.
A restricted-null boundary is allowed, but a full-model zero-unit-variance
sandwich request fails explicitly, clearing the prior fit and preserving data.
Non-unit clusters, survey/multiway inference, time-invariant regressors,
variance-component restrictions and automatic resampling remain unsupported.

### Reproduce

After preparing/checking MOM.csv/MOM.dat as above, use separate fresh native run
directories because exports publish without replacing existing files:

```sh
mkdir ml_cluster_json ml_cluster_text
cp MOM.csv ml_cluster_json/MOM.csv
cp MOM.csv ml_cluster_text/MOM.csv
(cd ml_cluster_json && "$root/target/debug/tabdat-explore-rs" --json -f "$root/examples/mma21p1panel/random_effects_ml_cluster.td" > random_effects_ml_cluster.jsonl)
(cd ml_cluster_text && "$root/target/debug/tabdat-explore-rs" --text -f "$root/examples/mma21p1panel/random_effects_ml_cluster.td")
Rscript "$root/crates/tabdat-stats/tests/fixtures/random_effects_ml_cluster_reference.R" ml_cluster_reference "$work/MOM.dat"
python3 "$root/examples/mma21p1panel/check_random_effects_ml_cluster_reference.py" ml_cluster_json ml_cluster_reference "$work/MOM.dat"
cmp ml_cluster_json/panel_re_ml_cluster_predictions.csv ml_cluster_text/panel_re_ml_cluster_predictions.csv
```

R4.6.1/nlme3.1.169 independently checks the stationary point fit, dense per-unit
scores (finite differences), full observed bread (numerical Hessian), selected
joint/coefficient covariance, SE/z/tails/intervals, variance-component transforms,
likelihoods and slope Wald. The original source hash remains the documented
`2fe194d...` pin. The audit validates **53 scalar quantities and58,520 exported
cells**, every original value/ID and all5,320 source/prediction records. Text and
JSON prediction exports are byte-identical. Four synthetic designs validate292
quantities across balanced, unequal/singleton, shifted/interleaved and restricted-
null-boundary cases. Tolerances are1e-8*max(1,abs(reference)) for ordinary scalars
and1e-7 relative (1e-300 floor) for tails; no unexplained discrepancy is hidden by
widening tolerances. Richardson Hessian checks retain their2e-6 numerical-derivative
bound, avoiding tiny-step cancellation in the small-residual-variance design.
Boundary/input rejection, retained sample/order, current-data predictions,
rank-limited Wald availability, aliases, script stopping and unchanged data on
failed refits are covered. Development R/Python are not production dependencies.
