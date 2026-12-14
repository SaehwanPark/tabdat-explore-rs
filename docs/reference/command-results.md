# Command and CLI-v1 result contracts

This reference preserves the detailed supported command, sample, state and JSON
contracts formerly in the root README. Source/tests remain authoritative. Paths to
source and fixtures below are relative to the repository root; use in-session
`help <command>` for syntax. This is not full-command JSON or parser-catalog support.

- [Session status](#session-status)
- [Named fit reports and comparison](#named-fit-reports-and-comparison)
- [Gaussian GEE result contracts](#gaussian-gee-result-contracts)
- [Summaries and percentiles](#summaries-and-percentiles)
- [Frequencies and conditional cohorts](#frequencies-and-conditional-cohorts)
- [Cox baseline predictions](#cox-baseline-predictions)
- [Linear index uncertainty](#linear-index-uncertainty)
- [Selected-cohort regression](#selected-cohort-regression)
- [One-way categorical factor design](#one-way-categorical-factor-design)
- [Multinomial logit and continuous marginal effects](#multinomial-logit-and-continuous-marginal-effects)
- [Binary logit/probit and continuous marginal effects](#binary-logitprobit-and-continuous-marginal-effects)
- [Expressions and recoding](#expressions-and-recoding)
- [Grouped collapse](#grouped-collapse)
- [Assertions and fingerprints](#assertions-and-fingerprints)
- [Labels and category coding](#labels-and-category-coding)
- [SQL and named relations](#sql-and-named-relations)
- [Joins and appends](#joins-and-appends)
- [Key integrity](#key-integrity)
- [Conditional summaries](#conditional-summaries)
- [Conditional selection](#conditional-selection)
- [Reshape](#reshape)
- [Grouped counts and means](#grouped-counts-and-means)
- [Rename and column projection](#rename-and-column-projection)
- [Sorting](#sorting)
- [Persistence](#persistence)
- [Standalone SVG lines](#standalone-svg-lines)
- [SVG scatter artifacts](#svg-scatter-artifacts)
- [VIF](#vif)
- [Linear inference fields and conventions](#linear-inference-fields-and-conventions)
- [Script exit categories](#script-exit-categories)
- [Mean comparisons](#mean-comparisons)
- [Missingness and finite samples](#missingness-and-finite-samples)
- [Column profiles](#column-profiles)

Use `--json -c "use data.csv" -c "summarize"` (or `--json -f analysis.td`)
for versioned line-delimited envelopes. CLI-v1 JSON is an explicit, tested
subset of executable commands and options. The workflow families and
model-specific boundaries documented below describe that subset without trying
to maintain an exhaustive command list; source admission and integration tests
are authoritative. Parser acceptance, command discovery, packaged help topics
and text rendering do not imply JSON execution support. Nested scripts stream
supported leaf results. A command rejected before execution emits
`JsonResultUnsupported`.
Existing result shapes remain unchanged. `describe` uses `schema_version: 1`,
`result_type: "DescribeResult"` and `data.dataset`, reusing the load/prediction
metadata shape: source `path`, integer `row_count`, ordered `columns` with names
and native type strings, `execution_mode` and `lazy_engine`. It reports the
current schema (including generated prediction columns) without rescanning or
changing data/model state. The source path remains the load source, not a new
output destination. `label_metadata` and `panel_metadata` remain the existing
`null` placeholders, not a full session-label/panel snapshot.

## Session status

`status` reports current dataset/named-table metadata separately from the retained
linear fit's names, intercept convention and original sample counts. It is read-only,
works before loading without initializing DuckDB, and never clones model arrays.
CLI-v1 adds `StatusResult` with `data_initialized`, nullable `dataset`, nullable
`active_table_name`, sorted `named_tables`, nullable `estimation_family` and nullable
`linear_model`. The family is the retained cache's snake-case state tag. It may
cover more estimator families than the bounded examples below and is not a claim
of current-data prediction eligibility or JSON execution support. `linear_model` remains OLS/2SLS-only and is
null after other families, including FE; its existing fields are unchanged.
Within-FE sample/DF/normalization metadata is in the preceding `FixedEffectsResult`. Status is not an automatic refit/stale flag and
does not invent covariance, operation or materialization tracking. See `help status`.

## Stratified survey designs

`svyset psu [pweight=weight], strata(group)` declares a table's one-stage
design. The brackets around `pweight=weight` are literal. Omitting the comma
and `strata(group)` gives a single stratum. `svyset` inspects the declaration
and `svyset, clear` removes it. Read/control result `SvysetResult` contains
`design` (PSU, weight and optional stratum column names) and `summary`.
Both are null when undeclared. Summary fields include `observation_count`,
`population_size` (sum of weights), `strata`, `psus`, `design_df` and the
minimum and maximum PSU counts per stratum.

`status` reports `dataset.survey_metadata` only while declared. The names
belong to the current unnamed table or a specific registered table. A new
load or materialized relation starts undeclared. Renaming follows the column,
removing a design column clears the declaration, and reopening a named table
restores its settings. Weight edits are revalidated on use. A failed declaration
leaves the existing one in place. Declarations stay in memory and require
explicit setup on DTA input. Each row must have finite positive numeric weight
and observed, nonempty identifiers. PSU identity is nested inside stratum.
Each sampled stratum must retain at least two PSUs.

`svy: mean variables` and `svy: total variables` read the current design and
return `SvyResult` without installing or clearing a model. The optional form
`svy, subpop(indicator): mean variables` or its `total` counterpart requires a
complete numeric 0/1 indicator. Nonmembers remain with zero contribution.
Members with a missing or nonfinite analysis variable drop listwise.
The post-exclusion design is checked again.

- `design`, `statistic`, `variables` and `subpopulation` identify the analysis.
  `sample` holds the zero-based retained indices and original weights.
  `summary` describes those retained rows. `domain_indices` is null without
  a subpopulation and otherwise lists contributing original indices.
  `domain_count`, `domain_size` and `domain_psus` count contributing rows,
  their weight sum and represented PSUs.
- `estimates`, `standard_errors`, `lower`, `upper` and both axes of
  `covariance_matrix` follow variable order. A total uses the original
  weight scale. A mean divides by `domain_size`. The variance is
  `taylor_linearized_with_replacement`. Sum influences within PSU and center
  within each stratum, using m/(m−1) for m PSUs. `ci_level=95` and
  `ci_distribution=student_t` use PSUs minus strata. Limits are unclipped.
- The cap is 250,000 current rows, 32 distinct numeric variables and 2,000,000
  analysis cells. Empty domains and unrepresentable arithmetic fail explicitly.
  No finite population correction, multistage sampling, replicate weights or
  singleton adjustment. See the [NHANES II audit](../../examples/nhanes-survey/README.md).

### Survey linear regression

`svy [, subpop(indicator)]: regress outcome predictor [predictors]` uses
the declaration, domain, missing-data and size rules above. The command
name is `svy` and its serialized kind is `svy_regress`. The outcome and
one to 31 numeric predictors must be distinct. The model adds a constant.
The design must have full column rank with more complete members than
parameters. A failed fit clears earlier estimates. Successful fits keep
their original sample and covariance through later declaration changes.

- `SurveyRegressionResult` carries `outcome`, `predictors`, `design`,
  `subpopulation`, `sample`, `summary`, `domain_indices`, `domain_count`,
  `domain_size` and `domain_psus`. Parameter order is `intercept` followed
  by the supplied predictors. The constant also accepts `_cons` in hypotheses.
- `parameter_names`, `coefficients`, `lower`, `upper` and both axes of
  `covariance_matrix` share this order. The weighted, centered `r_squared`
  is null for a constant response. Coefficients report t inference using
  `summary.design_df`. Zero SE gives null statistic and p-value.
- The design supplies the joint Taylor covariance and d = PSUs minus
  strata. `LincomResult` carries `design_df` and `df_residual` equal to d.
  `TestResult` for q restrictions reports adjusted Wald F, (d−q+1)W/(qd),
  `is_chi2=false`, `df=q`, `df_residual=d−q+1` and `design_df=d`. Singular
  restrictions and q greater than d fail. Only survey fits emit `design_df`
  on these two results.
- `predict newvar, xb`, `stdp` (or `xb se`) and `xb interval [level(95)]`
  use the retained covariance and current predictors on every row. The
  latter adds `_lower` and `_upper` pointwise t limits for the fitted mean.
  Missing predictors give nulls together. Survey keys, domain indicator and
  outcome are unnecessary unless used as predictors. Prediction work is
  limited to 100 million rows times squared parameter count. See the
  [NHANES II regression](../../examples/nhanes-survey/regression.md).

### Survey binary regression

`svy [, subpop(indicator)]: logit|logistic|probit outcome predictor [predictors]`
uses the same one-stage declaration, complete-case and predictor rules
as survey linear regression. Serialized kind `svy_glm` carries `model`
and a regression `command`. Use backticks for names like `if` and `in`.
The domain indicator must be exactly 0 or 1 on every row. The complete
domain outcomes must be exactly binary with both classes represented.
This includes exact decimal validation before conversion to double.

- `SurveyBinaryResult` keeps the survey design, indices, sample and
  coefficient fields described above. `estimator` is `logit`, `logistic`
  or `probit`, `information` is `expected_fisher`, `r_squared` is null,
  `parameter_scale` is `linear_index` and `reported_scale` is
  `linear_index` except for `odds_ratio` after `logistic`.
- `glm` contains `model`, accepted updates `iterations`, weighted
  `mean_log_score`, and `max_score` (maximum absolute mean score after
  predictor centering and scaling). `slope_test` reports `chi2_statistic`
  (the Wald quadratic), adjusted `f_statistic`, `df_num`, `df_denom` and
  `p_value`. If design df or covariance rank is insufficient it is null.
  The fit uses up to 60 Fisher updates and 400 million cumulative QR
  work units (member rows times squared parameter count per solve).
  Separation, invalid working weights or failed convergence reject the fit.
- Only `logistic` adds `glm.odds_ratios` in parameter order. Each entry
  contains `name`, `value`, delta-method `standard_error`, `lower` and
  `upper`. The constant represents baseline odds. Limits exponentiate
  coefficient t bounds. Unrepresentable odds fail with guidance to use
  `logit`. Hypotheses and the covariance use the linear index throughout.
- `predict` defaults to `xb` and accepts the index uncertainty options
  above. `pr` transforms the current index to a probability. `pr se`
  multiplies the index SE by the inverse link derivative. `pr interval`
  transforms the design t endpoints separately, using `level(95)` by
  default. All measure coefficient uncertainty at fixed covariates.
  See the [NHANES II comparison](../../examples/nhanes-survey/binary.md).

### Survey Poisson regression

`svy [, subpop(indicator)]: poisson outcome predictor [predictors]` adds
`model=poisson` to `svy_glm`. Use the same design, listwise rule, sample
limits, predictor requirements and QR work bound as survey binary regression.
Complete members require exact integers from 0 through 100,000, including
decimal values, and at least one positive outcome. Zero-only groups that
produce separation, rank loss or failure to converge reject the fit.
No offset, exposure, factor terms or additional covariance options apply.

- `SurveyCountResult` uses the same sample and parameter layout as
  `SurveyBinaryResult`, `estimator=poisson`, `information=expected_fisher`,
  both scales `linear_index` and no odds ratios. `r_squared` is null.
  `glm.mean_log_score` uses Poisson probabilities, `glm.count.mean_deviance`
  and `glm.count.mean_squared_pearson` are weighted means over the domain.
  These are descriptive and supply no scale multiplier or reference test.
- `lincom` and `test` operate on coefficients of the log mean and use the
  design df. Constant positive outcomes with full rank give the exact
  log intercept, zero slopes, zero covariance and unavailable t ratios.
- `predict` defaults to `xb` and accepts `stdp`, `xb se` and `xb interval`.
  `mu` (`fitted_count_mean`) gives the conditional mean at current X.
  `mu se` (`fitted_count_mean_standard_error`) gives the mean times
  the index SE. `mu interval [level(95)]` appends the mean and exponentiated
  index t limits together. Incomplete X gives nulls, while unrepresentable
  limits, estimates or SEs fail before publishing any columns.
- `n` remains `mean_count` and gives a point mean after survey Poisson.
  The discrete future-count option `n interval` belongs to ordinary
  Poisson and NB2. It is unavailable after survey Poisson.
  See the [rural domain replay](../../examples/nhanes-survey/poisson.md).

## Seemingly unrelated regression

`sureg (outcome predictors) (outcome predictors) [...] [, isure corr]` estimates
two to eight linear equations with automatic intercepts and at least one
numeric predictor each. Each outcome must be distinct. Predictors may be
shared across equations. Identifiers with spaces use backticks. Duplicate
terms and ambiguous parameter names fail. The limits are 100,000 current
rows, 32 coefficients total, and 2,000,000 input rows × equations ×
coefficients. Use independent rows and common, positive-definite within-row
error covariance. The system assumes exogenous regressors. It supports
one-step feasible GLS by default and iterated GLS with `isure`. Both
require unweighted data with no instruments.

`SuregResult` in CLI JSON v1 reports the following fields.

- `sample` records the common complete finite cases in current order as
  zero-based `retained_indices`, the total and the count dropped.
  `observation_count` and `covariance_divisor` are the number N of
  retained rows. `estimator` is `one_step_feasible_gls` by default
  or `iterated_feasible_gls` when requested.
- `residual_source` is `initial_ols`. `residual_covariance` is the first
  OLS residual cross-product matrix divided by N. `residual_correlation`
  uses the same residuals. For m equations, `independence_chi2` sums
  N times squared correlations over all unordered pairs, `independence_df`
  is m(m−1)/2 and `independence_p_value` is the upper tail. `corr` requests
  terminal display of these correlations and the Breusch–Pagan test.
- `equations` follows the supplied order. Each entry gives `outcome`,
  `predictors`, zero-based `parameter_start`, `rmse` using divisor N,
  centered descriptive `r_squared` (possibly negative) for the final GLS
  residuals, and the joint slope Wald `chi2`, `df` and `p_value`.
- `parameter_names` lists the intercept then slopes within each equation
  as `outcome__intercept` and `outcome__predictor`. `coefficients` gives
  name, estimate (`value`), standard error, z statistic and two-sided
  p-value. `lower` and `upper` align with this order. `ci_distribution`
  is `standard_normal` and `ci_level` is 95. `covariance_matrix` contains
  the full model-based covariance including cross-equation blocks.
- Only `isure` adds `iteration`. Its `residual_covariance` and
  `residual_correlation` describe the final fit. The top-level residual
  fields and independence test still describe initial OLS. The new object
  also contains `initial_log_likelihood` and `log_likelihood` for the
  Gaussian profile, `iterations` (accepted covariance updates),
  `max_relative_step`, `max_covariance_change` and `tolerance` (10⁻¹³).
  The last checking solve uses the final covariance to verify the scaled
  coefficient step. The covariance check measures the last relative
  changes of residual RMS and absolute correlation changes. See
  [the convergence rules](../../examples/mma13p2bayesgibbs/sureg/iterated.md).
  A material likelihood decrease, 100 updates without convergence or work
  beyond 500 million complete rows × equations × squared parameter count
  × GLS solves fails the fit. The final checking solve counts toward work.

`lincom` uses joint normal inference. `test` uses joint chi-square
inference. Both accept terms from different equations and return null
residual df. No named-model storage or automatic effect estimates apply.

`predict` defaults to the first equation. `equation(outcome)` chooses
a specific equation by name. `xb`, `stdp` (alias `xb se`), `xb interval`
with optional `level()` and `residuals` use only that equation's current
predictors and, for residuals, its current outcome. Intervals are pointwise
normal confidence limits for the fitted mean. Missing or nonfinite inputs
produce nulls for that row. The prediction limit is 100,000,000 current
rows × squared equation width including the intercept.

Too few common rows, rank loss or singular residual covariance fail the
fit and clear the previous estimate. An invalid equation, target collision
or prediction failure preserves data and the retained model. See the
[paired and car examples](../../examples/mma13p2bayesgibbs/sureg/README.md).

## Three-stage least squares

`reg3 (outcome predictors) (outcome predictors) [...] [, endog(variables) exog(instruments) ireg3]`
uses a single complete sample and an intercept in every equation. Declare
each numeric outcome once. Outcomes are automatically endogenous. `endog()`
adds distinct endogenous structural predictors. All other predictors
are common instruments, followed by any variables in `exog()` outside the
equations. Every first stage includes a constant. At least one structural
predictor must be endogenous. Each equation must exclude enough instruments
and both the structural and projected designs must have full column rank.

`Reg3Result` carries the following fields.

- `estimator` is `three_stage_least_squares` or
  `iterated_three_stage_least_squares`. `sample` records the common zero-based
  indices, including the effect of missing or nonfinite extra instruments.
  `observation_count` and `covariance_divisor` give the retained N.
- `endogenous` lists equation outcomes then additional endogenous regressors.
  `instruments` lists exogenous predictors in order of first occurrence
  followed by extra instruments. The implicit intercept is omitted.
  `first_stage` has one `outcome` and `diagnostics` array per equation. The
  array is empty for a purely exogenous equation. Each diagnostic names
  the `endogenous` regressor and `excluded_instruments`. It reports
  `observation_count`, `partial_r_squared`, `shea_partial_r_squared`,
  `f_statistic`, `numerator_df`, `denominator_df` and `p_value`. The classical
  F test uses the number of excluded instruments and N minus full instrument
  width. An exact projection has null F and p. `weak_iv_robust` is false.
- `two_stage_coefficients` are the separate 2SLS estimates in joint term
  order. `initial_residual_covariance` uses their structural residuals.
  `residual_covariance` and `residual_correlation` give the weights' error
  matrix and its correlations. `residual_source` is `two_stage_structural`
  or `iterated_structural`. Use observed predictors in the residuals and
  projected predictors in the GLS design.
- `equations`, `parameter_names`, `coefficients`, `covariance_matrix`,
  `lower` and `upper` follow the SUR order and shapes. The full covariance
  uses the weighted projected design. `ci_distribution` is `standard_normal`
  and `ci_level` is 95. RMSE and descriptive R-squared use final structural
  residuals. `lincom`, `test` and `predict` use the same names, options and
  reference laws as SUR. Conditional predictions need observed structural
  predictors. They do not require excluded instruments.
- Only `ireg3` returns `iteration` with `iterations`, `tolerance`,
  `max_relative_step` and `max_covariance_change`. Keep projections fixed,
  update structural residual covariance and apply the two SUR stationarity
  checks at 1e-12. Use the same 100 updates and work bound. There is no
  Gaussian likelihood or SUR independence test for this IV estimator.

Apply the SUR system and scoring size limits. Allow up to 31 instruments
plus the intercept and require more complete observations than instrument
columns. First-stage work is limited to 100 million input rows times squared
instrument width times endogenous predictor occurrences. A failed fit clears
prior estimates. Invalid predictions preserve the data and model.
[The Klein examples](../../examples/klein-reg3/README.md) cover both
estimators, conventional inference, numerical limits and a rank failure.

## Panel declarations and transforms

`panel id time`, `panel` and `panel clear` return `PanelResult`. Its
`action` is `set`, `report` or `clear`. The nullable `metadata` has
`id_variable` and `time_variable`. Only a report on a declared dataset
supplies `summary` with `observation_count`, `entity_count`, `time_count`,
`min_observations_per_entity`, `max_observations_per_entity`, `is_balanced`
and `common_time_grid`. Equal counts satisfy the first flag. Identical
sets of observed periods satisfy the second. An empty declared dataset
reports zeros and both equalities hold. A shared grid can contain gaps.

Keys must be distinct, complete, finite for numeric columns and unique as
native DuckDB pairs. The declaration is session-local and table-specific.
Named tables recover their keys when reactivated. `status` puts the active
pair in `dataset.panel_metadata`. Ordinary dataset envelopes retain their
null placeholder. Filtering, reordering and adding columns preserve keys.
Renaming a key updates its binding. Removing one clears the declaration.
In-place `replace` or `recode` on a key validates the staged pairs before
publication. New files and SQL results, table replacement, joins, append,
reshape, imputation output and collapse start without a declaration.
Failed declarations and key validation leave data, labels and fits intact.

`xtreg` and `xtabond` can omit both key options after `panel id time`.
Explicit pairs take precedence without changing the declaration. Partial
pairs fail. Each estimator keeps its own sample and type rules. Missing
key sources on bare RE and ML requests fail before a new estimation attempt.
`xtsum` and `xtdes` continue to use explicit keys.

`xtdata varlist, within|between` requires the active declaration and appends
DOUBLE `_within` deviations or repeated `_between` means in requested order.
Each mean omits NULL values independently. An all-NULL group yields NULL.
A missing cell gives a NULL deviation but may have a group mean. No pooled
mean is added. Missing or nonnumeric columns, target collisions and nonfinite
outputs abort the full request. The `TransformResult` contains `message`,
`transform`, `variables` and the resulting `dataset` including its keys.
See the [MOM checks and interpretation](../../examples/mma21p1panel/declared.md).

`xtdata varlist, lag(k)` / `lead(k)` / `diff(k)` appends `_lagk`, `_leadk`
or `_diffk` in input order. The CLI-v1 `TransformResult` uses the same fields
with `transform` set to `lag`, `lead` or `diff`. For these forms only,
`periods` is the positive integer distance (up to 4294967295) and `targets`
lists the appended names. The key is the active unit and exactly t−k or
t+k. Time must be integral numeric data in the signed 64-bit range with
floating magnitudes below 2^24 (FLOAT) or 2^53 (DOUBLE). Absent neighbors
yield NULL. Lags and leads preserve source type. Differences give DOUBLE
current minus lagged value, using both endpoints. Failed validation,
collisions and nonfinite output leave the table and model untouched.
See the [calendar examples](../../examples/mma21p1panel/calendar.md).

## Named fit reports and comparison

`estimates store NAME` snapshots a successful current supported fit into a
session-local report registry covering OLS, WLS, diagonal GLS, 2SLS, two-step IV GMM, logit, probit, lower Gaussian Tobit, joint ML and corrected two-step Heckman, Poisson, NB2,
ordinary or Gaussian explicit-formula NLS, model-based or unit-clustered linear FE/RE, classical or HC1 Between, conditional Poisson FE,
shared-gamma or normal-intercept Poisson RE, and explicitly selected Gaussian
or Poisson GEE inference. `estimates table NAME [NAME ...] [, criteria | into(TABLE)]`
returns the explicitly requested columns in that order; `estimates drop NAME
[NAME ...]` removes reports only. Names are case-sensitive ASCII identifiers of
1–32 bytes. At most 32 stored reports, 64 coefficients per report, 1–8 unique
explicit names per table and a 64-name coefficient union. There is no implicit
all/latest, silent overwrite, wildcard, restore, persistence or formatting option.
For intentional reuse, explicitly drop a name first. Missing/duplicate names and
multi-drop failures validate before any registry mutation. Missing or inconsistent
estimator provenance and ambiguous duplicate coefficient names fail explicitly.

CLI-v1 adds three result types, with the existing envelope version/shapes unchanged:

- `EstimateStoreResult`: `name`, `estimator`, `stored_count`.
- `EstimateDropResult`: requested `names` and remaining `stored_count`.
- `EstimateTableResult`: `parameter_names` (first-seen union) and `models` (ordered
  immutable `EstimateSnapshot` records). Each model contains `name`, `estimator`,
  `outcome`, `predictors`, `include_intercept`, selected `covariance` label,
  nullable `cluster_variable`/`cluster_count`, `covariance_parameter_names`, full
  `covariance_matrix`, and `coefficients` with name/value/SE/statistic/p-value.
  It also contains `observation_count`, nullable binary `event_count`, full
  `sample` (fit-time retained candidate indices, total/dropped counts, weights
  and cluster groups), `reference_distribution`, nullable
  `inference_degrees_of_freedom`, `log_likelihood`/`log_likelihood_convention`,
  linear `r_squared`/`root_mse`/`df_residual`, and binary `mcfadden_r_squared`.
  Inapplicable/undefined/nonfinite optional quantities are null, not zero.
  OLS, WLS, diagonal GLS and 2SLS snapshots add `linear_sums_of_squares`
  with finite `total`, `residual` and `model`. Other models and older
  snapshots may omit the object. Total SS centers the outcome at its
  sample mean with an intercept and uses zero without one. WLS and GLS
  apply the effective weights to both sums and the mean. Model SS is
  total minus residual and can be negative for structural 2SLS.
  Comparisons show these sums, linear root MSE and residual df for
  supported fits, with `NA` for unavailable entries. In clustered fits
  the coefficient reference df can differ from residual df. See the
  [Table 4.5 reproduction](../../examples/mma04p4ivweak/table_4_5.md).
  WLS/diagonal GLS include `linear_specification` with `kind` (`wls` or `gls`)
  and `variable` (the supplied weight or variance scale). `sample.weights` stores
  the effective weights, reciprocals for GLS. 2SLS uses `kind: "2sls"` with
  ordered `exogenous`, `endogenous` and excluded `instruments` arrays.
  `two_step_linear_gmm` uses `kind: "two_step_gmm"` with the same roles and
  `hansen_j` containing the [fixed-weight test](#two-step-linear-iv-gmm) or
  null under exact identification. The saved covariance label is
  `fixed_weight_sandwich_hc0` or `fixed_weight_sandwich_cr0`. The report
  uses `asymptotic_standard_normal`, with null inference and residual df,
  R², root MSE and likelihood. It omits sums of squares. Information
  criteria requests fail. The table gives J, df and p-value only where
  defined. Other estimators omit `linear_specification`. The comparison separates weighted, structural IV and
  ordinary OLS R². Weighted fit measures depend on the weights. Structural
  residuals use observed endogenous regressors. WLS, diagonal GLS and 2SLS
  have null likelihood and convention. See the [source and R checks](../../examples/mma04linear/README.md).
  Gaussian Tobit and both Heckman reports add `limited_outcome`.
  Other families omit this optional field. Normal coefficient inference
  has no residual df. The union limit of 64 counts probit selection terms
  separately from outcome terms even when names match. `parameter_names`
  keeps the first-seen union of the main coefficient rows.
  See [the four original comparisons](../../examples/mma16p1tobit/comparisons.md).

  For `estimator: "tobit"`, `limited_outcome.method` is `tobit`. It carries
  `lower_limit`, `left_censored_count`, `uncensored_count` and the full
  `scale` record with σ, its log, both SEs and the log-Wald bounds.
  The main coefficient vector contains beta only. The joint covariance
  order adds `lnsigma` last. Ambiguous names fail at store. The text
  ratio σ/SE is descriptive with no zero-null test.

  For `estimator: "heckman_two_step"`, `limited_outcome.method` is
  `heckman_two_step`. The common sample and N cover the eligible selection
  equation. The common coefficients and covariance are the augmented
  outcome block through `mills_coefficient` with generated-regressor
  correction. The extra block has `selected_sample`, `selected_count`,
  `unselected_count`, `selection_outcome`, `selection_predictors`,
  `selection_coefficients`, `selection_covariance`,
  `selection_covariance_parameter_names`, `selection_covariance_matrix`,
  `selection_log_likelihood`, `excluded_selection_predictors`, `sigma`
  and `rho`. The two equations share the intercept setting. Joint log
  likelihood and its convention are null. No cross-equation covariance
  or test is supplied.

  For `estimator: "heckman_ml"`, `limited_outcome.method` is `heckman_ml`.
  N and the common sample refer to the selection equation. The common
  coefficients hold the outcome terms. The full joint covariance uses
  `outcome:` and `selection:` prefixes and ends in `lnsigma`, `athrho`.
  These two terms count toward the 64-term union separately. The
  selection block retains its own covariance submatrix and a null
  `selection_log_likelihood`. The extra block also holds
  `ancillary_coefficients`, `sigma`, `rho`, `lambda`, their
  `_standard_error` and `_confidence_interval` fields, plus
  `independent_log_likelihood`, `independence_lr_chi_square` and
  `independence_lr_p_value` for the one-df test of independence.
  The fit allows 66 parameters. Saving requires at most 64.

  `into(TABLE)` also publishes a fresh inactive DuckDB table in the
  current session. Only this variant adds `coefficient_table` (dataset
  metadata, with `source` equal to the target name) to `EstimateTableResult`.
  It requires Data and has read/write effects. Names follow `sql into`
  identifier rules with case-sensitive lookup. Existing names, unknown
  reports, duplicate requests or write errors leave the registry, relation,
  labels and current estimator unchanged. A later `use TABLE` activates
  the result. The report and the saved rows have independent lifetimes.

  The table contains one row per `models[i].coefficients[j]` in that order.
  Absent terms have no row. Missing optional values are SQL NULL.
  The normalized intercept outside the clustered FE coefficient axis,
  secondary Heckman blocks, sample indices, ancillary detail outside the
  main vector and covariance matrices remain in the full report only.

  | SQL type | Columns in the projection |
  | --- | --- |
  | BIGINT | `model_index`, `coefficient_index` (both zero-based), `cluster_count`, `observation_count`, `inference_df`, `residual_df`, `ss_count` |
  | VARCHAR | `model`, `estimator`, `outcome`, `covariance`, `reference_distribution`, `cluster_variable`, `term`, `ss_basis` |
  | DOUBLE | `estimate`, `standard_error`, `statistic`, `p_value`, `r_squared`, `root_mse`, `total_ss`, `residual_ss` |

  `ss_basis` is `linear` for retained equation sums, `within` for unit
  deviations or `between` for equally weighted person means. `ss_count`
  counts the corresponding rows, which can differ from `observation_count`.
  Both columns are NULL when sums are unavailable. Within and Between
  R² and root MSE use the corresponding design. The other rows use the
  top-level report fields and leave pseudo-R² in the full report.
  [Table 21.2](../../examples/mma21p1panel/compact.md) joins two projections
  by model position. Use `criteria` in a separate request.

  `criteria` opts into an ordered `criteria` array in `EstimateTableResult`.
  It is absent for existing table calls. Each element supplies `name`,
  `parameter_count`, `parameter_count_convention`, `aic` and `bic`.
  AIC is 2k − 2 log L and BIC is k log N − 2 log L. Classical OLS uses
  k coefficients, omitting the profiled variance as in the source.
  Model-based binary fits count their Bernoulli coefficients. Tobit
  includes log sigma and joint ML includes both ancillary coordinates.
  Two-step counts both blocks, including the Mills coefficient. It has
  no joint likelihood. Both criteria are null when likelihood is absent.
  Other estimators and robust or clustered fits reject this option.
  The table command has read-only effects. Compare only like likelihoods,
  outcomes and samples. See [RAND Table 16.1](../../examples/mma16p3selection/reports.md).

  NB2 additionally adds an optional `nb2` block with fixed-term offset/exposure identity, selected
  covariance correction, zero/count sum, refitted-dispersion null metadata,
  alpha/SE/interval, McFadden pseudo-R² and the retained boundary-LR object.
  Its `covariance_parameter_names` and full covariance end with `lnalpha`, which
  is also a coefficient row with joint SE but no invented normal-Wald z/p.

- [Linear panel comparisons](../../examples/mma24p1olscluster/household_comparisons.md)
  may have a `linear_panel_statistics` object. Older reports and other
  estimators omit it. These values stay separate from the common OLS
  `r_squared`, `root_mse` and coefficient/covariance axes.
  - `method: "between"` records `fit_count` (G), `total_sum_of_squares`,
    `residual_sum_of_squares`, `r_squared` and `root_mse` on the unit means.
    Snapshot N and `sample` refer to retained source rows. The mean-row
    Gaussian likelihood uses `gaussian_unit_means_ml_variance_rss_over_g`.
  - `method: "within"` records `total_sum_of_squares`, `residual_sum_of_squares`,
    nullable `r_squared` relative to within variation, and `root_mse` using
    N−G−p. Zero within total variation leaves R² undefined.
  - `method: "gaussian_marginal_ml"` records `sigma_u` (unit) and `sigma_e`
    (residual), each with an SD `estimate`, nullable `standard_error` and
    nullable `estimate_se_ratio`. The delta SE uses the retained joint
    observed-information covariance or joint unit sandwich. Unit SD at
    the model-based zero boundary has null SE and ratio. These descriptive
    ratios have no Wald p-values. Clustered ML requires positive fitted
    unit variance and withholds the variance-component LR test.
  - [Unit-clustered linear panels](../../examples/mma21p1panel/clustered_reports.md)
    add `panel.linear_cluster.finite_sample_multiplier`. The fitted entity
    supplies `cluster_variable`, `cluster_count` G and the row-aligned
    `sample.cluster_groups`. Existing model-based reports omit `linear_cluster`.
    `unit_cluster_within_slopes_cr1` stores k slopes, `include_intercept: false`
    and a k by k covariance. `panel.linear_cluster.normalized_fe_intercept`
    holds the separate point without a cluster SE. Inference uses
    `student_t` with G−1 df. The residual df remain N−G−k. For
    `unit_cluster_quasi_gls_cr1`, k includes the intercept. Both multiply
    by G/(G−1) times (N−1)/(N−k). `unit_cluster_joint_ml_scores_observed_bread`
    uses G/(G−1). Both RE estimators report `asymptotic_standard_normal`
    with null inference df and omit the separate FE point.

- [Panel Poisson comparisons](../../examples/mma23p1pannonlin/mixed_poisson.md)
  use the optional `panel_poisson` object with a `method` discriminator.
  `panel` records the group key, fitted group count, null time key and
  intercept convention. The retained positions and group labels are aligned
  in `sample`, including for model-based covariance. Count sum and zero
  count are for the estimation sample. All references are normal z, with
  null degrees of freedom, R² and residual scale.
  - `conditional_fe` has no common intercept. Its likelihood conditions on
    group totals. Details include joint-finite and candidate-group counts,
    excluded zero-total groups and observations, and null conditional
    likelihood.
  - `shared_gamma_re` and `normal_intercept_re` retain zero groups, the
    integrated likelihood, scale estimates and SEs. Mean coefficients are
    followed by `lnalpha` or `lnsigma2` in the joint covariance and table.
    Their z tests are against log variance zero (variance one).
  - After the active `xtpoisson` fit, `lincom` and `test` use the full
    retained covariance. Use the original names, slopes only for FE and
    `_cons`, slopes and `lnalpha` or `lnsigma2` for RE. `LincomResult`
    reports normal z, a two-sided p-value and 95% limits. For a constant
    with zero SE, statistic and p are null and the limits equal the estimate.
    `TestResult` uses `is_chi2=true` and one df per independent restriction.
    Both leave `df_residual` null. Data edits do not change these results.
    Unknown names and singular tests preserve the fit.
    See [six-period patent elasticities](../../examples/mma23p1pannonlin/distributed_lags.md).
  - `exchangeable_gee` stores one of `covariance(working)` and
    `covariance(sandwich)` per name. It retains the correlation and fixed
    scale, with no likelihood. Only the sandwich sets cluster metadata and
    the G/(G−1) correction. The parser keeps its original selector wire tag.

Coefficients and covariance are copied from the selected fit, never refitted or
reinferred. Binary reference is `asymptotic_standard_normal` with null inference
DF. OLS, WLS, diagonal GLS and 2SLS use `student_t` with residual DF or
G−1 under one-way clustering.
`df_residual` is separately retained and must not be substituted for G−1.
Covariance labels match the original fit results: linear nonrobust/robust/cluster,
binary model-based information or N/(N−1)/G/(G−1) sandwich; NB2 uses
`model_based_joint_observed_information`, `robust_joint_score_sandwich_n_over_n_minus_1`
or `cluster_joint_score_sandwich_g_over_g_minus_1`. OLS likelihood convention
is `gaussian_working_model_ml_variance_rss_over_n`, binary is `bernoulli`,
and Poisson/NB2 use `poisson_count_pmf`/`nb2_count_pmf`.
Zero/nonfinite OLS variance has null likelihood/convention. OLS R², binary
McFadden pseudo-R² and NB2's separate `nb2.mcfadden_r_squared` are distinct; no
cross-family or robust LR test is implied. NB2 alpha intervals exponentiate the
log-alpha interval; the boundary LR is one-sided and its p-value is unavailable
for robust/clustered fits.

Terminal output aligns exact coefficient names, displaying coefficient/statistic
rows, model/sample counts and conventions, with six-decimal tab-separated values.
Missing terms are NA, not invented zero coefficients; JSON keeps full precision,
SEs/p-values/covariance/sample provenance. Different outcomes/samples are allowed
and disclosed; equal N is not proof of identical rows. Fit-time sample positions
are not current-data identities, fingerprints or automatic staleness guarantees.
Review sample/group/name metadata before sharing reports.

Store/table/drop do not change active estimation, predictions, AME, data, labels
or row order and require no backend reads/initialization. Reports survive data
reloads/edits, successful/failed refits and active-model invalidation, but do not
restore model caches. Failed refits still clear active estimation under existing
semantics. Domain `ExecutionState.stored_estimates` defaults empty and is omitted
when empty; retained linear state has optional `estimator` and `weight_variable`
provenance. Old states remain readable. Unknown methods and weighted fits with
no weight-variable identity require refitting before storage.
This adds no status staleness flag or saved-dataset registry metadata.

The [native Table14.2 workflow and independent R reference](../../examples/mma14p1binary/README.md)
validate six columns/all 94 comparison quantities and all 630 prediction/sample
records; tests cover alignment, immutable ownership, samples, inference DF,
missing/zero-variance terms, limits, failure atomicity and script/terminal/JSON.
This bounded reporting subset is not full Stata estimates parity, stored-model
prediction, disk persistence or whole-illustration completion.

## GEE postestimation covariance

`xtgee` accepts `covariance(working)` or `covariance(sandwich)` on all
Gaussian and Poisson forms. An explicit choice adds `covariance` to the
typed command payload and `data.postestimation_covariance` to its CLI-v1
fit, with value `working` or `sandwich`. Omit the option to omit both
fields. All existing result names and both full inference blocks remain.
A named snapshot requires its own matrix choice even after selection.

The selected matrix drives `LincomResult` (normal z and 95% limits),
`TestResult` (Wald chi-square, one df per independent restriction)
and pointwise index or response mean uncertainty. Both hypothesis results
have null `df_residual`. Use the fitted `_cons` and slopes on the index
scale. The matrix includes exactly the reported group correction.

`predict` can now use `stdp`, `xb se`, `xb interval`, `mu`, `mu se` or
`mu interval`. A `level` applies only to intervals. Identity means equal
the fitted index. For both log links, exponentiate the normal index
limits and multiply its SE by the mean. Only current predictors enter.
An interval publishes the point and both suffixed columns together.
Absent selection, ambiguous names, nonfinite endpoints and target
collisions leave the table and fit intact. Original point predictions
remain available. See the [two-cohort check](../../examples/mma21p1panel/gee_intervals.md).

## Gaussian GEE result contracts

The Gaussian log-link independent command has the distinct command wire
`xt_gee_gaussian_log` and CLI-v1 result `GaussianLogGeeResult`.
Its estimator is `gaussian_log_independent_gee`. Both `working` and
`sandwich` contain full covariance, ordered mean coefficients, z, p,
95% limits and slope Wald chi-square statistic, df and p. The mean is
exp(Xb). Independent working correlation is fixed. The Pearson scale
`phi` is RSS/N and `working_covariance` is
`rss_over_n_times_inverse_j_prime_j`. The group-score sandwich uses
`group_scores_G_over_G_minus_1`. Its `sandwich_correction` is G/(G−1)
and `working_correction` is one. `normalized_score`,
`relative_full_gauss_newton_step`, `iterations`, `evaluation_work` and
`start_values` describe the local solve. The fit summary omits row arrays.
Explicitly selected stored columns retain `panel` plus the optional
`gaussian_log_gee` object with `working_scale` and the selected
`covariance_correction`. The [four-column example](../../examples/mma23p1pannonlin/gee_comparison.md)
checks both covariance laws and current-row prediction. Default/xb reports
the log mean, mean applies the exponential and residuals use y minus exp(Xb).

### Gaussian identity-link group adjustment

By default each identity-link method reports a raw unit sandwich. An
explicit `sandwich(adjusted)` multiplies that matrix by G/(G−1), using
the retained group count, including retained singletons where supported.
The working matrix, coefficients, scale and point predictions are unchanged.
Standard errors, z tests, normal 95% limits, joint Wald chi-square and
p-values all use the selected covariance. The identity-link option is
invalid for Gaussian and Poisson log links.

The CLI-v1 type stays the same. With the adjustment,
`data.sandwich_covariance` is `unit_sandwich_G_over_G_minus_1` and
`data.covariance_correction` and `data.sandwich.group_adjustment` are the
numeric multiplier. `estimates store NAME, covariance(sandwich)` records
the same tag and `panel.sandwich_adjustment`. Working reports and default
unit sandwiches omit the optional fields. See the
[adjusted Chapter 21 comparison](../../examples/mma21p1panel/gee_p4.md).

### Default Gaussian identity-link reports

The Gaussian identity-link independent-working command uses the existing
`GaussianGeeResult` result type. For independent fits it adds
`correlation_structure: "independent"`; exchangeable fits omit that optional
field, preserving their previous JSON shape. Result metadata identifies
`estimator: "gaussian_identity_independent_gee"`,
`correlation: "fixed_identity"`,
`scale: "pearson_rss_over_n"`, and working covariance
`rss_over_n_times_inverse_x_prime_x`. Coefficients are the OLS-equivalent
solution on the joint-finite outcome/predictor/group sample. The working
covariance is `(RSS/N)(X'X)^(-1)`; the person-score sandwich has no finite
correction. Its `rho` is fixed at zero and `ordered_pair_count` is zero.
Singletons and unequal group sizes are supported, subject to an identified
design, more groups than parameters and an estimable cluster sandwich. Named
reports use distinct estimator/covariance tags, and current-row prediction uses
the retained mean coefficients. This native raw sandwich is distinct from the
Chapter21 SQL composition's G/(G-1)-adjusted report.

The existing exchangeable Gaussian path retains its `GaussianGeeResult` JSON
shape. By default `corr(unstructured)` returns a separate CLI-v1
`UnstructuredGaussianGeeResult`; it does not add fields to or reinterpret the
exchangeable result. Its `data` includes outcome and `predictors`, entity and
time variable names, sorted `time_values`, observation/group/period counts,
Gaussian scale `phi`, the full `correlation_matrix`, separate `working` and
`sandwich` coefficient/covariance/inference blocks, iteration count, a scaled
score certificate, and sample total/dropped counts. The derived `fitted_means`
array is omitted because current-row prediction is an explicit command.

The result metadata identifies `estimator: "gaussian_identity_unstructured_gee"`,
`scale: "pearson_rss_over_n_minus_parameters"`, and
`correlation: "balanced_unstructured_period_standardized_residual_moments"`.
The latter is the selected product formula: the empirical residual cross-moment
matrix is standardized using its period-specific diagonal second moments. It
differs from the pooled residual-square denominator in the current Stata
`xtgee` manual and does not reproduce the historical author result; see the
[MMA evidence note](../../examples/mma21p1panel/unstructured_gee.md).

The working covariance is `phi` times the inverse GEE bread. The separately
labelled panel sandwich uses multiplier1.0, with entity as the independent
unit, normal coefficient inference and an asymptotic chi-square joint slope
test. No finite-sample correction is implied. `sample` is a compact
`{total_observations, dropped_observations}` summary; the fit accepts no
dropped model/time/entity rows. The metadata marks the complete-finite
missingness policy, identity-link marginal prediction scope and convergence.
Named report storage requires an explicit `covariance(working|sandwich)` choice,
uses estimator tag `gaussian_period_standardized_unstructured_gee`, and retains
the time-variable provenance. JSON and terminal results do not
claim parity with the historical Stata coefficient or uncertainty values.

### Pooled pivot Gaussian GEE

Adding `moments(pooledpivot)` to the time-keyed Gaussian identity
`corr(unstructured)` command selects `PooledPivotGaussianGeeResult`.
Its estimator is `gaussian_identity_unstructured_pooled_pivot_gee`,
correlation is `balanced_unstructured_pooled_positive_pivots` and scale is
`pearson_rss_over_n`. All complete balanced rows enter the scale, residual
moments, sample counts and marginal predictions.

The `pooled_pivot` object includes the full `candidate_matrix` in
`time_values` order. It can be indefinite. Only the positive principal
block enters the GLS and group scores. `correlation_matrix` is indexed by
`pooled_pivot.score_time_values`. The diagnostic also has
`zero_weight_time_values`, `score_observation_count`, `pivot_tolerance`
and `relative_changes` in iteration order. Named estimates repeat the
diagnostic under `panel.pooled_pivot`, use `gaussian_pooled_pivot_unstructured_gee`
and distinguish `working_gaussian_pooled_pivot` from
`unit_sandwich_uncorrected` by default. See the [selection rule and limits](../../examples/mma21p1panel/pooled_pivot.md).
The default unstructured and AR(1) results omit this optional object.

`corr(ar1)` returns the CLI-v1 `Ar1GaussianGeeResult` with the same common
time-keyed fields, plus `rho` and `adjacent_pair_count`. Its distinct metadata
tags are `gaussian_identity_ar1_gee`, `pearson_rss_over_n` and
`balanced_ar1_adjacent_pair_pearson`. The output carries the full
`rho^abs(t-s)` matrix, uses a compact complete-sample summary, and omits
`fitted_means`. Reports retain time-key provenance and use estimator
`gaussian_ar1_gee`, with `working_gaussian_ar1` or
`unit_sandwich_uncorrected` according to the explicit covariance choice on a default fit.
See the [MOM workflow and numerical reference](../../examples/mma21p1panel/native_ar1_gee.md).

`bootstrap ..., model(gaussian_pooled_pivot_gee) diagnose cluster(id) time(year) seed(10001) reps(500)`
returns `PooledPivotStabilityResult`. This read-only command uses the
complete balanced Gaussian identity design of `moments(pooledpivot)`.
The `diagnose` flag is required. No table or estimator is published.
The original point fit must succeed. Each whole-person resample gets
a fresh pooled initialization, scale, working matrix and selected score
periods. Every attempt uses the ordinary 100-iteration and final score
guards. A draw that fails occupies its position in the report.

- `seed` is decimal text. `cluster_labels` follows first appearance and
  `replicate_cluster_indices` indexes those labels from zero. The full
  `sample` includes the retained indices and entity labels. The limit
  is 2–500 attempts, default 200, with `N * K^2 * replications <= 50000000`.
- `original` and each successful `point` give `coefficients` in
  `parameter_names` order, `phi`, `iterations`, `max_abs_scaled_score`,
  `score_time_values` and `score_observation_count`. The `attempts` array
  aligns with the index vectors. Each entry has `status` equal to
  `converged` with a `point` or `failed` with a `reason`.
- `successful + failed` equals `replications`. `period_selection_counts`
  in `time_values` order and `same_score_periods` count successful fits
  only. `bootstrap_inference` is always false. An entirely successful
  run also omits SEs, covariance and intervals. See the
  [hours and wages diagnostic](../../examples/mma21p1panel/pooled_gls.md).

`bootstrap ..., model(gaussian_ar1_gee)` returns a CLI-v1
`Ar1GaussianGeeBootstrapResult`. It records the exact seed as decimal text,
the shared `time_values`, a compact complete-sample summary and the
`cluster_labels` in first-seen order. `replicate_cluster_indices` contains
zero-based indices into those labels. Coefficient vectors are ordered by
`covariance_parameter_names`; `replicate_rhos` and `replicate_phis` align
with the same draws. The report supplies B−1 coefficient covariance and
type-7 percentile intervals. See the [B500 example](../../examples/mma21p1panel/ar1_gee_bootstrap.md).

`bootstrap ..., model(gaussian_exchangeable_gee)` returns
`ExchangeableGaussianGeeBootstrapResult` with the same draw, coefficient
and covariance conventions. `replicate_observation_counts` records the
number of copied rows in each draw, including unequal-size groups.
Exchangeable results use no period key. See the
[exchangeable B500 example](../../examples/mma21p1panel/exchangeable_gee_bootstrap.md).

## Joint-normal multiple imputation

`mi gaussian` emits `GaussianImputationResult` in the CLI-v1 envelope.
`completed` and `estimates` contain the standard dataset metadata for the
two named tables. `input_rows`, `complete_cases`,
`missing_first_predictor`, `missing_second_predictor` and
`missing_both_predictors` describe the source sample. `imputations`,
`burnin`, `thin` and `sweeps` describe the chain schedule. `seed` is a decimal
string so all 64 bits survive JSON consumers. `rng` identifies the native
stream and variate transforms. `analysis` is `ols` or `logit`.

The completed table becomes active and has columns `imputation` and the
supplied key as BIGINT, followed by the outcome and predictors as DOUBLE.
It is ordered by imputation and key. The second table is ordered by
imputation and coefficient order and has `imputation`, `parameter`,
`estimate`, `standard_error` and `complete_df`. The latter is the OLS
residual DF and is NULL for logit. Both tables and activation
publish together after every fit succeeds. Prior retained estimates are
preserved. See the [case-1 workflow](../../examples/mma27p1milinear/normal_mi.md)
for the statistical assumptions and independent reference.

With the `joint` flag, `joint` contains `parameter_names` and
`pooled_estimates` in intercept/predictor order. The `within_covariance`,
`between_covariance` and `total_covariance` matrices use that order on both
axes. `d1` reports the two-slope joint null with an unrestricted intercept.
Its fields are `statistic` on the F scale, `numerator_df` of 2,
`denominator_df`, `relative_increase`, `p_value` and `reference`.
`f_large_complete_df` labels the usual F test. In the infinite-denominator
limit, the denominator is NULL and `chi_square_2_infinite_df` labels the test
of twice the reported statistic. [Joint reference](../../examples/mma27p1milinear/joint_inference.md)

## Multinomial logit and continuous marginal effects

`mlogit y [xvars] [, baseoutcome(integer) noconstant]` fits unweighted,
independent-row shared-design multinomial logit. CLI-v1 `MultinomialLogitResult`
has `estimator: "mlogit"`, sorted `category_levels`, explicit `base_outcome`,
`category_counts`, complete-finite `sample`, outcome/predictor/intercept metadata,
coefficients and full `covariance_matrix`. Coefficient rows include category IDs
and names; covariance order is category-major nonbase, intercept then predictors.
The default base is the lowest retained numeric category. Codes must be exact
integers within ±(2^53−1); categorical strings/factors are not interpreted.

`covariance: "model_based_joint_fisher_information"`, correction1.0,
`reference_distribution: "asymptotic_standard_normal"` and confidence95 apply.
Likelihood/null/LR/McFadden metadata identify the intercept-only estimated-shares
null or, with `noconstant`, equal probabilities. LR df is `(J−1)*slope_count`
and its reference is asymptotic chi-square; df0 has a null p-value. Convergence
requires averaged RMS-scaled score and full undamped Newton step both≤1e-10.
Bounds:2..16 levels,N≤10000,K≤32,P≤128,N*P²≤20million. Rank, separation-like
numerical degeneracy and iteration-limit failures clear prior inference without
mutating data; no ridge/pseudoinverse fallback is presented as an identified fit.

`predict newvar, pr outcome(code)` or `xb outcome(code)` appends scalar current-X
probabilities/base-relative indices (base index0). Current outcomes are unused;
missing/nonfinite predictors yield NULL. Invalid categories/targets/schemas or
nonfinite arithmetic fail without publishing a column.

On either selected outcome request, `se` writes the standalone standard
error. `stdp outcome(code)` is an alias for `xb outcome(code) se`.
`interval [level(95)]` writes the point and the `_lower` and `_upper`
columns atomically. The CLI-v1 result stays `PredictionResult`. The
base index, its standard error and both index limits are zero. Other
indices use their base-relative linear contrast and a normal reference.
All probability SEs use the full joint covariance. Each probability
interval inverts a normal interval for log odds against all remaining
outcomes, including when the category of interest is the base. The
[worked designs](../../examples/mma15p1mnl/probability_limits.md) show
the distinction. These are pointwise limits conditional on current X.

`estat margins` returns
`MultinomialMarginalEffectsResult`, one continuous derivative/normal95 delta
inference row per category/predictor, using retained X and the full joint
covariance. Metadata explicitly mark conditional-on-observed-X uncertainty.
An intercept-only fit returns no predictor effects. Analytic AMEs are neither
at-means effects, discrete changes nor historical float/finite differences.

`estat margins, atmeans` returns `MultinomialEffectsAtMeansResult`.
`predictor_means` follows the fitted `predictors` order and
`probabilities_at_means` follows `category_levels`. `effects` contains the
continuous derivative for each category and predictor at that one design
point. The calculation conditions on the retained means and propagates the
full joint covariance. An intercept-only fit returns its estimated shares
and empty predictor and effect arrays.

`estat iia, exclude(integer)` returns `MultinomialIiaTestResult` when the
Hausman–McFadden comparison is defined. The reduced fit omits the chosen
outcome from the retained sample. The comparison uses the original base
when it survives and the smallest remaining category otherwise. Both
coefficient vectors and all three covariance matrices follow
`parameter_names` in category-major order after rebasing. The difference
matrix is the reduced covariance minus the aligned full covariance. The
quadratic form has an asymptotic chi-square reference with one degree of
freedom per compared coefficient. The Cholesky check scales the matrix by
its parent variances and requires each pivot to exceed 128 machine epsilons.
An indefinite or numerically singular covariance difference makes the test
unavailable. The diagnostic preserves the retained fit and active data.
See the [fishing-mode IIA audit](../../examples/mma15p1mnl/iia.md).

The [original-source workflow](../../examples/mma15p1mnl/README.md) documents
the precise Table15.2 scope and historical numerical differences.

## Proportional-odds ordered logit

`ologit outcome predictors` returns `OrdinalLogitResult`. The outcome must have
three to 16 exact observed integer codes within ±(2^53−1). `category_levels`
and `category_counts` follow numeric order. `sample` tracks complete finite
rows in source order. `coefficients` follows predictor order. Each
`cutpoints` entry identifies its adjacent categories through `lower_category`
and `upper_category`. `covariance_matrix` follows slopes then ascending cuts,
with `covariance` equal to `model_based_joint_observed_information` and a
correction of one. Inference uses normal 95% intervals, and the likelihood
ratio compares against estimated shares using a chi-square reference with
one degree of freedom per slope.

`predict newvar, xb` writes the slope-only index. `predict newvar, pr outcome(code)`
writes the probability of one retained category. Both use current predictors
and append a DOUBLE column in current row order, leaving nonfinite or missing
predictor rows NULL. Invalid categories, conflicting target names, incompatible
predictor types, and numerical failures leave data and the retained fit intact.
A failed fit clears the previous estimate and preserves the data.

`estat margins` and `estat margins, discrete(variable)` return
`OrdinalLogitMarginalEffectsResult` with `effect` equal to
`continuous_derivative` or `discrete_change_0_to_1`. Rows follow category
order and, for continuous effects, predictor order. The discrete form sets
the selected retained numeric predictor to 1 versus 0 on every estimation
row, leaving the other predictors fixed. Both actions use the retained
design and the full joint covariance. A zero delta gradient gives a zero
standard error and point interval with NULL statistic and p-value. Older
retained states support prediction and require refitting for effects.
[Reference workflow](../../examples/ordered-logit/README.md)

`estat proportionalodds` returns `ProportionalOddsTestResult`. The joint Rao
score statistic uses the full cut-specific expected information evaluated at
the restricted fit. `degrees_of_freedom` is `predictor_count × (levels - 2)`
with an asymptotic chi-square reference. The result includes the category
levels, predictors, retained observation count, statistic, p-value and
maximum absolute restricted score. It uses only retained outcomes and
predictors. States without those rows require refitting. An unavailable or
degenerate calculation leaves the fitted model and data intact.
[Australian doctor-visit reference](../../examples/ordered-logit/doctor-visits/README.md)

## Conditional choice likelihood and grouped probability predictions

`clogit chosen xvars, group(id) alternative(alt)` fits the bounded unweighted
single-choice McFadden model on explicit balanced long data. CLI-v1 result type
`ConditionalLogitResult` has `estimator: "clogit"`, outcome/predictor/group/
alternative variable names, sorted `alternative_levels`, `chosen_counts`, row
`observation_count`, independent `choice_set_count`, `choice_set_size`, candidate/
excluded choice-set counts and retained long-row `sample`. Parameter/covariance
order follows the explicit predictor list. No common intercept is estimated;
explicit numeric alternative constants/interactions can be supplied as columns,
not automatically constructed or claimed validated for every specification.

`coefficients` contain normal95 inference. `covariance_matrix` is the full joint
inverse conditional Fisher information with
`covariance: "model_based_joint_conditional_fisher_information"`,
`covariance_correction: 1.0`, `independent_unit: "choice_set"` and
`reference_distribution: "asymptotic_standard_normal"`. There is no N−K/G−K
correction or alternative-row independent-Bernoulli interpretation. The null
sets all utility coefficients to zero, giving equal probabilities within each
complete set; likelihood/null/LR/McFadden metadata and LR chi-square(K) identify
that convention. Convergence reports per-decision averaged within-baseline-
differenced/RMS-scaled score and full undamped Newton step, both≤1e-10.

`estat margins` returns `ConditionalLogitMarginalEffectsResult`. It lists
every combination of outcome alternative, changed alternative and predictor,
in sorted alternative order and fitted predictor order. Each `estimate`
contains a probability derivative, standard error, z statistic, p-value
and 95% normal interval. The derivative varies the predictor for the
single changed alternative, holding other attributes fixed. It averages
over the retained choice sets and propagates the full model-based
coefficient covariance using the delta method.

Group identity follows exact numeric/text/boolean key policy. Alternative codes
must be exact integers within ±(2^53−1); every group has the same2..16 codes,
each once. Keys/duplicate pairs/complete sets are validated **before** missingness.
A missing/nonfinite outcome/predictor excludes the whole set; other finite
outcome-domain errors fail on retained complete sets. The chosen value must be
exact0/1 with exactly one success; DECIMAL identity/domain is checked before f64
rounding. Bounds: retained G>K, candidate groups≤10000, candidate rows≤40000,
K≤32 and retained rows*K²≤
20million. Rank/separation/numerical/iteration failures clear prior inference
without data mutation; no ridge/pseudoinverse fallback is reported as inference.

`predict newvar, pr` returns ordinary `PredictionResult` and appends current-set
probabilities in current row order. Current outcomes are not read; new group IDs
are allowed, but every set must contain exactly the retained alternative universe.
One missing/nonfinite predictor yields NULL for the entire set, never a smaller
normalizing denominator. Structural or arithmetic failure preserves data/cache
and publishes no column. `pr se` writes a standalone delta SE.
`pr interval [level(95)]` appends the probability and its `_lower` and
`_upper` limits together. The row selects the alternative. The interval
transforms a normal interval on its log odds against the other alternatives
in the same set. The calculation uses the full fitted covariance and
holds all current attributes fixed. Missingness applies to all columns
for the entire set. The output stays `PredictionResult`.

The original before/after price and catch scenarios are reported separately
as finite probability changes. Weights, robust/cluster/survey inference, multiple-event
matched sets, ragged availability, automatic factors, IIA tests, named reports and
general test/lincom remain unsupported. The [original-source workflow/audit](../../examples/mma15p1mnl/README.md#conditional-logit-table152-cl-column-and-section2b-point-contrasts)
validates the price/catch Table15.2 CL column, the own and cross derivatives with
delta inference, and the finite contrasts. The [combined fixed-utility workflow](../../examples/mma15p1mnl/README.md#combined-fixed-coefficient-utility-table152-final-column)
additionally validates explicit price/catch, three alternative constants and
three income interactions without new estimator/parser behavior. Its six-column
conditional MNL encoding has the same full fit/covariance after parameter
permutation but a uniform zero-all-six null/LR df6, unlike ordinary MNL's
estimated-share zero-income null/LR df3. The eight-column combined null/LR df8
remains explicit. Current prediction reads stored design-column names: changing
raw income alone does not update interaction columns or provide a chain-rule
marginal effect. All three interactions must change jointly for the documented
income point scenario. This does not validate random-coefficient or nested models,
general comparison/reporting, effects uncertainty or whole Chapter15.

## Explicit non-normalized nested choice

`nlogit chosen lower_vars, group(id) alternative(alt) nest(branch)
[upper(vars)] nonnormalized` fits the earlier non-normalized two-level model,
not preferred common-utility RUM normalization. CLI-v1 type
`NonNormalizedNestedLogitResult` reports `estimator: "nlogit"`,
`parameterization: "non_normalized_conditional_utilities"` and
`preferred_rum_normalization: false`. Within-nest probabilities normalize raw
lower utilities; upper utility adds its positive nest scale times lower
log-sum-exp. Common lower utility shifts cannot be centered away across nests.

`predictors` orders lower then upper columns; `lower_predictor_count` identifies
the split. `nest_levels`, `alternative_levels` and aligned `alternative_nests`
retain the exact two-nest map. Exactly two nests with≥2 alternatives each are
supported. Raw numeric/text/boolean group identity, exact integer alternative/
nest codes and balanced complete maps are checked before whole-set finite
exclusion. Upper columns must be constant inside retained case/nest. Response,
long-row sample, candidate/excluded counts and independent G decision units
follow the conditional-choice contract, not binary-row inference.

`coefficients` has normal95 inference against zero; `dissimilarities` entries
contain `nest_code`, natural-scale `estimate` and explicit `test_null: 1.0`.
`covariance_matrix` is full joint natural-parameter covariance, ordered by
`covariance_parameter_names` including `iv[code]`. The covariance tag is
`model_based_joint_observed_nested_choice_hessian`, correction1 and independent
unit `choice_set`: expected Fisher is an optimization fallback only, never the
reported covariance. Natural-scale Wald intervals can leave the positive domain.
`random_utility_iv_bounds_satisfied` describes fitted `(0,1]` bounds; it is not a
composite hypothesis test or certification of preferred-RUM consistency.

`restricted_log_likelihood` re-estimates slopes at both scales=1.
`independence_likelihood_ratio`, `independence_df: 2`, `independence_p_value` and
`independence_reference_distribution: "asymptotic_chi_square"` are emitted only
after local full scale identification at that restriction; otherwise fitting
fails explicitly. No uniform-null omnibus LR/pseudo R² is fabricated with
unidentified scales. `iterations`, two attempted starts/`converged_starts` and
both scaled score/undamped step diagnostics describe convergence, not proof of
a global maximum. Final full observed information must be positive definite.

Owned retained state is independent of later data edits. Only current complete
map `predict newvar, pr` is supported; current outcomes are unused/new IDs allowed.
Missing predictors NULL the whole current set; structural/constancy/schema/
arithmetic errors publish no column and preserve data/fit. Failed new fits clear
prior inference, not data. `estat margins`, general tests/named comparisons,
weights/robust/cluster/survey, richer trees and normalized utilities in this mode
remain unsupported. The common normalized mode is separate below. See `help nlogit`
for explicit work bounds.

The [original-source workflow/audit](../../examples/mma15p1mnl/README.md#non-normalized-nested-choice)
checks149 quantities including52 covariance entries and23,640 probabilities,
restored source design, displayed means and point income/charter price/catch
contrasts. These are not effects uncertainty or causal claims. Original fitted
scales exceed1; terminal output warns. The documented historical Stata8
stationary-point difference is not silently widened into printed-digit parity.

## Normalized common-scale nested choice

`nlogit chosen lower_vars, group(id) alternative(alt) nest(branch)
[upper(vars)] normalized common` explicitly selects preferred common-utility
normalization with **one shared positive λ**, not unrestricted nest-specific
scales or a silent replacement for `nonnormalized`. CLI-v1 type
`NormalizedCommonNestedLogitResult` uses `parameterization:
"normalized_common_utility"`, `preferred_rum_normalization: true` and
`shared_nest_scale: true`. These describe normalization, **not RUM consistency**.
Within-nest utility is xβ/λ; upper utility is zγ+λ*logsumexp(xβ/λ).

`coefficients` are natural lower β and unchanged upper γ. `dissimilarity` is one
`LogitEstimate` named `iv_common`, with `scale_test_null: 1.0`. Full covariance
names are predictor order then `iv_common`; `covariance_matrix` includes all
coefficient/scale cross terms. Covariance is
`model_based_joint_observed_normalized_common_nested_choice_hessian`, correction1,
independent unit `choice_set`, standard-normal/95% natural Wald intervals which
can leave the positive domain. Internal β/λ, equal logged scales and case-centered
RMS optimization are transformed with the complete Jacobian, not diagonal-only
standard-error scaling. `fitted_probabilities` are not emitted in the fit record.

The re-estimated conditional restriction has `independence_df: 1`, null
`shared_positive_nest_scale_equal_one_slopes_reestimated` and asymptotic
chi-square reference only after common-scale identification at λ=1. No regular
uniform-null omnibus/pseudo R² is invented. All sample/map/convergence/current-set
prediction and atomic-failure contracts are as above, with P including one scale.
Unlike free-scale earlier utilities, case-common lower shifts cancel. No weights,
robust/cluster/survey, richer trees, named-model storage/comparisons or effects
uncertainty are added. Missing/mixed modes and `normalized` without `common` fail.
Discovery keeps the single `nlogit` name; syntax requires one explicit mode even
though each alternative mode flag is individually non-required in the option list.

The [source-design extension/audit](../../examples/mma15p1mnl/README.md#normalized-common-scale-nested-choice)
checks131 quantities/41 covariance entries/23,640 probabilities and point
contrasts/restores. Original fitted λ≈25.009343 is outside (0,1]; terminal warning
and `random_utility_iv_bounds_satisfied: false` expose that failure. Preferred
normalization alone does not make this fit a valid RUM or reproduce Stata8.

## Matched outcome comparisons

[`psmatch outcome treatment score, method [comsup detail]`](../commands/psmatch.md)
returns CLI-v1 `PsMatchResult`. It is read-only. The result echoes `outcome`,
`treatment`, `score`, `common_support` and `detail`. The `method` object
has `kind` equal to `nearest`, `nearest_first`, `radius` (with `radius`),
`radius_with_nearest_fallback` (with `radius` and `ties`), `kernel` (with
`bandwidth`) or `strata` (with `initial_blocks` and `alpha`).

`candidate_rows` counts all active rows. `complete_indices` maps ordered
complete cases to zero-based active positions. `treated_minimum` and
`treated_maximum` describe the score range. `selected_treated` and
`selected_controls` count units after the optional range restriction.
`matched_treated` and `matched_controls` count distinct participating people.
`pairs` counts their links.

`nearest_first` selects one exact minimum in active order.
`radius_with_nearest_fallback` uses `ties` equal to `all` or `first`
only when no control lies strictly inside the radius. Only this method
adds `fallback_treated` and a `nearest_fallback` Boolean on treated
records. A treated record carries `nearest_candidates` when
`nearest_first` is used or a fallback occurs. This counts exact minima
before tie resolution. Other records omit these new fields. Both radius
methods include fallback links where applicable in the weights, partner
positions and pair totals.

`equal_treated` and the radius-only `pair_frequency` (null otherwise) have
`treated_mean`, `control_mean`, `difference`, `effective_controls`,
`largest_control_share`, `fixed_weight_se` and `difference_over_se`. Kernel
or singleton uncertainty is null. A zero SE leaves the ratio null. These
descriptive ratios have no reference law or test.

`observations` aligns with `complete_indices` even for excluded units.
Each item gives `treated`, `status` (`outside_support`, `unmatched` or
`matched`), `partners`, normalized within-arm `weight` and radius-only
`frequency_weight`. `block` is the one-based pre-restriction interval for
stratification. `nearest_gap` is a treated unit's smallest selected control
distance for non-stratified methods, even if the radius admits no partner.
`control_mean` gives a matched treated unit's own comparison mean.
For nearest and radius methods `control_indices` on a treated unit is
the ordered array of zero-based **complete-sample** partner positions.
Map partner `j` to active position `complete_indices[j]`. Empty means no
partners. Inapplicable fields are null.

Only `strata` returns a non-null `stratification` object. `final_intervals`
and `splits` follow the full-sample score grid. Its occupied `blocks` have
`index`, `lower`, `upper`, post-selection `treated` and `controls` counts,
`treated_mean`, `control_mean`, `difference` and `fixed_weight_se`. A
missing arm leaves its mean, difference and SE null. A singleton leaves
the block SE and aggregate SE null when both arms contribute.

## Two-way panel difference in differences

`did y [controls], treat(var) post(var) [robust | cluster(id)]` returns
`DidRegressionResult` with `estimator` equal to `did_twfe`. Declare
`panel id time` first. Only the time key can double as the binary post
indicator. Treatment group must be fixed within each unit. Post must be
common by period with one transition from zero to one. Only units with
jointly complete pre and post rows contribute. Both arms must appear at
each retained period. A failed fit clears stale estimation.

- `sample` reports candidate and dropped rows. `complete_observations`,
  `observation_count`, `candidate_group_count`, `group_count`, `treated_units`,
  `period_count` and `pre_period_count` separate selection and timing.
  The result identifies the outcome, controls, treatment, post and panel
  variables. `cells` contains `treated`, `post`, `count` and `mean`
  for each arm-period pair. `treated_change`, `untreated_change` and
  `raw_diff_in_diff` describe the unadjusted comparison.
- `coefficients`, `covariance_parameter_names` and `covariance_matrix`
  cover controls in order then `did_interaction`. `covariance` is
  `nonrobust`, `robust` or `cluster(id)`. `covariance_method`,
  `covariance_multiplier`, `df_residual` and `inference_degrees_of_freedom`
  identify the correction and reference. With N rows, G units and p slopes
  including time indicators, classical and HC1 use N−G−p df. Unit CR1
  uses G/(G−1) × (N−1)/(N−p) with G−1 df. Coefficient `statistic`,
  `p_value`, `confidence_lower` and `confidence_upper` use Student t and
  95% intervals, with nulls for unavailable inference.
- `estat did` returns the 16-row `TableResult` on the retained sample.
  `test` and `lincom` accept only the public slopes. `predict v, xb`
  applies current controls and treatment times post with the matching panel
  declaration. It omits absorbed effects. Failed predictions preserve data
  and estimation. See the [independent comparison](../../examples/mma25p1treatment/did.md).

## Fixed-penalty linear models

Use unweighted numeric columns, a positive finite alpha (default 1)
and an optional `noconstant`. The CLI-v1 result names are as follows.
All models use the same complete finite rows across y and every candidate.

| Command | Result | L1 weight | L2 weight |
| --- | --- | ---: | ---: |
| `lasso linear y xvars` | `LassoRegressionResult` | alpha | 0 |
| `ridge linear y xvars` | `RidgeRegressionResult` | 0 | alpha/N |
| `elasticnet linear y xvars` | `ElasticnetRegressionResult` | alpha × r | alpha × (1−r) |
| `postlasso linear y xvars` | `PostlassoRegressionResult` | alpha | 0 |

- `penalized_objective` is RSS/(2N) plus `l1_penalty` times the sum of
  absolute slopes plus `l2_penalty` times half the sum of squared slopes.
  `alpha` uses the command's native scale. `l1_ratio` is r in [0,1] for
  elastic net (default 0.5) and null otherwise. An included intercept
  is unpenalized. Slopes retain the input units.
- `estimator`, `outcome`, `predictors`, `include_intercept`, `observation_count`
  and `sample` describe the fitted design, retained N and the total and
  dropped counts. `penalized_intercept` and `penalized_slopes` report the
  first fit in candidate order. `selected_predictors` lists slopes with
  magnitude above `selection_threshold` (1e-12). Only `postlasso` uses
  the list to reduce the design.
- `solver` is `jacobi_svd` for a purely quadratic penalty, otherwise
  `cyclic_coordinate_descent`. For the latter, `sweeps` counts full passes.
  `kkt_error` measures the maximum coordinate violation on the internally
  scaled columns relative to the largest absolute scaled response cross
  product per row. Require at most 1e-12 within 10,000 sweeps. On collinear
  Lasso designs the chosen solution can depend on column order.
- `coefficients`, `rss` and `r_squared` describe the final model.
  The three penalized fits use centered R² even with `noconstant`.
  Zero total variation gives null. Direct fits give no sampling uncertainty.
- `postlasso` refits OLS on the screen without changing rows. `covariance`
  is `nonrobust` or `robust` (HC1), with a full `covariance_matrix` in
  coefficient order. `residual_df` is N−K, `root_mse` uses that divisor
  and `adjusted_r_squared` uses centered or uncentered total variation
  according to the intercept. Each coefficient has a standard error,
  t statistic and two-sided p-value when defined. `inference` is
  `fixed_selected_design_only`. Selection uncertainty is ignored.
  No-intercept empty screens, rank failures and N ≤ K stop the refit.
- `predict name [, xb | residuals]` uses the current rows. A direct model
  requires all original predictors. The selected OLS refit requires only
  its retained columns. Only residuals require the outcome. Missing or
  nonfinite required values give NULL. Prediction errors preserve the
  fit. A failed fit clears active inference and leaves named reports alone.
- Up to 100,000 source rows and 1 to 64 distinct predictors, with
  N × P² ≤ 20 million for P candidate slopes. Unresolved numeric scales
  and nonconvergence fail. See [RAND spending](../../examples/mma16p3selection/regularized.md).

## Cross-validated linear models

| Command | Result type | Search |
| --- | --- | --- |
| `cvlasso linear y xvars` | `CvlassoRegressionResult` | Lasso alpha |
| `cvridge linear y xvars` | `CvridgeRegressionResult` | Ridge alpha |
| `cvelasticnet linear y xvars` | `CvelasticnetRegressionResult` | L1 ratio then elastic-net alpha |

These results include the [fixed-penalty fields](#fixed-penalty-linear-models)
of the selected full-sample fit. `estimator` is the CV command name.
`predict name, xb` and `predict name, residuals` use that refit and
all candidate columns. The stored R² is in-sample. None of these
commands reports coefficient inference.

- `cv` defaults to 5. The range is 2 through the smaller of N and 20.
  `shuffle="pcg64"`, `seed=42` and `fold_sizes` describe a permutation
  of the complete rows in input order shared across all candidates.
  First assign N divided by K rounded down to each fold. Allocate one
  additional observation to each of the first N mod K folds. Predict
  each validation fold from the other K−1 folds. Estimate intercepts
  from training rows only, or use `noconstant` throughout.
- `grid` keeps the supplied `l1_ratio` order (1 to 16 values in [0,1],
  default 0.1, 0.5, 0.7, 0.9, 0.95, 0.99, 1). For Lasso and Ridge this
  field is null. Each search uses `alpha` in the order 0.0001, 0.001,
  0.01, 0.1, 1, 10, 100 and 1000. Ridge penalizes unscaled training RSS.
- Every entry contains `fold_mse` and their unweighted `mean_mse`.
  `selected_index` points to the first minimum, starting at zero.
  `selected_alpha`, `selected_l1_ratio` and top-level `mean_mse` repeat
  the winning values. A separate test cohort is needed for evaluation
  after tuning, as in the [RAND example](../../examples/mma16p3selection/cv.md).
- `report_path` is relative to the process working directory. The text
  grid and coefficients go to `artifacts/tuning_report_COMMAND-Y-X1-X2.txt`
  with identifier punctuation outside `-_` replaced by underscores and
  long stems shortened on a UTF-8 boundary. Collisions use suffixes
  `-2` through `-10000`. The parent must be a real directory on a local
  filesystem supporting hard links. The command creates it if absent.
- Fixed-penalty limits apply. Training requires N × P² × (K−1) ≤ 120
  million, validation N × P × grid length ≤ 150 million and coordinate
  sweeps across the grid times P² ≤ 100 million. A failed candidate,
  refit or report write clears active estimation and preserves the
  table and named estimates.

## Direct Bayesian ridge

`bayes linear y xvars [, n_iter(300) tol(0.001) noconstant]` returns
`BayesRegressionResult` with `estimator="bayesian_ridge"`.

- `outcome`, ordered `predictors`, `include_intercept`, `observation_count`
  and `sample` describe complete finite numeric rows. `sample` contains
  `total_observations` and `dropped_observations`. Each `coefficients`
  entry gives a point `name` and `value`. The plug-in intercept comes
  first if present. Frequentist `standard_error`, `statistic` and `p_value`
  are null. `r_squared` uses centered total variation with or without the
  intercept. For constant y it is one for a perfect fit and zero otherwise.
- `alpha` is noise precision and `lambda_` is common slope precision.
  `precision_update="mackay"` uses `prior_shape_rate=1e-6` for all four
  adjustment parameters. `n_iter`, `max_iterations`, `tolerance`,
  `last_slope_change` (null on the first step) and `converged` describe
  the L1 stopping rule. Reaching the cap first returns `converged=false`
  and a terminal warning. `effective_slope_parameters` and
  `residual_sum_of_squares` use the final precision pair.
- `posterior_method="conditional_gaussian_slopes"` gives the conditional
  distribution at those precisions. `posterior_parameter_names` orders
  both axes of `posterior_covariance` and the `posterior` array of `name`,
  `mean`, `sd`, `lower` and `upper`. Bounds are equal-tail intervals with
  `credible_level=95`. `intercept_treatment` is `unpenalized_plugin` or
  `excluded`. Neither includes the intercept in the slope posterior.
- Current `predict` supports `xb` (default) and `residuals`. Only the latter
  needs y. Missing or nonfinite inputs and nonfinite results yield NULL.
  A prediction failure preserves the model and data. A fit failure clears
  active inference. For limits and validation see the
  [RAND analysis](../../examples/mma16p3selection/bayes.md).

## Gaussian posterior simulation

`bayes [, draws(1000) burnin(1000) chains(4) thin(1) seed(0) prior(name,dist)]: regress y xvars [, noconstant]`
returns `BayesMcmcResult`. Inputs are unweighted numeric columns in source
order. `sample` has total and dropped counts. `observation_count` counts
rows with a finite response and all predictors finite.

- `command_name` is `regress`. `outcome`, `predictors` and `include_intercept`
  specify the design. `priors` names each coefficient in order with its
  `supplied` flag and a `prior` object (`family="normal"` with `mean` and
  `sd`, or `family="uniform"` with `lower` and `upper`). `predictor_centers`
  gives the predictor values at which the intercept prior applies.
  `sigma_prior` has `family="half_student_t"`, `df=4` and `scale`.
- `sampler` is `gaussian_block_gibbs` for all normal priors, otherwise
  `gaussian_coordinate_gibbs`. `chains`, `burnin`, `thin`, `draws`, `seed`
  and `rng` identify the run. `draws` counts retained iterations per chain.
  `tune` and `rseed` alias `burnin` and `seed`. Use a lossless JSON number
  reader for seeds beyond 2^53. Raw draws and sample indices stay in memory.
- `estimates` and `diagnostics` share parameter order. An included
  `Intercept` at zero predictors comes first, followed by slopes in input
  order and `sigma`. Each estimate has `name`, `mean`, `sd` (sample SD),
  `mcse` (for the mean), `ci_lower` and `ci_upper`. `ci_level=0.95` and
  `interval_method="equal_tail"` refer to pooled type-7 credible limits.
- `estat bayes` gives a `TableResult` with `Variable`, `Metric`, `Value`.
  Its five metrics per parameter are also the keys in each diagnostics
  object, in order `ess_bulk`, `ess_tail`, `r_hat`, `mcse_mean`, `mcse_sd`.
  Missing values are null, including single-chain R-hat. A final
  `sampler` row has null `divergence_count` for Gibbs sampling.
- `predict name, posterior_predictive [interval level(95)] [std]` gives
  `PredictionResult`. The new DOUBLE columns contain the simulation mean,
  optionally `name_lower` and `name_upper`, then optionally `name_std`
  (population SD). Each row uses current predictors. Incomplete or
  nonfinite predictor rows get NULL. Publication is all-or-none.
- `predict unused, posterior_predictive saving("draws.parquet")` returns
  `PosteriorDrawsSavedResult` with `path`, `format="parquet"`,
  `complete_observations`, `chains`, `draws` and their product `row_count`.
  The table stays unchanged. The file has zero-based BIGINT
  `observation_index`, `chain`, `draw` and DOUBLE `value`. Outer order is
  chain, then retained draw, then physical observation index, omitting
  incomplete rows. Existing destinations are refused.

See [command help](../../crates/tabdat-reporting/src/help/topics/bayes_prefix.md)
for work limits and [Chapter 13](../../examples/mma13p2bayesgibbs/separate.md)
for interpretation and checks.

## Bernoulli posterior simulation

`bayes [, options]: logit y xvars [, noconstant]` uses the same prefix
options, sample counts, diagnostics, storage and interval conventions as
[Gaussian posterior simulation](#gaussian-posterior-simulation). It returns
`BayesMcmcResult` with `command_name="logit"`,
`sampler="bernoulli_logit_slice"` and null `sigma_prior`. The optional
zero-predictor intercept and ordered slopes are the only parameters.
`estat bayes` has a null divergence count. The likelihood requires
exact zero or one on every complete finite row, including exact decimal
inputs before conversion to float64.

- `predict p, pr [interval level(95)]` returns `PredictionResult` and
  computes the pooled mean of the conditional success probabilities at
  current predictor values. `p_lower` and `p_upper` give pointwise type-7
  equal-tail credible limits when requested. The fitted probabilities
  have no `se`, `std` or `saving` form.
- `posterior_predictive` simulates a Bernoulli response for each iteration
  and current predictor row. Its mean estimates the fraction of ones, its
  SD uses the pooled population convention, and its limits interpolate
  empirical quantiles. Raw Parquet values are DOUBLE zero or one.
- Both forms omit the current outcome from the prediction requirements.
  A missing or nonfinite predictor gives NULL in each requested column
  and excludes that observation from a raw file. See the
  [fishing workflow](../../examples/mma14p1binary/bayes.md).

## Paired Gaussian posterior simulation

`bayes [, options]: sureg (y1 x1) (y2 x2)` uses two numeric outcomes
and one exogenous predictor in each equation. Predictors can be shared.
The sample consists of complete finite pairs on 1 to 10000 input rows.
The shared proper prior permits constant predictors. Weights, extra
predictors, a response as predictor and classical `corr` are unavailable.

- `BayesMcmcResult` has `command_name="sureg"`, `sampler="normal_wishart_gibbs"`
  and an ordered `equations` array with `outcome` and `predictors`.
  Use the array for names. Top-level `outcome` is a combined display
  label. `predictors` lists both predictors in equation order and
  `predictor_centers` is [0,0].
- The four independent original-unit normal coefficient priors have mean
  zero and common `coefficient_prior_variance` (default 10). A single
  `prior(coefficients,normal(0,sd))` sets the shared standard deviation.
  `precision_prior` has `family="wishart"`, `df=5` and identity `scale`.
  `sigma_prior` is null. Each sweep draws the coefficients jointly and
  then the precision, initially identity.
- `estimates` and `diagnostics` list `outcome__intercept` followed by
  `outcome__predictor` within each equation, then `sigma11`, `sigma12`
  and `sigma22` (variance, covariance, variance). Diagnostics, intervals
  and sample counts follow the existing Gaussian prefix conventions.
- Retain 20 to 100000 draws per chain with up to 10000 burn-in sweeps,
  1 to 8 chains and thinning 1 to 100. Draws times thinning must be at
  most 100000 per chain. Across chains, retain at most 100000 draws in
  at most 200000 sweeps. An ESS that requires over 200 million lagged
  products is null. Derived metrics with unavailable ESS are also null.
- `predict` defaults to the first equation. `equation(outcome)` selects
  the second or names the first. `xb` averages the fitted conditional
  mean and `interval` adds pointwise credible limits. `posterior_predictive`
  simulates new responses with the pair's covariance at every draw.
  Existing `std`, `interval` and raw `saving()` conventions and work
  limits apply. Only the selected predictor is needed. Keep row order
  fixed and match raw files on `observation_index`, `chain` and `draw`
  for paired innovations. See the [replay](../../examples/mma13p2bayesgibbs/joint/README.md).

## Posterior contrasts

After `bayes: regress`, `bayes: logit` or `bayes: sureg`, `lincom`
applies an affine expression to each draw using the parameter names from
`estimates`. `BayesLincomResult` contains `label`, `mean`, `sd`, `mcse`
for the mean, `ci_level=0.95`, `interval_method="equal_tail"`, `ci_lower`,
`ci_upper`, `probability_positive` (strictly positive fraction) and the
five `diagnostics` fields. It has no p-value, Wald reference or denominator
df. The contrast must have finite positive sample variation. Failure leaves
the fit and data intact. This does not apply to `bayes linear`.

For every prefix fit and contrast, `mcse_sd` uses the split-chain
effective sample size of **squared deviations from the pooled mean**.
This delta-method calculation follows
[posterior](https://mc-stan.org/posterior/reference/mcse_sd.html).
`mcse_mean` uses the effective sample size of the original values.

## Posterior diagnostic plots

After `bayes: regress`, `bayes: logit` or `bayes: sureg`,
`bayesplot trace|density|autocorrelation, saving("file.svg") noopen`
returns CLI-v1 `BayesPlotResult`. It reads retained original-scale draws
and preserves the current data, fit and named estimates. The result has
`path`, `format="svg"`, `kind`, `width`, `height`, `command_name`, `outcome`,
`parameters` in fit order, `chains`, `draws` per chain, `thin`, `seed`,
`bins`, `max_lag` and `constant_chain_count`. The last counts constant
parameter-by-chain pairs. No samples or SVG bytes appear in this envelope.

- One `g.panel` per parameter gives `data-parameter`, x and y limits and
  a drawing rectangle in SVG units. A trace or autocorrelation panel has
  one `path.chain` per chain with one-based `data-chain` and comma-separated
  `data-values`. A trace contains every retained value, indexed from zero,
  up to 250,000 total plotted values. Review that file before sharing.
- `density` pools chains. `bins` is floor(chains × draws / 2) bounded to
  5 through 30, otherwise null. Each `rect.bin` carries its endpoints,
  count and density. Bins are left-closed and the final one includes the
  maximum. A constant pooled sample uses the value plus or minus 0.5.
- `autocorrelation` sets `max_lag` to min(30, draws − 1), otherwise null.
  Lagged products of within-chain deviations from the chain mean use the
  lag-zero sum of squares as denominator. For a constant chain only lag
  zero is one and the rest are zero. The panel flags the constant series.
- The SVG path must be local and new. Each outcome or parameter name must
  be valid XML text with 1 to 80 characters. Missing chains, excessive
  trace size, unrepresentable axes and path conflicts fail without
  replacement. See [Chapter 13](../../examples/mma13p2bayesgibbs/diagnostics.md)
  for a checked export.

## Partial-linear treatment adjustment

`dml linear y controls, treat(d) [folds(n) alpha(number) robust seed(n) noconstant]`
returns CLI-v1 `DmlRegressionResult`. Use unweighted finite complete rows,
numeric controls and an exactly binary treatment with both groups present.
Keep source order. Splits always follow complete-case selection.

- `outcome`, `controls`, `treatment_variable`, `observation_count`,
  `count_treated`, `count_control` and `sample` describe the fitted rows.
  `folds`, `seed`, `alpha` and `include_intercept` record the split and
  common penalty for both nuisance regressions. Defaults are 5, 0, 1 and
  true. `split_rng` identifies the 32-bit seeded permutation.
- `coefficients` contains one `ATE` with the pooled partial-linear slope,
  `standard_error`, `statistic` and `p_value`. The final stage always
  excludes an intercept. `covariance` is `nonrobust` or `robust`.
  `covariance_method` is `residual_classical` or `residual_hc1`.
  Both use Student t, `df_residual` of N−1 and 95% endpoints `lci` and
  `uci`. A zero SE leaves test and endpoints null. Interpreting the slope
  as the average treatment effect requires additional assumptions.
- `diagnostics` lists per-fold validation counts, treated counts, selected
  slope counts, sweeps and maximum relative optimality errors. The CLI
  omits row assignments and individual predictions. `outcome_rmse` and
  `treatment_rmse` use held-out residuals. `raw_min`, `raw_max`,
  `raw_mean`, `clipped_min`, `clipped_max`, `clipped_mean` and `outside`
  summarize the treatment fits. `one_arm_training_folds` counts training
  samples containing only one group. `estat dml` returns an 18-row
  `TableResult`. The fit does not install a prediction or hypothesis
  testing model.
- The solver rejects nonpositive penalties, fewer than two or more than
  N folds, nonconvergence, excessive work and treatment residual RMSE
  below 10⁻⁵. See `help dml` for bounds and the
  [NSW replay](../../examples/mma25p3extra/dml.md) for interpretation.

## Paired treatment adjustment

`drdid y [covariates], treat(d) post(t) [method(or|ipw|aipw) robust bootstrap(n) seed(n)]`
returns CLI-v1 `DrDidRegressionResult`. Declare a two-period panel first.
The treatment indicator denotes group membership at both dates.
Use distinct roles except that a binary time key can double as post.

- `method` defaults to `aipw`. The fitted panel keys, outcome, treatment,
  post and baseline covariates identify the design. `candidate_group_count`
  includes incomplete units. `group_count` counts retained pairs and
  `observation_count` counts both rows per pair. `treated_units`,
  `control_units`, `dropped_covariate_units`, `sample` and `notes` describe
  the selection. The CLI omits unit identifiers and individual influences.
- The only element of `coefficients` is `ATT`. It includes `value`,
  `standard_error`, normal `statistic`, two-sided `p_value`, and 95%
  endpoints also available as `lci` and `uci`. Zero scale leaves the test
  and endpoints null. `analytic` always contains the unit influence result.
  Legacy `covariance` values `nonrobust` and `robust` both refer to
  `covariance_method` of `paired_unit_influence`. The assumption of
  independent sampling applies at the person level.
- With `bootstrap` the covariance label is `bootstrap` and
  `covariance_method` is `paired_refit_iqr`. `bootstrap` then contains
  `replications`, `seed`, `rng`, ordered `estimates`, `mean`, sample
  `standard_deviation`, IQR-based `standard_error` and `radius`. The
  primary interval adds and subtracts this absolute-deviation radius.
  With 2–5,000 draws the limit is 100 million units × parameters squared
  across draws, counting the intercept. A single fit permits 20 million.
  Inputs also obey limits of 100,000 rows and 32 covariates.
- `overlap` is null for OR. Weighted methods include logit `iterations`,
  propensity `minimum`, `maximum`, `mean`, `trim_level`, `trimmed_controls`,
  `control_weight_sum`, `effective_controls`, `largest_control_share` and
  `extreme_scores`. Controls at or above 0.995 have zero odds weight.
  `estat drdid` returns a two-column `TableResult` with three rows for OR
  and eleven for IPW or AIPW. Treat the common-support row as an
  extreme-score warning only. See the [worked example](../../examples/mma25p1treatment/drdid.md).
  Hypothesis, prediction and storage commands are unsupported for this fit.

## Resampled matching comparisons

[`bootstrap y treatment xvars, model(psmatch)`](../commands/psmatch.md#iid-resampling)
returns CLI-v1 `PsMatchBootstrapResult`. Its `estimator` is
`iid_pairs_matching_descriptive`. The report supplies `outcome`, `treatment`,
ordered `predictors`, `candidate_rows`, `complete_indices`, `common_support`,
decimal string `seed`, `rng`, `replications`, `draw_index_base` (0),
`sd_denominator` (B−1) and `quantile_method` (`type_7`).

`original_scores` follows the joint complete sample. `original_blocks` is
the aligned array of one-based pre-restriction block IDs for strata and
null otherwise. `original_logit` and each non-null `refitted_logit` have
intercept-first `coefficients`, `log_likelihood`, `iterations`,
`max_abs_scaled_score` and `max_abs_scaled_newton_step`.

Each `comparisons` entry has a `method` in the same format as `PsMatchResult`,
a `fixed_scores_and_blocks` flag for strata, an `original` measurement and
descriptive `equal_treated` and `pair_frequency` distributions. Each
distribution gives `mean`, `bias`, `sample_sd`, `original_over_sd` (null
for zero SD), `p025` and `p975`. These percentiles carry no coverage claim.

`draws` is in replication order. Map `indices[j]` to active row
`complete_indices[indices[j]]` for each sampled position. `refitted_logit`
is null for strata-only requests. `measurements` follows the same order as
`comparisons`. Each measurement, including `original`, has `selected_treated`,
`selected_controls`, `matched_treated`, `matched_controls`, `pairs` and the
scalar differences `equal_treated` and `pair_frequency`. All `pair_frequency`
fields are null outside radius matching. Repeated indices count separately.

## Propensity score balance

[`psbalance treatment score covariates [, blocks(#) alpha(#) comsup detail]`](../commands/psbalance.md)
returns CLI-v1 `PsBalanceResult`. The report is read-only and independent of
retained estimates. `treatment`, `score`, ordered `covariates` and `detail`
identify the request. `candidate_rows` counts active rows. `complete_indices`
maps joint finite cases to zero-based active positions. The aligned
`block_by_observation` gives one-based final interval IDs or null outside
the treated range when `common_support` is true. `treated_minimum` and
`treated_maximum` give the closed range. `controls` and `treated` count
rows used after restriction.

`initial_blocks`, `alpha`, `final_intervals` (including empty intervals)
and `splits` describe the adaptive grid. Each split reports `lower`, `upper`,
`midpoint` and the parent score test's `p_value`. `blocks` lists occupied
intervals in order. Each has `index`, effective `lower`, grid `upper`, counts,
a `score` comparison and `covariates` comparisons in request order. Use
the last occupied index to compare with historical maximum block IDs.

Each comparison has `control_mean`, `treated_mean`, treated minus control
`difference`, `status`, `standard_error`, `statistic`, `df`, `p_value` and
`rejected`. Only `tested` has populated inference fields. `missing_arm`
omits the absent mean and difference via nulls. `insufficient` reports
a singleton arm and `no_within_variation` a zero pooled variance. Both
preserve the difference. `detail` affects terminal output only.

`summary` contains `mean`, sample `variance` and `standard_deviation`,
standardized population `skewness` and non-excess `kurtosis` (both null
at zero variance), up to four sorted `smallest` and `largest` values and
`percentiles` aligned with `type_2`. For integer rank `n*p/100` average
the adjacent order statistics at ranks `r` and `r+1`. Otherwise take the
ceiling rank. This convention is specific to the score report.

## Binary logit/probit marginal effects and discrete changes

`logit y x1 ... [, robust cluster(group) noconstant]` fits an unweighted
Bernoulli logit model.
Outcome/predictor columns must be numeric. SQL NULL/nonfinite model values are
excluded together; the retained outcome must contain both exact 0/1 classes.
Other finite outcome values are errors, not silently recoded. Parameter order is
intercept first (if included), then declared predictor columns; names are unique.
A new fit attempt clears prior estimation state even if validation/estimation fails,
without changing data/labels. `robust` and `cluster` are mutually exclusive.

CLI-v1 `BinaryLogitResult` includes `estimator: "logit"`, outcome/predictors,
intercept/N/event counts, `sample` with exact retained indices, `coefficients`,
`covariance_matrix`, log/null likelihoods, LR statistic/df/p/reference and McFadden
pseudo-R². Default covariance is `model_based_fisher_information`, with **no N-K scaling**.
Each coefficient has `name`, `value`, `standard_error`, normal `statistic`/`p_value`
and `confidence_lower`/`confidence_upper`; `confidence_level` is fixed at 95.
`reference_distribution` is `asymptotic_standard_normal`, not Student t. The LR
reference is asymptotic chi-square: estimated constant-probability null with an
intercept, otherwise probability 0.5; intercept-only fits have df 0 and null LR p.

With `, robust`, `covariance` is `robust_sandwich_n_over_n_minus_1`: the
unclustered sandwich of individual scores with converged observed-information
bread and **N/(N-1)** scaling, not OLS HC1's N/(N-K). Logit's observed and Fisher
information coincide. Coefficients, sample, likelihoods and predictions are
unchanged; normal coefficient and conditional-X delta-AME inference use the
selected covariance. `likelihood_ratio_p_value` and
`likelihood_ratio_reference_distribution` are **null** for robust fits: LR/df
and pseudo-R² remain descriptive, not robust LR inference. Survey inference
and weights remain unsupported.

With `, cluster(group)`, `covariance` is `cluster_sandwich_g_over_g_minus_1`:
sum individual scores within group before outer products and apply G/(G-1),
without the linear-regression (N-1)/(N-K) factor. The same converged-information
bread and normal coefficient/conditional-X delta-AME inference apply, not G-1
Student t. Clusters must be independent; few/imbalanced clusters can give poor
coverage. At least two retained groups are required, not an adequacy guarantee.
Fit/margins JSON includes additive `cluster: {variable, group_count}` metadata;
`cluster` is null for classical/unclustered fits. LR p/reference remain null for
clustered fits. The retained sample also owns its aligned `cluster_groups` keys.
Numeric, text and boolean IDs are supported, with NULL/nonfinite cluster IDs
jointly excluded before outcome-domain validation. Wide integer/Decimal identity
is exact; floating -0/+0 share a group. Keys are opaque within their typed source
column, not a new cross-type equality or prediction requirement. Group edits do
not redefine retained margins, and current-data prediction needs only predictors.
No multiway, random-effects, survey or small-cluster t inference is implied.

Robust/clustered fits also include additive `omnibus_wald` metadata testing
`all_non_intercept_coefficients_zero`: W = b_s' V_ss^-1 b_s using the selected
covariance, `degrees_of_freedom` q equal to the number of declared predictor
columns, and `reference_distribution: "asymptotic_chi_square"` (not F).
Without an intercept every coefficient is tested. Classical fits return
`omnibus_wald: null` and retain their existing LR inference. This is not a
conditional-mean specification test.

After a retained logit or probit fit, `test <linear restrictions>` evaluates
general affine restrictions with that fit's selected model-based, robust or
one-way clustered covariance. It returns the existing `TestResult` shape with
`statistic` as Wald chi-square, `df` equal to the number of restrictions,
`df_residual: null`, and `is_chi2: true`. This is asymptotic inference, with no
few-cluster reference correction. Restrictions use the retained coefficients
and covariance even if the active data later change. `lincom` remains
unsupported after these binary fits.

After a retained Poisson or NB2 fit, `test <linear restrictions>` uses the same
`TestResult` shape and asymptotic chi-square reference with the selected fit
covariance. Restrictions apply to retained mean coefficients. For NB2 the test
uses the mean block of the full joint beta/lnalpha covariance; `lnalpha` is not
a mean restriction. Clustered tests have no few-cluster reference correction.
`lincom <affine expression>` after a count fit uses the selected covariance for
an estimate, standard error, z statistic, two-sided normal p-value and 95%
normal interval. `LincomResult.df_residual` is null. NB2 uses the mean block of
its full joint beta/lnalpha covariance. Current-data edits do not refit the
model.

If no slopes exist (stats API), q >= G for a clustered fit, or the slope
correlation covariance is numerically singular, the fitted model remains usable
but Wald `statistic`, `p_value` and `reference_distribution` are null.
`unavailable_reason` is respectively `no_non_intercept_coefficients`,
`insufficient_cluster_rank` or `singular_slope_covariance`; nonrepresentable
W/tail inference gives `nonfinite_wald_inference`. Requested q is retained;
no pseudoinverse, reduced-q test or small-cluster F reference is substituted.
Rank decisions use the slope correlation matrix and the existing inverse's
1e-12 pivot threshold, not raw predictor units. This guard does not guarantee
reliable inference for nearly singular covariance or few/imbalanced clusters.

Only successful finite, numerically identified fits produce results. `converged`,
`iterations` (information evaluations), `convergence_coordinate_system:
"unit_column_norm"`, `convergence_absolute_tolerance: 1e-10` and final
`max_abs_scaled_score`/`max_abs_scaled_newton_step` expose the stopping contract.
Both the score and **full undamped** normalized Newton step must meet the absolute
bound. Both binary families sum the score with compensation so that repeated
small residuals are retained when contributions of opposite signs cancel.
The default limit is 100 information evaluations. After 50 unsuccessful
line-search candidates, logit alone can try one smaller fraction
`log1p(D)/D`, where `D` is the maximum absolute proposed change of the
linear index. Along a step of length `t`, logit information weights increase
by a factor of at most `exp(tD)` since the log-weight derivative with respect
to the index is between −1 and 1. Integrating that curvature bound gives the
fallback fraction. The candidate must still pass the same finite likelihood
improvement check. Its size never substitutes for the full step in the
convergence test. A flat likelihood or
small score alone cannot certify a finite MLE under separation. This is not an
analytic separation classifier: numerical singularity, insufficient resolution,
backtracking failure and iteration exhaustion are explicit errors. Extreme finite
models can fail these conservative numerical bounds. Training probability/weight
arrays are not added to the public CLI envelope.

After logit, `predict name, pr` appends stable sigmoid probabilities and `, xb`
appends linear indices on **current** predictor rows, without the outcome. Bare
`predict` deliberately keeps the existing xb default. Missing/nonfinite predictors
or an unrepresentable index yield NULL. The canonical staging path preserves
order, labels, row count and fit; target/type/required-column failures do not publish
an output column. `PredictionResult` retains its existing metadata-only shape.
Use head/tail/export to inspect or persist values. `predict name, pr se` appends
current-row probability delta-method standard errors; `predict name, pr interval
[level(95)]` appends probabilities and transformed latent-index confidence
bounds. Residuals and other prediction forms are not installed after logit. See
`help predict` for the covariance and interval contract.

`estat margins` returns `LogitMarginalEffectsResult` with `estimator: "logit"`,
`effect: "average_continuous_predictor_column_derivative"` for additive
designs, and `effect: "average_original_continuous_variable_derivative"` when
the design includes two-way products,
`sample: "retained_estimation_design"`, N and ordered `effects` (the same normal
inference fields as coefficients). It averages
`p_i*(1-p_i) * d eta_i/dx` over the retained design. `uncertainty:
"conditional_on_observed_design_delta_method"` includes the full intercept/slopes'
covariance through the delta gradient, **not** sampling uncertainty in the
covariate distribution. Current-data changes do not redefine the estimand or
rescan/refit the model. For `c.x#c.z`, source-variable derivatives apply the
product rule and retain the interaction coefficient in the full delta gradient.
These derivatives are not discrete changes. `lincom` uses the retained binary covariance for affine combinations on
the linear index, with normal z inference and no residual degrees of freedom;
it does not produce odds ratios or probability effects. `test` uses the binary
Wald chi-square contract above rather than linear Student-t/F inference.

After an additive factor design, the result includes only original continuous
predictor terms; expanded factor dummy columns are not reported as derivatives.
Each continuous effect is evaluated at every retained row with that row's
factor levels and other covariates unchanged. The full gradient still includes
all factor coefficients and their covariance. A factor-only design fails
because it has no continuous predictor. Continuous interactions report effects
for original source variables; discrete changes can also change an exact 0/1
original input and rebuild its product columns. For `i.group##c.x`, the derivative includes the group-specific slope adjustment on each retained row.

When one numeric source is used both as a factor and as a continuous input,
prediction still uses both encodings. Binary margins that would change or
differentiate that source fail because the two encodings cannot vary independently.

`estat margins, discrete(variable)` after either family returns
`BinaryDiscreteChangeResult`. It accepts one retained original numeric source
with exactly both 0 and 1 represented, including when it appears in continuous
products or products with treatment-coded indicators. Expanded factor dummy columns are
not selectable. For each retained row it changes the source to 0 and 1,
rebuilds every product involving it, leaves all other source values and factor
levels fixed, and averages
`Pr(y=1|X, variable=1) - Pr(y=1|X, variable=0)`. JSON identifies this as
`effect: "average_discrete_probability_change"`, names the predictor and
`from_value`/`to_value`, reports `sample: "retained_estimation_design"`, N,
selected `covariance`, optional cluster metadata, and the `effect_estimate`
normal inference object. The full delta method includes every coefficient and
covariance cross term; inference is conditional on observed X and
asymptotic-normal. `causal_interpretation` is false. Current-data edits do not
change the stored-design result. Unknown/nonbinary/single-level predictors and
calls without a retained logit/probit fit fail without changing the fit. This
is a numeric binary probability-contrast slice; `factor(variable)` provides
the separate retained-category method described below. Multiway/weighted inference and causal effects remain unsupported. Independent
synthetic R references for additive and continuous-product designs are in
[`examples/binary-discrete-change`](../../examples/binary-discrete-change/README.md)
and
[`examples/binary-interaction-discrete-change`](../../examples/binary-interaction-discrete-change/README.md).

`estat margins, factor(variable)` returns `BinaryFactorContrastsResult` after a
logit/probit fit with the named retained factor. It reports an average fitted
probability difference for each other level against the fit-time omitted
reference; for `noconstant`, it uses the first sorted retained level. Each
contrast sets the factor on each retained row and rebuilds every affected
product while keeping the other source values fixed. Current-data edits
do not rescan or change the estimand.

The full contrast gradient uses the fitted model-based, row-robust or one-way
cluster covariance, including coefficient cross terms. Output includes ordered
`contrasts` with level labels and normal-inference `effect` estimates,
`baseline_level`, `sample: "retained_estimation_design"`, covariance metadata,
N, and `causal_interpretation: false`. Inference is conditional on observed X
with a two-sided asymptotic-normal z test and 95% interval. Higher-order interactions,
weighted/multiway inference and simultaneous intervals are unsupported. A
missing fit, absent factor, malformed design or unavailable variance fails
without mutating the fit. See the independent synthetic reference in
[`examples/binary-factor-design`](../../examples/binary-factor-design/README.md).

`probit y x1 ... [, robust cluster(group) noconstant]` shares the contract with these
family deltas. The engine fits Newton steps against the per-observation observed
information with a per-iteration Fisher fallback, and the default covariance is
`model_based_observed_information` (inverse observed information at the
converged fit from the converged QR), not the logit's Fisher matrix. Robust
fits use that observed-information inverse as sandwich bread, not Fisher or
penultimate-iterate information; their covariance label and null LR-inference
fields follow the robust contract above. CLI-v1
returns `BinaryProbitResult` (`estimator: "probit"`, same field layout, same
convergence fields) and `ProbitMarginalEffectsResult` after `estat margins`
(`estimator: "probit"`; margins average `phi(eta_i) * d eta_i/dx` over the
retained design, using `effect: "average_continuous_predictor_column_derivative"`
for additive designs and `effect: "average_original_continuous_variable_derivative"`
when the design includes two-way products).
`predict ... , pr` computes probabilities with the same
registered `tabdat_gauss_phi` Gaussian function the fit used, keeping SQL
probabilities bit-identical to engine probabilities under the same index; `, xb`
appends the finite linear index, and unsupported predict forms fail with the
probit wording. Continuous `estat margins` returns
`ProbitMarginalEffectsResult`; `discrete()` returns the shared
`BinaryDiscreteChangeResult`, while `factor()` returns
`BinaryFactorContrastsResult`. With no supported binary/Poisson/NB2 fit, bare
`estat margins` keeps the established prior-logit message.

See the [exact fishing-mode contract and R reference](../../examples/mma14p1binary/README.md).
See [survey binary regression](#survey-binary-regression) for probability weights.
Other weights, multiway binary inference and broader
interaction semantics remain required work where applicable. The bounded Figure14.1 SVG
workflow below does not complete broader illustration graphics.

## Bounded joint Gaussian Heckman maximum likelihood

The bare `heckman y xvars, selectdep(d) select(zvars) [noconstant]` command fits
the joint unweighted IID Gaussian sample-selection likelihood. It models
`d = 1[z'gamma + u > 0]` and `y* = x'beta + v`, with standard-normal `u`,
Gaussian `v` of scale `sigma`, and correlation `rho`. The outcome and selection
designs may differ; `noconstant` applies to both.

Selection eligibility first requires finite exact-binary `d` and finite
selection regressors. A selected observation also needs finite outcome and
outcome regressors; an invalid selected observation leaves both samples. Missing
outcome-only fields on unselected observations are ignored. Ordered original
positions are retained for the full selection sample and selected outcome
subset. Fitting does not mutate data or labels, and a failed fit clears stale
estimation state.

CLI-v1 **HeckmanMlResult** exposes estimator/method/distribution, both equation
designs and samples, the exact selected-subset identities, estimates, the full
joint inverse observed-information `covariance_matrix` and its named parameter
order, joint and same-sample independent likelihoods, the one-df `rho=0` LR,
transformed `sigma`/`rho` and delta-method `lambda` inference, and optimizer
convergence diagnostics. Covariance order is `[outcome coefficients, selection
coefficients, lnsigma, athrho]`; the correction is 1. Coefficient intervals use
the asymptotic normal 95% quantiles. The JSON `identification_warning` is set when there is no
excluded selection predictor; exclusion validity remains a user assumption.
Both batch and script JSON execution support the bare ML result.

The start uses the bounded explicit two-step result. A fit requires both
selection classes, finite likelihood evaluations, full-rank designs, strict
optimizer convergence, and positive-definite full observed information. It
rejects robust/cluster covariance, weights, factor expansions and unsupported
prediction options; it does not clip `rho` or use a pseudoinverse. Limits are
10,000 eligible rows, 32 parameters per equation, 66 joint parameters, and
200,000,000 bounded likelihood-work units.

BFGS is followed by up to four safeguarded Newton corrections within
the total iteration limit. At the accepted point, `optimizer.max_abs_scaled_score`
is the largest absolute component of the gradient of the **mean** log
likelihood in scaled coordinates. `max_abs_scaled_step` is the largest
remaining Newton correction in those coordinates divided componentwise by
one plus the absolute coordinate. Both must be at most 1e-11. The
covariance uses the analytic observed information of the **summed** log
likelihood at that same point. One joint score and information pass
costs 1 + k score evaluations for k joint parameters. Line searches count
against the same 512-evaluation budget.

On the modeled scale, the five point options are `xb`, `pr`, `mills`, `ycond` and
`yexpected`: `x'b`, `Phi(z'gamma)`, `phi/Phi`,
`x'b + rho*sigma*phi/Phi`, and `Phi*x'b + rho*sigma*phi`, respectively. Current
`y` and `d` are not required. Prediction uncertainty, general nonlinear tests,
causal identification and a generic two-part estimator remain unsupported.

After either estimator, `predict target, expcond` and `predict target, expall` use both
current designs. With a natural-log outcome L and selection index q,
`expall` returns E[D exp(L)] = exp(Xβ + σ²/2) Φ(q + ρσ). `expcond`
divides that value by Φ(q) for the selected mean. Expectations condition
on X and Z. Use `expall` when nonparticipants contribute zero in level
units. The outcome transformation is explicit. `predict variable, sigma`
repeats the positive latent disturbance scale even if the current
predictors are unavailable. All three modes use the unchanged dataset-only
`PredictionResult`. They require an owned Heckman fit and do not take
auxiliary options. A nonfinite or unrepresentable positive projection
fails before publishing the column. See [the derivation and
independent integration](../../examples/mma16p3selection/levels.md).

The independently checked RAND source workflow is
[documented here](../../examples/mma16p3selection/README.md). Its two equations
have no excluded predictor, so identification depends on Gaussian functional
form and may be weak. Estimates are latent-mean associations, not causal effects.

## Explicit Heckman two-step selection

`heckman y xvars, selectdep(d) select(zvars) twostep [noconstant]` requires
at least one predictor per equation and exact numeric0/1 selection. It fits a
probit on the full eligible selection sample, then selected-sample OLS with the
generated inverse Mills regressor. It is distinct from the default joint ML
method above. Explicit two-step failures clear stale estimation but leave
data/labels intact.
Both equations share the CLI intercept option. Selection eligibility requires
finite d/Z; selected units additionally need finite y/X and are excluded from
BOTH stages if invalid. Unselected outcome-only missing values are ignored.

CLI-v1 **HeckmanTwoStepResult** has `estimator: heckman`, `method: twostep`,
`observation_count` for all eligible units, `selected_count`, `unselected_count`,
`selection_sample` and `selected_sample` original-row identities, outcome
`coefficients`/`covariance_matrix` (location then `mills_coefficient`=alpha),
`selection_coefficients`/`selection_covariance_matrix` with separately named
orders, predictors/outcomes, sigma/rho moment points and selected `outcome_sse`.
Selection covariance is inverse observed probit information. Outcome covariance
is the conventional generated-regressor correction, not ordinary/HC OLS;
correction1/normal95, no residual-DF multiplier. `covariance_blocks` explicitly
withholds cross-equation inference; `scale_correlation_inference: points_only`.
`joint_log_likelihood` is null; `selection_log_likelihood` is first-stage ONLY.
Selection iterations/score/step and scaled outcome normal-equation diagnostics
are separately named, not pooled joint-ML convergence. No clipping, pseudoinverse
or fabricated sigma/rho SEs, joint LR or cross-equation restrictions.

`excluded_selection_predictors` is a nominal name comparison, not validity.
Absent exclusions produce `identification_warning` in JSON and a text warning:
Gaussian functional-form identification may be weak. No causal claim is implied.
The original author200-row comparison has no excluded predictor.

Current `PredictionResult` keeps its existing dataset-only shape. xb needs only
outcome X, pr/Mills only selection Z and ycond/yexpected both. Current
y/d are unused. These five options give X beta, Phi, phi/Phi,
X beta+alpha*phi/Phi and
Phi*X beta+alpha*phi, respectively. The last is zero-filled contribution, not
imputation/Tobit/count mean. The `expcond`, `expall` and `sigma` options
use the two-step estimates in the same [original-scale
formulas](../../examples/mma16p3selection/levels.md) as ML.
Relevant missing/nonfinite values give NULL;
nonrepresented Mills/numerical failure aborts before typed atomic publication.
Failure preserves fit/data/labels. At most10000 current rows. Auxiliary options,
margins and generic tests/lincom remain unsupported. Named reports retain
both stages with separate covariance blocks. Model limits:
10000 eligible rows,32 parameters/stage including Mills/intercepts,
N*q²+N_selected*p²<=20million, more rows than stage parameters, full rank,
positive corrected covariance, abs(rho)<1 and relative sigma>1e-12 (selected
outcome range with intercept, max(abs(y)) otherwise).

The owned `heckman_two_step_fit` state remains distinct from legacy `heckman`
placeholder serialization, both family Heckman and neither an OLS linear state.
See [source/method/evidence notes](../../examples/mma16p1tobit/heckman.md).
The original-source and closed-form actual-script audits, reverse-consumer
checks and independent frozen-source integration review validate this bounded
§16.2.1 workflow, not whole-Chapter16 coverage or platform certification.

## Bounded lower-truncated Gaussian regression

`truncreg y xvars, ll(number) [noconstant]` fits unweighted IID homoskedastic
Gaussian density CONDITIONAL on Y*>known fixed lower. Select joint finite y/X
first; every retained y must be strictly above the limit or execution fails.
At/below-limit values are never censored, clipped or silently dropped. Exact
original sample indices/candidate/drop counts are owned, with no data mutation.
CLI needs at least one predictor; kernel/API intercept-only support is separate.
Upper/two-sided/variable limits, robust/cluster/weights/factors/general tests/
lincom/named storage are not admitted. New serialized TruncregCommand requests
reject unknown fields; inference options cannot silently be discarded as IID.
Bounds: N<=10000,K1..32,N>K+1,
N*(K+1)^2<=10000000; prediction current rows<=10000.

CLI-v1 **TruncatedGaussianResult** has `estimator: truncreg`, `outcome`,
`predictors`, `include_intercept`, `lower_limit`, `observation_count`, `sample`,
normal95 `coefficients` and `scale`. `covariance_matrix` is FULL model-based
inverse observed beta/lnsigma information with correction1; names/order are
location coefficients then lnsigma. Scale has delta SE/log-SE and strictly
positive exponentiated log-Wald95 endpoints; no sigma=0 test. `log_likelihood`
uses Gaussian density divided by population retention probability. Null refits
intercept+scale on the SAME sample/bound, or fixed-zero location+scale without a
constant. LR df counts slopes; intercept-only API has no LR p-value. Convergence
metadata explicitly uses RMS-X/effective-response canonical eta=beta/sigma^2,
precision=1/sigma^2, per-observation score and relative step, tolerance1e-10.
These certificate values must not be equated to raw beta/logsigma R diagnostics.
`mean_conditional_derivative`/gradient are retained-X summaries for effects.

**TruncatedGaussianMarginalEffectsResult** (`estat margins`) reports continuous
conditional-truncated-mean effects, retained N/lower and full joint beta/lnsigma
delta/normal95 uncertainty conditional on retained design, correction1. It does
not reread edited/dropped current inputs or claim discrete/causal effects.

Current **PredictionResult** has metadata only: xb=latent X beta; pr=POPULATION
P(Y*>lower|X), not probability1 conditional on observation; mean=conditional
E[Y*|Y*>lower,X], not Tobit censored/count mean. The generic mean option retains
its existing `PredictKind::TobitMean` wire tag, with semantics resolved by the
owned fitted family; existing Tobit wire behavior is unchanged. Current X only,
never y; missing/nonfinite X gives NULL. xb/pr do not require an unnecessary Mills
division. Schema/target/numerical/auxiliary-option failures leave fit/data/labels
intact and publish no column. Failed new supported fits clear stale estimation,
not data. Owned state tag is `truncated_gaussian_fit`, family
`truncated_gaussian`, distinct from preserved legacy/owned Tobit tags.

Focused/original-source/script checks, independent kernel/integration source
reviews and local workspace gates pass:1515 tests/two pre-existing ignored across
264 current artifacts, all-target Clippy and doctests. Reviewers did not execute
tests. This is not other-platform/release certification. See the
[source-intended workflow/reference](../../examples/mma16p1tobit/truncreg.md),
not a historical coefficient/table or whole-Chapter16 certification.

## Survival declarations

`stset time [, failure(d) enter(start) id(subject)]` returns `StsetResult`.
`fail(d=1)` and `failure(d=1)` accept the same binary event column. With
no event column every exit is an event. All roles must be distinct.
`declaration` holds `time_variable` and optional `entry_variable`,
`failure_variable` and `id_variable`. `summary` gives zero-based sample
indices in current order, complete interval and subject counts, subjects
with multiple records, gaps, failures, distinct failure times, earliest
entry, latest exit and total time at risk. The sample has no weights
or clusters. Unset roles are null. `stset` alone rechecks the current
rows. With no declaration or after `stset, clear` both objects are null.

Exclude rows with missing or nonfinite numeric entry, exit or event.
Require 1 to 10,000 complete intervals with `0 <= start < time`, exact
binary events and finite total exposure. Missing entry columns default
to zero. If `id()` is set, each complete row needs a nonmissing numeric,
text or Boolean key. Sort private copies of each subject's intervals
to reject overlap and count gaps. Adjacent intervals are allowed and
repeated events count separately. Without a key each row is one subject.

The declaration stores only column roles. `status` includes them as
`dataset.survival_metadata` when set. Renaming follows roles, dropping a
role clears the settings, and a table switch restores its own declaration.
New loads and newly materialized SQL tables start undeclared. Setting,
showing and clearing preserve the data and estimates. Failed replacement
preserves the old roles. A failed estimation attempt clears stale inference.

`stcox [xvars]` and `streg [xvars], dist(name)` without `failure()` recheck
the declared rows before model-specific exclusions. The fit needs at
least one failure. Explicit time and `failure()` bypass settings. Use
`cluster()` on `stcox` or exponential `streg` for a grouped sandwich.
Parametric fits require
a declaration without `enter()`. With no event role the result adds
`all_failures: true` and the display label `(all exits)`. A retained Cox
fit with that flag always uses one for martingale residuals, including
after changes to the declaration. See the [worked comparisons](../../examples/mma17p2kmextra/declared.md).

## Survival time and subject summaries

`stsum [, by(group)]` returns `StsumResult` with the current declaration,
summary, optional group variable, pooled total and optional group rows.
Each row gives the group label, subjects, intervals, failures, time at risk,
incidence rate per time unit and the first crossing of survival at 0.75,
0.50 and 0.25 (`p25`, `p50`, `p75`). Unattained quartiles are null.
The total has a null group label. Grouping and first-event history checks
follow `sts list`. Total rates and quartiles are computed on the pooled
records. No degrees-of-freedom adjustment or quantile inference is applied.

`stdescribe` and `stdes` return `StdescribeResult`. Its `per_subject`
record gives the mean, minimum, ordinary median and maximum of record
count, first entry, final exit, total observed time, failure count and
gap time among subjects with gaps. The last distribution is null if
there are none. Counts of subjects with gaps and total gap time are
also included. Recurrent failures are allowed here. Neither command
changes data or replaces an estimator. See the [MMA replays](../../examples/mma17p2kmextra/summary.md).

## Nonparametric survival tables and columns

`sts list [, survival | failure | na] [by(group) level(95)]` returns
`StsListResult` with the current declaration, summary, selected curve,
confidence level, group variable and one table per group. `cumhaz` is
an alias for `na`. Each distinct exit has a row with time, number at
risk, failures, censors, continuations, hazard increment, value, standard
error, lower and upper bounds. Tables use the text ordering of exact keys
and rows use increasing time. Without grouping the sole group key is null.
Group keys must be complete on eligible rows and constant per subject.

`sts generate name = statistic [, by(group) level(95)]` and its `gen`
alias return `StsGenerateResult` including the measure, new dataset,
summary, group count and nonmissing count. `s`, `f` and `na` estimate
survival, failure probability and cumulative hazard. Wrap any in `se()`,
`lb()` or `ub()` for pointwise uncertainty. `h` is the jump d/n at each
exact exit. The column holds group estimates through each eligible exit
in original order. Excluded rows are null. Existing targets fail.

Both actions rebuild the risk sets without changing retained estimates.
These are first-event curves. Where `id()` is declared, touching intervals
are continuations, and observation after a failure is an error. A gap
counts as an end of observation and later re-entry. All-censor samples
yield constant curves. Survival of zero has null SE and limits, as does
the corresponding failure probability. See the [MMA example and audit](../../examples/mma17p2kmextra/sts.md).

## Survival plots

`sts graph [, survival | failure | na] [by(group) ci level(95)]`
returns `StsGraphResult`. Its `estimates` object has the complete
`StsListResult` for the chosen curve and level, even without displayed
limits. `confidence` controls the display. `gwood` requests Kaplan–Meier
limits and `cna` selects cumulative hazard with limits. `level()` requires
limits. Use at most one of `ci`, `gwood` and `cna`.

`times` contains the horizontal ticks. `groups` follows table order with
`label`, first entry `origin` and a parallel `at_risk` count vector.
Count entries at zero for the first tick and intervals covering t in
(entry, exit] thereafter. Each curve stops at its own last exit. The
display includes `title`, `xtitle`, `ytitle` and `y_max`. Up to eight
groups are allowed. Width and height refer to plot cells for `terminal`
or pixels for `svg`. `path` is null unless `saving("file.svg") noopen`
selects SVG. Publication uses the same no-overwrite rule as other plots.
Data, declaration and retained model are unchanged on success or failure.
See the [examples and audit](../../examples/mma17p4duration/graphs.md).

## Equality of survivor functions

`sts test group [, logrank | wilcoxon | tware | peto] [strata(variable)]`
returns `StsTestResult`. The default is log-rank. `by` is the comparison
variable and `strata` the optional fixed stratification key. `stratum_keys`
lists observed exact keys in text order or is empty without stratification.
`groups` supplies ordered labels and subject and interval counts. The current
`declaration` and `summary` record all eligible histories.

In `statistics`, `observed` and `expected` are unweighted counts, `score`
is the selected weighted sum of differences, and `covariance` is the full
group-by-group conditional covariance. All arrays use group order. The
result records `method`, `strata_count` (one when pooled), `failure_times`
and `informative_times` counted within each stratum. `chi_square`, `df`
and `p_value` describe a joint test with groups minus one degrees of
freedom. Ties use sampling without replacement. Nonidentifiable contrasts
fail. The command preserves the retained model and data. See the
[assumptions and independent checks](../../examples/mma17p4duration/tests.md).

## Cox baseline predictions

`stcox time [xvars], failure(event) [enter(start)] [strata(group)] [breslow | efron | exactp] [robust | cluster(group)] [kp] [hr | nohr]`
uses Breslow ties by default. Entry defaults to zero with independent single spells. The joint finite sample must have positive times,
exact binary events and at least one failure. Each failure knot includes censors
at that time in its risk set. The `CoxResult` owns the reference means and
baseline from this fit. `kp` also retains product-limit steps. The
[adjusted example](../../examples/mma17p4duration/cox.md) documents partial
likelihood, scale, convergence and model-based and robust slope inference.

### Tied failures

`breslow` explicitly requests the default. With `efron`, both Cox forms
set the optional command flag `efron`. The result uses `estimator=stcox_efron`,
`ties=efron`, `log_likelihood_convention=efron_tied_partial_likelihood_not_duration_density`
and `martingale_exposure=fractional_at_current_tied_failure_full_otherwise`.
At each tied event time, `log_failure_increment` records the log of the
effective jump for a failing row. All other rows use the full increment.
`cumhaz`, `survival` and `hazjump` always use the full curve, independently
of event status. `kp` uses the product-limit equation at the estimated
coefficients. The selected method applies within each stratum and to the
zero-slope null, score tests and covariance. See the
[formulas and reference calculations](../../examples/mma17p4duration/efron.md).

For discrete event times, `exactp` selects the exact conditional partial
likelihood in either form. The optional `exactp` command field is omitted
when false. Select exactly one tie flag or use the default. This method
rejects `robust` and `cluster()`. It supports delayed entry, strata and
`kp`. A single failure uses the ordinary Cox contribution. If every
subject at risk fails together, that step supplies no slope information.

The `CoxResult` sets `estimator=stcox_exactp`, `ties=exactp`,
`conditional_on_failure_count=true` and
`log_likelihood_convention=exact_conditional_partial_likelihood_given_failure_count`.
The zero-slope log likelihood sums −log choose(Y,d) within risk sets.
Observed information uses the covariance of the selected covariate sum.
The ordinary prediction convention is `baseline_method=breslow_at_exactp_coefficients`
and `martingale_exposure=full_breslow_at_exactp_coefficients`. The latter
describes a prediction residual. The conditional likelihood has its own
score. The `kp` baseline still solves the product-limit equation.

With K predictors, limit work to 5 million subset updates and 1 billion
scalar updates per evaluation. Each subset state holds 1 + K + K(K+1)/2
scalars. For zero entry, charge each stratum's rows times its largest tie
with 1 < d < Y. With delayed entry, sum Yd over those informative ties.
Predictor-free fits use log binomial coefficients directly. See the
[full design and independent checks](../../examples/mma17p4duration/exactp.md).

### Stratified Cox fits

`strata(group)` is available both with an explicit time and after `stset`.
Supply one numeric, text or Boolean key distinct from time, entry, failure
and all predictors. Missing or nonfinite keys exclude the row before
support checks. The common slopes must have full within-stratum rank.
A risk set uses only its own stratum. Entry, tied failures and censors
follow the same rules in each stratum. `cluster()` still pools a subject's
scores across strata. A level without failures has no jumps.

The optional `strata` object carries `variable`, its DuckDB `key_type`
and `levels` sorted by the exact string key. DECIMAL keys use the
unscaled integer followed by `e-` and the scale. Each level has `key`,
`observation_count`, `failure_count`, original zero-based `retained_indices`,
`baseline_reference_values`, `baseline` and optional `kp_baseline`. CLI
reports omit the corresponding pooled arrays. The reference vector is
the within-stratum mean of each retained predictor. The zero-slope null
uses the same strata. `hr` compares profiles in the same stratum. The
PH score test uses pooled transforms and counts distinct failure times
once across strata. It accumulates scores and information from local
risk sets. See [the UI example](../../examples/mma17p4duration/strata.md).

`xb` needs only current predictors. Other predictions require the
current stratum variable with its original type. A missing or nonfinite
key yields NULL. A previously unseen key on an otherwise complete row
fails the command before writing. A stratum with no failures gives zero
hazard and unit survival. Baseline-only uncertainty is computed separately
within each stratum.

### Risk intervals and cluster inference

`enter(start)` adds `entry_variable` and sets the `support` field to
`counting_process_joint_finite_then_nonnegative_entry_before_exit_exact_binary_event_or_error`.
Include entry and any cluster key in the common sample. Missing keys and
nonfinite numeric values drop their row before support checks. Every
retained row needs 0 ≤ entry < exit and an exact 0/1 event. An event at t
uses rows with entry < t ≤ exit. Covariates are fixed within each interval.
A non-event can mark a covariate change. `observation_count` and
`censored_count` count rows and non-event rows. Cluster keys identify
covariance groups and do not enforce nonoverlapping subject histories.

`cluster(group)` sets `robust` true and returns `cluster_variable`,
`cluster_count` and `covariance="clustered_full_efficient_martingale_score_sandwich"`.
It is mutually exclusive with `robust`. Numeric, text or Boolean groups
retain exact identity. Sum full martingale scores within G independent
groups before the outer product. `covariance_correction` is G/(G−1), with
G ≥ 2. The unclustered `robust` option uses N/(N−1). Both use asymptotic
normal coefficients, suppress likelihood-ratio p-values and withhold
baseline uncertainty. The joint Wald chi-square is unavailable for
K ≥ G or a singular slope covariance.

Use at most 10,000 retained rows, 64 predictors and 20 million rows times
squared predictor count. For positive entry times, also limit N times the
number of distinct failure times and the sum of at-risk counts times K²
to 20 million each. A failed fit clears stale estimates.

### Current observations

`predict out, martingale` returns the current event indicator minus
the fitted cumulative hazard at effective exposure, including the tied
exit adjustment for an Efron failure. It requires the current event to be exactly
zero or one. Clustering alone does not require the key for scoring.

With `enter(start)`, `prediction_time_convention` is
`conditional_on_entry_increments_in_open_left_closed_right_interval`.
`cumhaz`, `survival`, `kpsurvival` and `martingale` integrate from current
entry (exclusive) through current exit (inclusive). Confidence limits use
the same increments. Each retained `kp_baseline` step with a finite
local negative-log survival increment also has `log_hazard_increment`.
If all at risk fail, origin survival remains zero. Local factors allow a
later interval to have positive conditional survival. Zero-length and
reversed prediction intervals fail atomically. See the [Stanford example](../../examples/heart-cox/README.md).

`predict out, hazjump` reports the reference increment (Breslow for `exactp`) multiplied by
exp((current X − reference means)β) at an exact failure knot. Elsewhere it
is zero. This differs from the instantaneous `hazard` of a parametric fit.
`cumhaz` accumulates the fitted increments through the current time, `survival`
is exp(−H), and `kpsurvival` requires `kp`. All four read current time and X
without requiring a current event. Cumulative curves hold the last step after
the final failure. Missing or nonfinite required inputs return NULL. A finite
negative time, an existing output name, a missing column or an unrepresentable
result fails before publication. Prediction allows at most 10,000 rows.

The CLI-v1 `baseline_uncertainty` string describes inference available through
`predict`. For a predictor-free, nonrobust fit, `pointwise_via_predict_aalen_log`
enables `cumhaz` and `survival`. With `kp`,
`pointwise_via_predict_aalen_log_and_greenwood_log_log` adds `kpsurvival`.
Robust or adjusted fits retain `unavailable`. Fit rows do not acquire extra
interval fields. Add `se` for one standard-error column or `interval [level(95)]`
for point, `_lower` and `_upper` columns published together. The finite level
must be strictly between 0 and 100 with a representable positive normal critical
value. Standalone `se` uses no level. Before the first failure, zero estimated
variance gives coincident endpoints.

For d failures among Y at risk, Breslow and `exactp` predictions sum d/Y
for H and d/Y² for its variance. Efron uses the sum of reciprocals
from Y through Y−d+1 and the sum of their squares.
Use a pointwise log-H interval, transform in reverse order for exp(−H)
and multiply the SE by exp(−H) on that scale. KM uses Greenwood variance
and log-log limits. When all at risk fail the KM point is 0 with NULL SE
and endpoints. There is no jump SE, adjusted-curve inference or simultaneous
band. The [strike example](../../examples/mma17p1km/baseline.md) checks all
three estimands on their distinct scales.

## Proportional hazards checks

`estat phtest [, detail] [log | rank | km]` after a model-based Cox fit
returns `CoxPhTestResult`. The optional `detail` flag is independent of
the choice of one transform. `time_scale` is `identity` by default or
`log`, `rank` or `km`. The `method` is `breslow_time_interaction_score`,
`efron_time_interaction_score` or `exactp_time_interaction_score`.
The latter two also set `ties=efron` or `ties=exactp`. With `exactp`,
the score and information use conditional subsets throughout.
The `reference_distribution` is `asymptotic_chi_square`. The global
`statistic`, `degrees_of_freedom` and upper-tail `p_value` are accompanied
by `observation_count`, `failure_count` and `distinct_failure_times`.
`terms` appears only with `detail`, in predictor order. Each entry has
`name`, `statistic` and `p_value` for one degree of freedom.

The test uses stored information from the original risk sets. It
requires slopes, multiple failure times and identifiable interactions
for the selected transformation. It rejects robust and clustered fits.
Success and failure preserve the table and estimates. See the
[calculation and numerical evidence](../../examples/mma17p4duration/ph.md).

## Survival contrasts and joint tests

After `streg` or `stcox`, `lincom` reports a `LincomResult` using an
asymptotic normal reference and 95% confidence limits. `test` returns
`TestResult` with a joint chi-squared statistic and one degree of freedom
per independent restriction. Both use the retained covariance, including
all ancillary cross terms. A fitted intercept is `intercept` and can also
be addressed as `_cons` unless that name belongs to a predictor. Weibull
adds `lnshape`. Exponential and Weibull add `lnfrailty` when mixing
is requested. Gompertz adds `gamma` on the
natural scale. A clustered covariance requires fewer restrictions than
groups. Singular restriction systems and zero-variance combinations fail.

`lincom expression, hr` sets the optional `hazard_ratio` command flag.
It compares two PH profiles at fixed time by specifying differences in
slope columns. It requires at least one nonzero weight, with zero offset,
intercept and ancillary weights. `HazardContrastResult` reports
`log_hazard_ratio` and `hazard_ratio` with estimate, standard error,
95% limits, expression name and shared z and p-value. The log-scale test
uses `null_hazard_ratio` equal to one. `conditional_on_frailty` is true
for an inverse-Gaussian frailty fit. An `exactp` contrast has
`conditional_on_failure_count=true`. Its existing ratio fields measure
conditional failure odds for the specified profile change.
Each unrepresentable ratio-scale
quantity is null independently. These commands leave data and model
untouched on success and failure. See [UI comparisons](../../examples/mma17p4duration/ui_contrasts.md).

## Hazard ratios

On `streg` and `stcox` with predictors, `hr` displays hazard ratios.
For `stcox ..., exactp` it displays conditional odds ratios and the fit
sets `exponentiated_slope=conditional_failure_odds_ratio_within_risk_set`.
Omission or `nohr` keeps the existing coefficient report. These flags are
exclusive and take no value. The parsed `hazard_ratios` flag is omitted
when false. All four JSON result types keep `coefficients` and their
original covariance. Only requested reports add two fields.

- `hazard_ratios` lists the slopes in predictor order. Each row contains
  `name`, `value` = exp(b), delta `standard_error`,
  `statistic` and `p_value` for b = 0 and the exponentiated log-coefficient
  limits `confidence_lower` and `confidence_upper`. Each unrepresentable
  quantity becomes null independently. Intercepts, shape and frailty
  parameters stay outside this list.
- `hazard_ratio_scale` is `one_unit_at_fixed_other_predictors` or
  `one_unit_at_fixed_other_predictors_and_frailty` for exponential or
  Weibull with inverse-Gaussian frailty. Marginal predictions are unchanged.

The ratio table belongs to the returned report. The session retains the
same PH model for either display. See [four full-design checks](../../examples/mma17p4duration/hazard_ratios.md).

## Exponential proportional hazards

`streg time [xvars], failure(event) dist(exponential)` returns
`ExponentialResult` with `estimator: streg_exponential`. Omit `time` and
`failure()` after `stset`. An empty predictor list estimates a common
constant rate. `noconstant` requires predictors. `nohr` selects the default
coefficient report for all `streg` and `stcox` fits.

The fit records `time_variable`, `failure_variable`, `predictors`,
`include_intercept`, `sample`, `observation_count`, `failure_count`
and `censored_count`. `coefficients` and `covariance_parameter_names`
use PH coefficient order, intercept first when fitted. `covariance_matrix`
is the full covariance. `covariance` distinguishes observed information,
`robust` score covariance and `cluster(group)` with grouped scores. The
last two are mutually exclusive. `covariance_correction` records 1,
N/(N−1) or G/(G−1) respectively. Cluster fits include `cluster` metadata.
Normal inference uses 95% confidence limits.

`log_likelihood` is the duration density likelihood on the log scale.
`normalized_log_likelihood` adds the sum of log failure times. Both
`null_log_likelihood` and `null_normalized_log_likelihood` use the
same-sample intercept fit or a fixed zero index with `noconstant`.
`likelihood_ratio_p_value` is null for a robust covariance or no slopes.
`omnibus_wald` tests slopes only, subject to rank. `iterations`,
`max_abs_scaled_score` and `max_abs_scaled_newton_step` describe convergence.

The retained `exponential_fit` supports `predict`, `xb`, `hazard`,
`cumhaz` and `survival`. Fitted arrays are omitted from the report.
For an ordinary exponential, only the last two require current time.
Both accept zero. See the
[model, support and checks](../../examples/mma17p4duration/native_exponential.md).

### Optional inverse-Gaussian mixing

Add `frailty(invgauss)` to either exponential or Weibull. The envelope
retains its original type and estimator. The additional `frailty` field
is `inverse_gaussian_unshared_mean_one`. `inverse_gaussian_frailty`
contains `variance`, `log_variance`, delta `standard_error`,
`log_standard_error`, nullable `confidence_lower` and `confidence_upper`
from an exponentiated log-scale interval, and `null_variance`. Each
spell has an independent multiplier. Clustering exponential scores
does not share a multiplier across rows.

The exponential order becomes `ph_coefficients_then_lnfrailty`.
Weibull uses `ph_coefficients_then_lnshape_then_lnfrailty`.
`covariance_parameter_names` lists the joint order. All cross terms
enter the information inverse and the optional score sandwich.
The PH coefficient list excludes those extra parameters. Count each
additional coordinate toward P. Require N ≤ 10,000, P ≤ 64, N > P
and N P² ≤ 20,000,000. The exponential fit uses RMS-scaled predictors
and log variance. Mean score and relative Newton step must both meet
the 1e−10 bound.

Likelihoods integrate out the frailty. The same-sample slope null
re-estimates variance and any free intercept or shape. Zero null
variance suppresses LR inference. A full fit at zero variance fails.
`prediction_labels` distinguishes the conditional PH index from
population hazard, cumulative hazard and survival. In an exponential
mixture, `hazard` now requires time and equals exp(xb) at zero.
See [joint checks and prediction formulas](../../examples/mma18p1heterogeneity/duration_models.md).

## Bounded Weibull proportional hazards

`streg time xvars, failure(event) dist(weibull) [robust noconstant]` fits
unweighted entry-zero/single-spell Weibull ML. Joint finite time/event/X defines
the retained original-position sample; missing/nonfinite rows are excluded
BEFORE requiring positive times/exact binary events. At least one failure,
full-rank regular information, N<=10000, P=K+shape+[frailty]<=64, N>P and
N*P*P<=20000000 are required. No shape clipping, ridge or pseudoinverse.

PH eta=X beta, H(t)=exp(eta)*t^a, h(t)=a*exp(eta)*t^(a-1), S(t)=exp(-H), a>0.
The CLI-v1 **WeibullResult** envelope has `estimator: streg_weibull`, distribution
`weibull_proportional_hazards_entry_zero_single_spell`, time/failure names,
ordered `predictors`, intercept/robust flags, N/failure/non-event counts and
original-position `sample`. Ordered normal95 coefficients use PH beta, NOT AFT.
`shape` includes value/log_value, delta SE, log_standard_error/log_statistic/
log_p_value and exponentiated-log-Wald95 bounds; the test is shape=1 (logshape=0),
not shape=0. Nullable/unrepresentable inference does not imply exact certainty.

`covariance_matrix` is the FULL joint beta/lnshape covariance, including every
cross-shape entry; `covariance_parameter_names` appends `lnshape` and
`covariance_parameter_order` is `ph_coefficients_then_lnshape`. `covariance` is
`model_based_full_joint_observed_information` with correction1 or
`robust_full_joint_observed_information_score_sandwich` with N/(N-1). The latter
uses full independent-spell scores/bread, NOT residual-DF HC1 or clustering.
`reference_distribution` is `asymptotic_standard_normal`, confidence95, not t.
Shape=1 tests constant hazard within this family, not general model adequacy.

`log_likelihood` is event log-density plus non-event log-survival. The
`normalized_log_likelihood` adds fixed sum(event*log(time)), matching the author's
Stata convention. Both same-sample null conventions and numerical LR/df are
reported. With an intercept, null refits intercept+shape; without one, PH index
is fixed0 and only shape is refitted. LR p/reference are withheld for robust
fits. The separate rank-guarded `omnibus_wald` tests PH slopes only, never shape;
its asymptotic chi-square reference appears only when available. No pseudo-R2.
Convergence identifies RMS-X/positive-rescaled-natural-shape coordinates,
per-observation mean score and step/(1+abs(parameter)), both1e-10. Fitted vectors
are omitted from the CLI envelope. No-intercept fits are not generally invariant
to duration-unit changes; do not silently introduce a null intercept.

Owned state tag `weibull_fit` belongs to existing `survival` family. Current
**PredictionResult** envelopes contain ordinary dataset metadata, not vectors:
xb (also bare default) uses current X only; hazard/cumhaz/survival use current X
and the fitted time name, NEVER event. Any required missing/nonfinite cell gives
NULL. Complete finite inputs with nonpositive time or unrepresentable requested
calculations fail BEFORE publishing; a represented survival0 is valid even when
H is unrepresentable. At most10000 current rows; DOUBLE/NULL output preserves
order, labels and fit. Missing schema/unsupported options/existing targets fail
atomically. Failed new runtime fits clear stale inference, not data/labels.

Weibull clustering is unavailable. Weights,
other entry/censoring/truncation, additional mixing laws, prediction uncertainty, mean/pr/n/
residual semantics, margins and named-model storage are not installed.
Net cause-specific survival is NOT all-cause survival or competing-risk incidence;
conditional UI projections are observational, not causal. See the
[exact Table17.8 workflow/evidence](../../examples/mma17p4duration/weibull.md).

## Bounded Gompertz proportional hazards

`streg time xvars, failure(event) dist(gompertz) [robust noconstant]` uses
unweighted entry-zero/single-spell right censoring and the same joint eligibility/
original-cell validation and resource bounds as Weibull above. At least one
explicit predictor remains required. With eta=X beta, unrestricted natural gamma,
h(t)=exp(eta+gamma*t), H(t)=exp(eta)*t*exprel(gamma*t), S(t)=exp(-H).
Exprel(0)=1 gives the exponential limit. Gamma<0 permits positive survival mass
at infinity, not a forced proper distribution or identified causal cure.

CLI-v1 **GompertzResult** has `estimator: streg_gompertz`, distribution
`gompertz_proportional_hazards_entry_zero_single_spell`, time/failure/predictors,
intercept/robust flags, N/failure/censor counts and original-position `sample`.
`coefficients` and `shape` contain natural normal95 inference; shape.value is
GAMMA, not log gamma, with inverse-recorded-time units. Gamma0 tests exponential
within this family, not adequacy; its normal interval may cross zero. Full
`covariance_matrix`/`covariance_parameter_names` order is
`ph_coefficients_then_natural_gamma`, including all cross terms. Model-based full
observed inverse has correction1; robust full observed-information/row-score
sandwich has N/(N-1), NOT residual-DF HC1 or clustering. Unrepresentable/zero
inference is unavailable, never an exact confidence statement.

Density and normalized LL differ by fixed sum(event*log time). Same-sample null
refits intercept+gamma, or gamma alone at fixed PH index0 without intercept;
`null_model` labels this distinction. Robust LR p/reference is withheld; rank-aware
slope Wald is separate. Convergence records guarded joint Newton in RMS-X/duration-
rescaled unrestricted natural gamma, per-observation score and1+abs(parameter)
step normalizations with1e-10 gates and final regular undamped information. Do not
equate coordinate diagnostics with those from an independent solver. Internal
fitted vectors are omitted from the report.

Owned `gompertz_fit` uses the existing survival family. Current prediction shares
Weibull's required-column, NULL and atomic publication contract, except Gompertz
time0 is valid: h=exp(xb),H0/S1. Negative complete finite time errors. `xb` is
X beta only, not X beta+gamma*time; event is never needed for scoring. A finite
represented log H can yield valid survival0 even if H itself overflows. No Gompertz
clustering, weights/other entry/censoring, frailty, prediction
uncertainty, margins or named survival storage. Net survival and
conditional UI projections are not all-cause incidence/causal effects. See the
[exact Table17.8 workflow/evidence](../../examples/mma17p4duration/gompertz.md).

## Local lower-censored median regression

`clad y x, ll(number) seed(integer) [reps(100) dropboundary]` fits
a single numeric predictor and intercept. The unweighted observation
must be at or above the lower limit. Each median regression uses the
same certified LP point solver as `qreg`. Remove fitted values below
the limit permanently. `dropboundary` removes ties as well. The tie
tolerance is 128 machine epsilons times the largest absolute magnitude
among the intercept, slope contribution and limit.

CLI-v1 `CladResult` includes `observation_count`, `censored_count`,
`sample`, `drop_boundary`, `passes`, `final_observation_count` and
`final_indices`. The sample maps complete pairs to the original rows.
Final positions and every `draws[].indices` index the ordered complete
pairs from zero. Repeated positions keep multiplicity. Pass records
contain input N, boundary and removal counts, intercept and slope.
`final_pseudo_r_squared` compares the final linear absolute loss with
that of a constant median on those same rows. It is null when undefined.

`fitted` carries both coefficients, full-sample censored `absolute_loss`
and `above_limit_count` excluding ties. `removed_above_limit` counts
earlier removals now strictly above the limit. The count is also
available per draw. On the original sample only, `better_pair_line`
reports a competing line when a valid line through two observations
lowers the loss by more than 1e−10 in relative terms. The diagnostic
costs at most a cubic scan over 500 rows. A null result is inconclusive.
The fit remains local under either outcome.

`seed` is a decimal string. Independent pairs draws use the same
xoshiro256++ stream as `bootstrap` and restart trimming on every draw.
`draws` includes the ordered positions, fitted coefficients, final N,
number of passes, full loss and threshold counts. `covariance_matrix`
uses the B−1 sample divisor in intercept, slope order. Coefficient
records include bootstrap mean, bias, SE, `symmetric_interval` using
t(B−1) and empirical type-2 `percentile_interval`. All intervals have
nominal level 95%. The strictly lower share `below_count / B` yields
`bias_correction` z₀ via the standard normal quantile. Numerical ties
within 256 machine epsilons times max(|estimate|, SE) are counted in
`tie_count`. The `adjusted_probabilities` are Φ(2z₀ + Φ⁻¹(p)) with
p of .025 and .975. These give the type-2 `bias_corrected_interval`.
All three BC fields are null at a lower share of zero or one.
No acceleration or studentization is applied.

Limits are 10,000 input or prediction rows, 3–500 complete pairs, 2–500
draws, 50 passes per fit and 500,000 cumulative LAD rows. A failed
pass or draw aborts the fit and clears prior prediction state without
changing data or stored estimates. `predict target` or `predict target, xb`
returns the current latent index. `predict target, median` clips that
index at the fitted limit. Missing or nonfinite predictors yield NULL.
No response is required. A prediction error preserves the fit and data.
See the [worked example and limitations](../../examples/mma16p1tobit/clad.md).

## Bounded lower-censored Gaussian Tobit

`tobit y xvars, ll(number) [noconstant]` fits unweighted IID homoskedastic
Gaussian lower censoring. Joint finite y/X rows define the retained sample;
recorded y<=lower contributes censor probability at the limit, never a density
at its raw below-limit value. All-uncensored samples are allowed; all-censored,
degenerate-scale, rank/information or convergence failures are explicit. A failed
new fit clears stale estimation without changing data. Bounds: N<=10000,
location K1..32 including any intercept, N>K+1 and N(K+1)^2<=10000000.

CLI-v1 **TobitResult** has `estimator: tobit`, `distribution:
iid_homoskedastic_gaussian`, outcome/predictors/intercept/lower-limit, N/censor
counts and original-position `sample`. Ordered normal95 `coefficients` have
name/value/SE/z/p/interval fields. `scale` has value/log_value, delta SE,
log_standard_error and positive exponentiated-log-Wald95 bounds; **no sigma=0
test**. `covariance_matrix` is the full beta/lnsigma inverse observed information
with correction1, `covariance_parameter_names` and explicit
`covariance_parameter_order: location_coefficients_then_lnsigma`. This is not
conditional-on-sigma, OPG, residual-DF-scaled or Student-t inference.

Likelihood metadata includes the censored-Gaussian density/mass convention,
`null_log_likelihood`, `null_model`, LR/df/p and its asymptotic chi-square reference.
The null is refitted at the same sample/bound: intercept+scale when a constant is
included, fixed-zero location+scale otherwise. LR df counts slopes. The installed
CLI requires at least one predictor; only the kernel/programmatic API additionally
supports intercept-only fits, which have no LR p/reference. There is no pseudo-R2. Convergence metadata identifies
Rust's RMS-X concave delta/scaled-inverse-sigma coordinates, mean-score and
1+abs(parameter) step normalizations,1e-10 gates and iterations; do not equate
these diagnostics numerically with an independent natural-coordinate solver.
Small retained `mean_uncensored_probability` and `mean_probability_gradient`
summaries follow the same full beta/lnsigma order; full fitted vectors are omitted.

**TobitMarginalEffectsResult** reports `effects`, retained N/lower-limit,
`effect: average_continuous_observed_censored_mean_derivative`,
`sample: retained_estimation_design` and conditional-on-X full joint beta/lnsigma
delta covariance/normal95 metadata. Continuous AMEs are beta_j*mean(Phi(z)),
not latent slopes, truncated means, discrete changes or causal effects. Retained
summaries preserve these effects after current data edits/drops.

`predict` xb is the latent mean (including bare predict), pr is P(Y*>lower|X),
and **mean** is E[max(lower,Y*)|X], not count n or a truncated conditional mean.
Current X only, at most10000 rows; missing/nonfinite X yields NULL. Numeric
failure, missing/nonnumeric columns, unsupported auxiliaries or existing targets
fail before publication; the existing typed adapter atomically adds the DOUBLE
column without changing order, labels or fit. Prediction envelopes remain the
ordinary **PredictionResult** dataset metadata.

Upper censoring/robust/cluster options still parse but explicitly fail at runtime.
Weights, factors and generic test/lincom remain unsupported. Named reports
retain censoring counts, the joint covariance and scale.
See the [source-bound workflow/reference](../../examples/mma16p1tobit/README.md);
this author-program extension is not a whole-Chapter16 completion claim.

## Bounded Poisson ML / independent-row robust QMLE

`poisson y [xvars] [, offset(var) exposure(var) robust cluster(var) noconstant]` executes unweighted log-link regression.
The joint complete-finite estimation sample preserves fit-time positions;
missing/nonfinite model cells are excluded before outcome-domain rejection.
Loaded outcome values must be exact nonnegative integers <=2^53-1, with DECIMAL
and wide integer identity checked before conversion. This is not lexical recovery
of digits a loader already rounded to DOUBLE. N>K/full rank and bounded numerical
convergence are required. Weights are not installed; one-way cluster selection
and inference are specified below.

`offset(var)` adds a numeric fixed log-mean term: eta=X beta+offset.
`exposure(var)` adds ln(var) with coefficient one: eta=X beta+ln(exposure).
The options are mutually exclusive. Missing/nonfinite fixed-term cells join the
model/group exclusions before count-domain validation; finite nonpositive exposure
on an otherwise complete row is an error. Neither term is a parameter or weight,
nor increases K or LR DF. The nested null retains the same fixed term: with an
intercept, mu0_i=exp(fixed_i)*sum(y)/sum(exp(fixed)); without it,
mu0_i=exp(fixed_i). A guarded log-sum-exp evaluates the intercept-only
starting/null model. Extreme finite designs can still fail the existing
representability/convergence policy.

CLI-v1 adds **PoissonResult** (`estimator: "poisson"`):

- `outcome`, ordered `predictors`, `include_intercept`, `observation_count`,
  `zero_count`, float64 `count_sum`, and the exact optional `sample` record.
- Ordered `coefficients` and `covariance_parameter_names`, plus the full
  `covariance_matrix`. Each coefficient has `name`, `value`, `standard_error`,
  nullable `statistic`, `p_value`, `confidence_lower` and `confidence_upper`.
  The reference is `asymptotic_standard_normal`, `confidence_level: 95.0`.
  Zero robust variance retains the fit with unavailable z/p/CI, not point intervals.
- `covariance` is `model_based_poisson_information` (inverse Fisher, no N-K
  scaling) or `robust_sandwich_n_over_n_minus_1` (independent-row score sandwich,
  not OLS HC1, Pearson-dispersion scaling or panel/cluster inference).
- `log_likelihood` uses `log_likelihood_convention: "poisson_count_pmf"`.
  `null_log_likelihood` and `null_model` distinguish
  `intercept_only_estimated_mean` from `unit_mean_all_coefficients_zero` without
  an intercept. The latter does not silently estimate a null intercept.
  Offset fits additionally report `offset_variable`, `offset_coefficient: 1.0`,
  `linear_index: "x_beta_plus_offset"` and use `null_model` values
  `intercept_only_with_same_fixed_offset` or
  `all_coefficients_zero_with_same_fixed_offset`. Exposure fits report
  `exposure_variable`, `exposure_coefficient: 1.0`,
  `linear_index: "x_beta_plus_log_exposure"` and null-model values
  `intercept_only_with_same_fixed_log_exposure` or
  `all_coefficients_zero_with_same_fixed_log_exposure`. No-fixed-term shapes are unchanged.
- `likelihood_ratio`, `likelihood_ratio_df`, nullable `likelihood_ratio_p_value`
  and nullable `likelihood_ratio_reference_distribution`. Only a model-based
  positive-DF LR has chi-square reference/tail; robust LR remains descriptive.
  `omnibus_wald` is null for model-based fits; robust uses the guarded selected-V
  zero-slope chi-square object described for binary fits, with explicit
  unavailable reasons/no reduced-rank pseudoinverse. Intercept-only has no slope test.
- `mcfadden_r_squared`, `residual_deviance`, `pearson_chi_square`, `df_residual`
  and `pearson_dispersion` (Pearson/(N-K));
  `dispersion_inference: "descriptive_not_a_panel_or_specification_test"`.
  Residual DF is diagnostic, not a Student-t coefficient reference. These
  diagnostics do not rescale covariance or supply formal specification p-values.
- `converged: true`, `iterations`, `convergence_coordinate_system: "unit_column_norm"`,
  `convergence_absolute_tolerance: 1e-10`, `max_abs_scaled_score` and
  `max_abs_scaled_newton_step`. Both absolute score and FULL Newton step must
  meet that tolerance, at most100 outer Newton iterations (up to50 likelihood
  backtracking candidates each; reported iterations exclude candidates). Rank, boundary,
  iteration and nonrepresentable quantities fail rather than publish a fit;
  some extreme finite inputs may be rejected. This is not an analytic existence test.

`PoissonMarginalEffectsResult` reports `estimator: "poisson"`,
`effect: "average_continuous_predictor_column_derivative"`,
`sample: "retained_estimation_design"`,
`uncertainty: "conditional_on_observed_design_delta_method"`, selected `covariance`,
normal reference, fixed confidence level, retained N and `effects` in predictor
order with the same nullable inference fields. The continuous effect is
βj*mean(μ), full gradient βj*mean(μX)+ej*mean(μ), conditional on retained X. This
is not a discrete change, original-variable chain rule or random-X uncertainty.
Offset and exposure fits hold the retained fixed term constant in both derivatives
and delta uncertainty, including if its source is also a predictor: no chain rule
through that source is implied. Their effects report the corresponding source
field and fixed-term treatment. Changing current fixed terms does not change
retained effects/count-frequency reports.

`predict newvar, n` appends exp(xb) on current predictor rows; explicit/bare xb
remains the index. For fixed-term fits BOTH xb and n use the CURRENT named offset
or positive exposure alongside current predictors; xb includes the offset or log
exposure, not just X beta. No outcome or cluster ID is needed. Missing/nonnumeric
source columns fail without publishing a target or clearing the retained fit.
Nonfinite/unrepresentable indices and
overflowing means become NULL, finite negative exponential underflow is zero.
Means are not probabilities and are not clipped at one. Prediction publication
preserves labels/order/fit and fails atomically on invalid schema/existing targets.
`PredictionResult` is still metadata-only. Noncount families reject `n`; Poisson
and NB2 reject `pr` and unsupported auxiliary prediction options.

### Pointwise count mean inference

After ordinary `poisson` or `nbreg`, `mu` (`fitted_count_mean`) outputs
the current conditional mean. `mu se` (`fitted_count_mean_standard_error`)
outputs its delta SE. `stdp` or `xb se` gives s = √(x′Vx) for the current
log mean η. `xb interval` publishes η and η ± z s. `mu interval` publishes
exp(η) and the exponential of each limit. The mean SE is exp(η) s.
`level(95)` is the default. These limits use the asymptotic normal
reference for all three covariance choices. NB2 takes the mean block of
the selected joint covariance including log dispersion. The derivative
for log dispersion is zero. In contrast, `n interval` continues to give
discrete future-count quantiles.

The current offset or log exposure shifts η and has no estimated
coefficient. No current outcome or cluster ID is needed unless also a
predictor. Missing or nonfinite inputs and nonpositive current exposures
produce NULL. A missing or nonnumeric predictor or fixed term, target
collision, unrepresentable index, SE or interval or out-of-range positive
mean fails before publishing any columns. The work bound is 100 million
current rows times squared mean parameter count. Each success still
returns metadata in `PredictionResult`. Interval values are saved with
`_lower` and `_upper` suffixes in the active table. See the
[clustered example](../../examples/mma20p1count/mean_intervals.md).

After a retained Poisson or NB2 fit, `predict target, residuals` appends the raw
current-row response residual `y-mu`; `predict target, pearson` appends the
unscaled family Pearson residual; `predict target, deviance` appends the signed
square root of family unit deviance. These use current outcomes, predictors and
fixed offset/exposure with the retained mean coefficients and, for NB2, retained
alpha. Missing/nonfinite current inputs and undefined residuals yield NULL; a
present outcome outside the exact family count domain fails atomically. Pearson
at a zero mean is undefined; deviance is zero when both outcome and mean are
zero and undefined for positive outcome at zero mean. The residuals do not use
the selected covariance, estimated scale, leverage or studentization.

Domain command snapshots add `PredictKind::MeanCount` (`mean_count` on wire).
Owned executable state is `EstimationState::PoissonFit` (`family: "poisson_fit"`);
the legacy `Poisson(ModelState)`/`family: "poisson"` placeholder remains readable,
not an installed usable fit. A failed new runtime fit clears stale estimation,
not data/labels/order. No fit restoration/persistence is added. Poisson and NB2
fits support immutable named reports; see [named fit reports](#named-fit-reports-and-comparison).
See [exact source/R workflow](../../examples/mma20p1count/README.md)
and MIG-0017; bounded NB2 has its distinct contract below. The synthetic
[fixed-offset workflow](../../examples/poisson-offset/README.md) and [exposure
workflow](../../examples/mma20p1count/exposure.md) are independent method
evidence, not textbook replications. Exposure integrations outside Poisson/NB2,
multiway clustering, weighted/survey inference, factors/discrete changes and
other formal count specification tests remain required work. The bounded
current-row PMF/CDF prediction contract is documented separately below.

### Poisson one-way clustered inference

`cluster(var)` and `robust` are mutually exclusive. Joint finite model/cluster
selection precedes finite invalid-count rejection. Cluster type may be numeric,
text or boolean; SQL NULL/nonfinite numeric IDs are excluded, while actual loaded
empty text is a group. Wide integer/DECIMAL IDs retain identity before f64 conversion.
At least two retained groups are required. Point/design/convergence/diagnostics
and prediction behavior are unchanged; only selected covariance/inference changes.

Use converged Poisson information inverse B and S_g=sum_i_in_g X_i*(y_i-mu_i):
V=G/(G-1)*B[sum_g S_g*S_g']B. Aggregate BEFORE outer products; no HC1/Pearson
rescaling or score centering. Coefficients/delta effects stay asymptotic normal95,
not G-1 t; LR p/reference are unavailable. Zero-slope Wald retains requested q;
q>=G gives `insufficient_cluster_rank`, with no pseudoinverse/reduced q. This
correction alone does not ensure reliable few-cluster inference.

CLI-v1 retains PoissonResult/PoissonMarginalEffectsResult and adds **only on
clustered results** `covariance: "cluster_sandwich_g_over_g_minus_1"` and
`cluster: {variable, group_count, finite_sample_multiplier: G/(G-1),
independence_assumption: "across_clusters"}`. Noncluster result shapes/labels are
unchanged. Stats/owned fit/effect records add default/omitted-None cluster metadata;
old owned state remains readable, not restorable. Retained-X margins keep groups
and V across edits/drop ID; current means/xb need mean predictors only, not IDs.
Failed new runtime fits clear stale inference only; bad predictions preserve state.

[Native original-person RAND extension](../../examples/mma20p1count/README.md)
audits DTA identities against every ASCII model row;551 independent R quantities/
all20,186 source/original-row/person/year/design/prediction records and5,908 groups
are validated. This is not a printed Table20.5 column, household/site/multiway
correction, survey or FE/RE/panel-family implementation. See MIG-0019. NB2
uses its distinct full-joint clustered law below.

### Retained Poisson NB1/NB2-direction overdispersion score tests

`estat overdispersion` is available only after a retained Poisson fit. It tests
`H0: alpha=0` (Poisson conditional variance) against `alpha>0` in
`Var(Y|X)=mu+alpha*mu^2`, using
`u_i=0.5*((y_i-mu_i)^2-y_i)` at the retained fitted means. Fixed offsets or log
exposure remain in `mu_i`; no NB2 fit is performed. CLI-v1 adds
`PoissonOverdispersionScoreTestResult` with `estimator`, `effect`, `sample`,
`uncertainty`, `independent_unit`, `method`, both hypotheses, `score`,
`score_variance`, signed `statistic`, one-sided `p_value`, selected `covariance`,
`covariance_correction`, `reference_distribution`, retained N, optional
`offset_variable`/`exposure_variable` and optional cluster metadata.
The default estimator label is `poisson_nb2_overdispersion_score`.

`estat overdispersion, nb1` selects the linear variance direction
`Var(Y|X)=mu+alpha*mu`, with score
`u_i=((y_i-mu_i)^2-y_i)/(2*mu_i)`. It requires every retained fitted mean to
be positive. The model-based null information is `N/2`; row-robust and
cluster-robust variances use the same finite-sample corrections and independent
unit assumptions described below. The result uses the same CLI-v1 type and
fields, with estimator `poisson_nb1_overdispersion_score` and method, alternative
and covariance labels identifying NB1. This is a regression-based mean-variance
test, not an NB1 likelihood fit or a claim about the complete conditional count
distribution.

For NB2, model variance is `0.5*sum(mu_i^2)` (`poisson_information_nb2_score`);
for NB1 it is `N/2` (`poisson_information_nb1_score`). Robust row variance is
`N/(N-1)*sum(u_i^2)`; clustered variance aggregates row scores first and uses
`G/(G-1)*sum_g(sum_i u_i)^2`. The statistic is compared with the upper tail of
the standard normal. Robust inference assumes a correctly specified Poisson
conditional mean. Cluster inference also assumes independent groups and
many-group asymptotics; no few-cluster guarantee is supplied. The NB2 score is
not its boundary likelihood-ratio test and does not validate the complete NB2
distribution. Current-data edits do not refit or alter either retained score.

## Bounded jointly estimated NB2

`nbreg y [xvars] [, offset(var) exposure(var) robust cluster(var) noconstant]` executes unweighted log-link NB2:
mean mu=exp(X beta), variance mu+alpha*mu², alpha=exp(lnalpha), size=1/alpha.
It shares Poisson's exact loaded-integer/joint complete-finite sample semantics,
but bounds counts to **0..100000** to cap integer gamma-ratio/derivative cache
work. It requires N>K+1 (K mean parameters plus dispersion), full rank and
lnalpha strictly **(-12,12)**. These are supported numerical limits, not clipping
or an existence classifier. Boundary/Poisson-limit or nonrepresentable variance
fails rather than substituting Poisson. `lnalpha` is a reserved parameter name.

`offset(var)` adds a finite numeric fixed coefficient-one log-mean term.
`exposure(var)` adds ln(var) with coefficient one; the options are mutually
exclusive. Missing/nonfinite fixed-term values join model/group exclusions before
finite count validation; finite nonpositive exposure on a complete row errors.
Neither increases K or LR DF. BOTH full and restricted NB likelihoods retain the
same fixed term. The restricted model reestimates intercept AND dispersion when
an intercept exists; otherwise mu=exp(fixed term), with dispersion still
reestimated. A same-fixed-term Poisson fit supplies starting values only: it does not replace
the restricted NB likelihood, its nuisance alpha or the full joint covariance.
No-offset entry points and no-fixed-term result shapes remain unchanged.

CLI-v1 adds **NbregResult**, `estimator: "nb2"`. Common outcome/predictor/sample,
count, coefficient/normal95, likelihood/LR/Wald and descriptive diagnostic fields
follow the Poisson contracts above, with these explicit NB2 differences:

- `mean_parameter_count` K and `parameter_count` K+1; `coefficients` contains
  beta only. `covariance_matrix` is FULL joint (K+1)², ordered by
  `covariance_parameter_names` (intercept/slopes, then `lnalpha`). Covariance is
  `model_based_joint_observed_information` or
  `robust_sandwich_n_over_n_minus_1`. Both use the converged joint observed
  information including beta/lnalpha cross terms, not conditional GLM/Fisher V.
- `variance_function: "mu_plus_alpha_mu_squared"`,
  `dispersion_parameterization: "alpha_exp_lnalpha_size_inverse_alpha"`.
  `dispersion` contains `alpha`, `log_alpha`, both `*_standard_error`, and
  nullable `alpha_confidence_lower/upper`, `log_alpha_confidence_lower/upper`.
  Alpha SE uses alpha*SE(lnalpha); its CI exponentiates the log-alpha interval.
  Zero variance does not invent a point interval. No normal dispersion z/p is
  supplied. The existing `dispersion_boundary_test` string
  `"not_implemented_no_normal_alpha_zero_test"` continues to mark the absent
  normal-Wald test; additive `dispersion_test` reports the Poisson-boundary LR
  statistic and hypotheses. Its reference distribution and
  p-value use the asymptotic 50:50 chi-square(0)/chi-square(1) mixture only with
  model-based covariance. For robust covariance both are null and
  `unavailable_reason` is `"robust_covariance_selected"`; for clustered fits it
  is `"clustered_likelihood_not_independent"`. The test compares the
  NB2 and Poisson likelihoods on the same retained sample, design and fixed
  offset or log exposure; it assumes the specified likelihood and is not a robust/cluster test.
- `log_likelihood_convention: "nb2_count_pmf"`; `null_model` is
  `intercept_only_mean_and_dispersion_reestimated` or
  `unit_mean_dispersion_reestimated`. `null_alpha` records the restricted NB
  nuisance estimate, not full alpha or a Poisson null. Positive-DF model-based
  LR is chi-square; robust LR remains descriptive with null p/reference.
  Robust selected-V Wald tests beta slopes only, never lnalpha.
  Offset fits additionally report `offset_variable`, `offset_coefficient: 1.0`,
  `linear_index: "x_beta_plus_offset"`, with `null_model` values
  `intercept_and_dispersion_reestimated_with_same_fixed_offset` or
  `all_beta_zero_dispersion_reestimated_with_same_fixed_offset`. Exposure fits
  report `exposure_variable`, `exposure_coefficient: 1.0`,
  `linear_index: "x_beta_plus_log_exposure"` and corresponding
  `*_with_same_fixed_log_exposure` null-model values.
- Residual NB deviance is evaluated at fitted alpha. Pearson uses NB2 variance;
  `df_residual`=N-K-1 and `pearson_dispersion`=Pearson/(N-K-1), descriptive only,
  not a Student-t reference, formal test or covariance multiplier.
- `iterations_role: "full_model_outer_iterations"`; full and restricted fits
  each have at most100 outer Newton iterations, excluding candidate evaluations
  (at most20 damping attempts/50 backtracking trials each per iteration).
  Reported iterations exclude restricted-fit work. Final UNDAMPED information
  must be positive definite and both
  absolute score and full Newton step <=1e-10 in
  `convergence_coordinate_system: "unit_mean_design_column_norm_and_log_alpha_sqrt_n"`.
  `supported_maximum_count: 100000`, `supported_log_alpha_open_bounds: [-12,12]`.

**NbregMarginalEffectsResult** uses `estimator: "nb2"` and the same retained-X
continuous derivative/conditional-design normal95 fields as Poisson.
`covariance_role: "beta_block_of_full_joint_beta_lnalpha_covariance"` is explicit:
the joint gradient is `[beta_j*mean(mu*X)+e_j*mean(mu),0]`, not a reason to
replace joint V with fixed-alpha conditional covariance. Fixed-term fits report
their `offset_variable` or `exposure_variable` and corresponding fixed-term
treatment as Poisson effects. Offsets/log exposure are fixed in
derivatives/uncertainty, not a chain rule through the source even if it is also
a predictor.

Current-row `predict ..., n`/xb uses the common atomic exponential/finite-index
path, no outcome required; means are not probabilities. BOTH xb and n include
the CURRENT named offset or positive exposure when specified (xb=X beta+offset
or X beta+ln(exposure)); missing/nonnumeric fixed-term columns fail without
clearing the retained fit or publishing a target. Retained effects/count bins keep
original fitted means/fixed terms/alpha despite
current-data edits. Bare predict stays xb.
Noncount fits reject n; NB2 rejects pr and unsupported auxiliary forms. The existing
`PredictMeanCountRequiresPoisson` error identity is retained with wording extended
to installed count fits. Executable owned state uses
`negative_binomial_fit`; the old `negative_binomial` placeholder remains readable,
not a usable/restorable fit. Failed new fits clear stale estimation only.

Poisson/NB2 current-row `pmf(k)` and `cdf(k)` accept either a scalar integer or
the name of a current numeric cutoff variable, with exact values0..100000.
Missing cutoffs yield NULL; negative, fractional, or greater-than100000 values
fail before publishing a column. For cutoffs above99, one request may add at most
10,000,000 cutoff increments across rows with usable model inputs. Exceeding that
work bound fails before publication. These use current predictors/offsets/exposure
and
retained NB2 alpha, and assume the fitted full conditional law; robust covariance
does not establish distributional calibration. The separate `estat countprob`
table retains its tail cutoff1..100.

See [source/R workflow](../../examples/mma20p1count/README.md) and MIG-0018;
[synthetic fixed-offset evidence](../../examples/nb2-offset/README.md) and
[exposure evidence](../../examples/mma20p1count/exposure.md) validate these
methods without claiming a new textbook illustration. FE/RE/panel-family
inference, weights/exposure integrations outside Poisson/NB2, richer count
specifications, other formal specification tests, discrete
changes and other general nonlinear restrictions remain
required, as do full illustration outputs. Independent-row robust is not panel-robust.

### NB2 one-way full-joint clustered inference

`nbreg ..., cluster(var)` uses the same exact joint model/ID exclusions and
numeric/text/boolean identity rules as clustered Poisson, including G>=2 and
mutually exclusive robust/cluster options. Counts0..100000, lnalpha strictly
(-12,12), N>K+1, full mean rank and final positive undamped JOINT observed
information/absolute convergence remain unchanged. For the Poisson starting fit
only, detach group metadata while retaining the exact same rows/design; retain
original groups in owned NB2 state. Point/null/diagnostic results are unchanged.

With the FULL joint beta/lnalpha observed information inverse B and joint scores
s_i, let S_g=sum_i_in_g s_i. V=G/(G-1)*B[sum_g S_g*S_g']B, including cross
parameters AND within-group cross-observation terms. No conditional MASS/Fisher
bread, ignored dispersion, row-score substitution, HC1/centering/Pearson scaling.
Normal95 beta/log-alpha intervals and transformed alpha intervals use selected
joint V. No normal-Wald alpha=0 or G-1 t/few-cluster guarantee. The boundary LR
statistic is descriptive under clustered covariance and has no reported p-value.
Descriptive NB null still refits dispersion; slope LR p/reference unavailable.
Wald tests beta slopes ONLY,
not lnalpha, retains q and guards q>=G/rank without pseudoinverse/reduced q.
Residual DF remains N-K-1, not G-1.

CLI-v1 keeps NbregResult/NbregMarginalEffectsResult and adds ONLY on clustered
results `covariance: "cluster_joint_score_sandwich_g_over_g_minus_1"` and the
same four-field `cluster` metadata as Poisson. Full covariance parameter order
remains beta then lnalpha; effects use its beta block, not conditional covariance.
Noncluster shapes stay unchanged. Raw fit/effect cluster metadata defaults to and
omits None for old owned reads, not restoration. Retained-X margins keep original
groups/V across edits/drop IDs; current means/xb need mean predictors only. New
fit failures clear stale inference only; bad predictions/options preserve state.

[Native original-person NB2 extension](../../examples/mma20p1count/README.md)
validates535 synthetic/599 empirical quantities/all20,186 source/original-row/
person/year/design/mean/xb records/G5908, with numerical grouped-log-PMF score
and joint curvature checks. Not a printed Table20.5 cluster column, complete
RAND household/site/randomization correction, causal or full count/panel/book
workflow. No author data redistribution/production R/Python/native DTA dependency.
See MIG-0020. Remaining multiway/survey/few-cluster, exposure integrations beyond Poisson/NB2, weights,
other formal tests and richer count requirements are not removed; current-row
probability prediction has its own bounded contract below.

## Zero-inflated Poisson and NB2

The existing commands `zip y xvars, inflate(zvars)` and
`zinb y xvars, inflate(zvars)` return CLI-v1 `ZipRegressionResult` and
`ZinbRegressionResult`. Both support optional `robust` or `cluster(unit)`
and `noconstant`. They replace the previous runtime deferral. The parser
and existing command envelopes stay unchanged. The logit inflation equation
models structural membership. Both equations include intercepts by default.
`noconstant` omits both. A variable can enter each equation once.

- `outcome`, `predictors`, `inflate_predictors`, `include_intercept`,
  `observation_count` and `sample` describe the ordered joint complete
  sample. `sample` includes `total_observations` and `dropped_observations`.
  A missing cluster key on an otherwise usable observation is an error.
- `estimator` is `zero_inflated_poisson` or `zero_inflated_nb2`.
  `coefficients`, `covariance_parameter_names` and `covariance_matrix` use
  `count:` terms, then `inflate:` terms, with each intercept first.
  ZINB2 appends `lnalpha` and reports `alpha=exp(lnalpha)`. Its z test
  compares alpha to one. ZIP has null `alpha`. Shared count coefficient
  fields are `name`, `value`, `standard_error`, `statistic`, `p_value`,
  `confidence_lower` and `confidence_upper`. Zero SE gives unavailable
  z, tail and bounds. All intervals are asymptotic normal 95%.
- `covariance` uses `nonrobust`, `robust` or `cluster(key)`. Detailed
  `covariance_method` is `joint_observed_information`,
  `joint_score_sandwich_n_over_n_minus_1` or
  `joint_score_sandwich_g_over_g_minus_1` respectively.
  `covariance_multiplier` records the applied factor. The `cluster`
  object gives `variable` and `group_count` when present.
- `log_likelihood`, `log_likelihood_null`, `pseudo_r_squared`, `aic`,
  `bic`, `observed_zeros`, `expected_zeros` and `pearson_chi2` describe the
  joint fit. `null_model` distinguishes `count_and_inflation_intercepts`,
  `unavailable_without_intercepts` and `unavailable_no_interior_null_fit`.
  The last two imply null comparison fields. `optimization` is
  `two_start_interior_local_ml`. `converged_starts`, `iterations`,
  `max_abs_scaled_score` and `max_abs_scaled_newton_step` expose the checks.

`estat gof` returns a two-column `TableResult` with `Metric` and `Value`
using retained diagnostics. Pearson is descriptive. `predict` returns
the standard prediction result on current X and Z. Default `xb` is the
count log mean. `n` is the unconditional mean. `pr` is the structural
probability. `pmf(0)` includes both sources of zeros. `pmf(k)` and
`cdf(k)` allow fixed cutoffs through 100000 and 10000000 prefix terms.
Raw and Pearson residuals also need the current outcome. Invalid inputs
or numerical failures leave the current rows and model unchanged.
Missing/nonfinite inputs become NULL. New fit failures clear stale inference.

See the [original-source example](../../examples/mma20p1count/zero_inflated.md)
for likelihood assumptions, failure cases and independent checks.

## Hurdle Poisson and NB2

`hurdle y xvars, positive(zvars) [nb2] [robust | cluster(unit)] [noconstant]`
returns `HurdleRegressionResult`. The sample, coefficient fields,
covariance labels and corrections, optimizer checks and `estat gof` fields
follow the preceding two-equation contract.

- `estimator` is `hurdle_poisson` or `hurdle_nb2`. The count equation uses
  `predictors`, `count_link="log"` and `zero_truncated=true`.
  `positive_predictors` and `positive_link="logit"` describe P(Y>0).
  Inflation fields are omitted. `positive_observations` counts retained
  positive responses identifying the count equation.
- Coefficients and covariance axes are `count:` terms, `positive:` terms
  and optional `lnalpha` in order, with each intercept first. The complete
  sample contributes to the logit. Joint robust and cluster sandwiches
  retain cross-equation covariance. The identified `null_model` is
  `count_and_positive_intercepts`. Unavailable cases keep the same codes
  as ZIP and ZINB2.
- `predict` uses both sets of current predictors. `xb` is the log count
  mean before truncation, `pr` gives P(Y>0), `positive` gives E[Y given Y>0]
  and `n` is their product. `pmf(0)` equals 1−P(Y>0). Fixed `pmf(k)` and
  `cdf(k)` use the unconditional distribution. `residuals` and `pearson`
  require current y. The same work and atomicity limits apply.

See [RAND participation and positive counts](../../examples/mma20p1count/hurdle.md).

## Retained count probability-frequency reports

`estat countprob [, max(10)]` is read-only after an owned Poisson/NB2 fit,
including model-based, independent-row robust or one-way clustered covariance.
`max(m)` is a decimal integer1..100, default10. It reports exact counts0..m-1
and an inclusive >=m tail, not exactly m. Uses ORIGINAL retained outcomes/fitted
means/NB2 alpha and sample, not current rows, displayed rounded parameters or a
refit. Edits/drop y/X/IDs do not change it; failures preserve data/model state.
With no usable count fit, including legacy placeholders, runtime reports
`EstatCountProbRequiresPriorCount`; invalid direct cutoff/numerical inputs report
`EstatCountProbFailed`. CLI batch execution errors retain the established
`ExecutionError` envelope and meaningful message; parser errors retain exit2.

CLI-v1 adds **CountProbabilityResult** with:

- `estimator: "poisson"|"nb2"`, `outcome`, `observation_count`, `tail_from`;
- `distribution: {family: "poisson"}` or `{family: "nb2", alpha: ...}`;
- exact original `sample`, `sample_role: "retained_estimation_sample"`;
- ordered `bins`: `lower_bound`, inclusive `upper_bound` (null ONLY for final
  tail), `observed_count`, `observed_fraction`, `fitted_fraction`, `expected_count`;
- `probability_role: "mean_of_individual_plugin_conditional_probabilities"`,
  `covariance_role: "does_not_establish_distribution"`,
  `uncertainty: "not_computed"`, `goodness_of_fit_test: "not_performed"`.

Fitted fraction is mean_i Pr(Y_i in bin | X_i, fitted parameters), NOT the
probability at mean(mu). Expected count is the sum of individual probabilities.
Full conditional Poisson/NB2 laws are assumptions; robust/cluster QMLE covariance
does not validate them or adjust these probabilities. No binomial SEs, intervals,
p-values, formal Pearson goodness-of-fit test or guarantees of calibrated
probabilities follow. Terminal labels the same descriptive distinction.

Log PMFs preserve higher-count mass when p0 underflows. Small tails use direct
gamma/beta calculations, with complements ONLY in well-conditioned branches;
integer log-factorials/products avoid general log-gamma approximation and
large-argument cancellation. Bounded convergence and finite[0,1]/partition
checks fail explicitly, with no clipping/renormalization. New numerics reuse
bounded beta CF machinery without changing legacy beta/F value paths.

[Native author-program analysis](../../examples/mma20p1count/count_probabilities.td)
and [reference/checker](../../examples/mma20p1count/README.md) validate2090
independent R scalar probabilities/37 selected stress cases,95 empirical
aggregate/model quantities and every source/design/mean/index field of20186
records; a separate native scalar-helper probe matches all444092 individual
PMF/tail values. The probe is development evidence, NOT an installed rowwise
probability export. Actual JSON/text/piped exports agree and20 corruption probes
reject wrong laws/averaging/tails/samples/frequencies/probabilities/claims.

The printed Table20.6 NB2 row differs materially from the authors' November2006
program/reference (zero share30.9% vs31.82679994%); it remains UNRESOLVED, not
forced into a tolerance or declared literal whole-table replication. No book/data/
program redistribution. Pointwise current-row PMF/CDF delta-method SEs and
logit-Wald probability intervals use the selected retained covariance; discrete
equal-tail future-count intervals condition on fitted means and the selected
Poisson/NB2 law without parameter uncertainty. Other formal tests and remaining
count/core/book scope remain open. Current-row PMF/CDF `predict`, future-count
`n interval` and named count reports have separate bounded contracts above.
See MIG-0021.

## Retained NB2 grouped goodness-of-fit reports

`estat countgof [, max(10)]` is read-only after a retained, unclustered,
unweighted model-based NB2 fit without a fixed offset or exposure. It uses the original
retained outcomes, fitted means, sample and individual beta/lnalpha likelihood
scores, without refitting. The default partition is exact counts0..9 and >=10;
`max(m)` accepts an integer1..10. It reports the Andrews statistic `N*R²_u`
from a no-intercept auxiliary regression of one on the first `J-1` cell residuals
and all NB2 scores, with the `chi-square(J-1)` reference. For the default 11
cells this means df10. No cluster-robust reference is installed; the reference
assumes independent observations and a correctly specified conditional NB2 law.
Robust/clustered, weighted, fixed-offset and exposure fits are rejected.

CLI-v1 adds **CountGoodnessOfFitResult** with `estimator:
"nb2_grouped_probability_gof"`, `method:
"andrews_score_adjusted_grouped_chi_square"`, outcome, retained sample and
`sample_role: "retained_estimation_sample"`; plus `observation_count`,
`tail_from`, the ordered probability `table.bins`, `statistic`,
`degrees_of_freedom`, `p_value`, score parameter names and auxiliary regressor
count. It records the null as a correctly specified conditional NB2 distribution,
the chi-square reference degrees of freedom and the two assumptions
`independent_observations` and
`correctly_specified_conditional_NB2_distribution`. Each bin contains the
lower/upper bound, observed count/fraction, fitted fraction and expected count.
Only the final inclusive tail has a null upper bound. This is a formal
model-based test under those assumptions, unlike descriptive `countprob`; it
does not provide a robust/cluster correction or test conditional dependence.

The official November2006 author program uses df9 for the default11 cells,
although the book's `J-1` rule gives10. This implementation follows10 and leaves
the source discrepancy explicit. The author program's sample statistic also
differs by about `0.000312` from an independently polished Base R reference;
that difference remains unresolved and no tolerance was widened.

## Grouped binary goodness-of-fit reports

`estat gof, group(#)` is read-only after a retained unweighted, model-based
binary logit or probit fit. The integer request range is 3..20. It groups the
retained response and fitted probabilities by approximate probability
quantiles, keeping exact fitted-probability ties together. Ties can reduce the
actual group count; fewer than three actual groups or a zero expected outcome
cell is an error. Robust and clustered binary fits are rejected. Bare
`estat gof` is reserved for zero-inflated count metrics. The distinct
binary covariate-pattern Pearson test remains unavailable.

CLI-v1 returns `BinaryGoodnessOfFitResult` with `estimator`,
`method: "hosmer_lemeshow_quantile_group_calibration"`, `outcome`,
`observation_count`, the retained `sample`, `sample_role`, covariance and
reference metadata, `requested_group_count`, actual `group_count`,
`degrees_of_freedom`, `statistic`, `p_value`, and ordered `groups`. Each group
contains its inclusive probability upper bound, observation count, observed
events/non-events and expected events/non-events. The estimation-sample
reference is asymptotic chi-square with `actual_group_count - 2` degrees of
freedom. The test assumes independent Bernoulli observations and a correctly
specified binary-response model; results depend on the requested group count,
and sparse expected cells can make the chi-square approximation unreliable.
It does not test conditional dependence.

The synthetic four-pattern, 160-row fixture leaves 159 complete observations.
Base R 4.6.2 independently validates the tied-group logit/probit paths; see the
[reference script and numerical evidence](../../examples/binary-hosmer-lemeshow/README.md).

## Retained binary classification

`estat classification[, cutoff(#)]` is a descriptive read-only result after a
retained logit or probit fit. The default cutoff is 0.5, and a finite cutoff in
[0, 1] classifies probabilities greater than or equal to the cutoff as positive.
The event is exactly `outcome == 1`. The response and probabilities come from
the retained estimation sample, even after current-data edits.

CLI-v1 returns `BinaryClassificationResult` with estimator, outcome, exact
retained sample and `sample_role: "retained_estimation_sample"`,
`observation_count`, `cutoff`, event and inclusive classification-rule labels,
`confusion` counts, `metrics_percent`, `metric_units: "percent_0_to_100"` and
`uncertainty: "not_computed"`. The confusion counts include actual/predicted
class totals and TP/FP/FN/TN. `metrics_percent` contains sensitivity,
specificity, positive/negative predictive values, false-positive and
false-negative rates among actual classes and predicted classes, and
`correctly_classified`. Each rate uses its named class total as denominator;
undefined zero-denominator values are JSON `null`.

The formulas are `sensitivity = TP/(TP+FN)`, `specificity = TN/(TN+FP)`,
`positive_predictive_value = TP/(TP+FP)`, and
`negative_predictive_value = TN/(TN+FN)`. The rates conditional on actual
classes are `false_positive_rate_given_negative = FP/(FP+TN)` and
`false_negative_rate_given_positive = FN/(FN+TP)`. The rates conditional on
predicted classes are `false_positive_rate_given_positive = FP/(TP+FP)` and
`false_negative_rate_given_negative = FN/(FN+TN)`. Correct classification is
`(TP+TN)/N`; all defined values are multiplied by 100.

This table measures in-sample classification under one chosen cutoff. It does
not select a cutoff, provide ROC analysis, measure calibration, or test model
specification. It computes no uncertainty and uses the same fit-retained
probabilities for model-based, robust and one-way clustered fits. `all`, row
qualifiers and weights are unsupported. On the synthetic mixed-factor fixture,
Base R 4.6.2 independently checks both links at cutoffs 0.5 and 0.35; runtime
checks cover current-data edits, boundary cutoffs, zero denominators and no-fit
failure. See the [fixture and reference](../../examples/binary-classification/README.md).

## Exactly identified IV probit

`ivprobit y [exog...], endog(x) iv(z) [robust|cluster(var)] [noconstant]`
returns `IvProbitResult`. This [binary extension of the Chapter 4
simulation](../../examples/mma04linear/iv_probit.md) uses a continuous
endogenous x, a single excluded instrument z and included numeric controls C.
The intercept is present in both equations unless `noconstant` is supplied.
The common sample excludes incomplete or nonfinite numeric rows. An outcome
other than exact 0 or 1 on this sample fails. A requested cluster key is
required for every retained row, with at least two groups.

The [Gaussian recursive model](https://www.stata.com/manuals/rivprobit.pdf)
has `x = C pi + z gamma + sigma v`, structural index `a = C alpha + x beta`
and `y = 1[a + u > 0]`. Conditional on C and z, u and v are standard normal
with correlation rho. The instrument must be exogenous, excluded from the
outcome equation and relevant. The command does not verify those assumptions.

- Under exact identification, estimate the Gaussian first stage with
  `sigma² = RSS/N` and an unrestricted conditional probit on C, x and z.
  Write the latter's coefficients as dC, dx and dz. Set `r = -dz/gamma`,
  `t = sigma r` and `s = 1/sqrt(1+t²)`. Then `rho = s t`,
  `alpha = s (dC + r pi)`, `beta = s (dx - r)` and
  `atanh(rho) = asinh(t)`. This is a likelihood reparameterization.
  Substitution of fitted x into an ordinary probit does not implement it.
- `coefficients` and `first_stage_coefficients` are followed by `log_sigma`
  and `atanh_rho` in the order of `covariance_parameter_names`. The
  `covariance_matrix` covers all four blocks. `sigma` and `rho` give the
  levels. `conditional_coefficients` and `conditional_covariance` describe
  the unrestricted conditional index. `first_stage_r_squared` uses the
  centered total with an intercept and the uncentered total without one.
- Default `inverse_joint_observed_information` transforms both reduced
  inverse information blocks by the full recovery Jacobian. `robust`
  uses row scores with N/(N−1). `cluster(var)` sums joint scores within
  groups with G/(G−1). The cross-equation terms are retained in both
  sandwiches. `covariance_multiplier` reports the applied factor.
  Coefficients carry asymptotic normal tests and 95% limits.
- `estat firststage` and `estat endogenous` read the retained joint fit.
  Their `TableResult` rows give the parameter, estimate, SE, one-df
  chi-square, p-value and N. The first adds sigma and R² and tests
  `gamma = 0`. The second adds rho and tests `atanh(rho) = 0`.
  Corresponding summaries are `excluded_instrument_test` and
  `exogeneity_test`. Weak instruments and few clusters can invalidate
  these approximations. No weak-identification-robust inference is supplied.
- `log_likelihood` adds `first_stage_log_likelihood` and
  `conditional_log_likelihood`. `brier_score` uses conditional event
  probabilities. `observation_count`, `event_count` and `sample` totals
  and drops describe the joint sample. The session retains its row indices.
  `iterations` and the 1e−10 scaled score and Newton-step bounds refer to
  the conditional probit. A negligible normalized first-stage slope
  (absolute value at most 1e−10), perfect first stage, singular design,
  failed convergence or nonrepresentable inference clears the active fit.
- `predict p, xb` or bare `predict p` gives a. `pr` gives Phi(a) holding
  x fixed. `prcond` uses Phi((a + rho v)/sqrt(1−rho²)), including the
  standardized residual computed from the current x, z and controls.
  Both probabilities allow `se` or `interval [level(95)]` for pointwise
  parameter uncertainty, with normal index limits transformed by Phi.
  `firststage` uses only C and z to predict x. Missing required columns
  fail. Incomplete rows yield NULL. All requested columns appear together.

## Fractional response

`fracreg logit|probit share xvars [, robust | cluster(group)] [noconstant]`
returns `FractionalRegressionResult`. See the [Vietnam share
comparison](../../examples/mma24p2poiscluster/fractional.md). Supply at least
one predictor with the numeric, factor and two-way product syntax of
`logit`. Model the conditional mean by a logistic CDF or standard normal
CDF. The intercept is included by default. This is an equal-row,
unweighted fit with no binomial denominators.

- The sample uses complete finite outcomes, predictors and any cluster
  key. A share must lie in [0, 1] and vary in that sample. Zero and one
  are retained. Interior decimals rounding to an endpoint fail. The
  response scale is unchanged. Group counts require at least two groups.
- `estimator` is `fracreg` and `link` is `logit` or `probit`. The output
  records `outcome`, expanded `predictors`, `include_intercept`,
  `weighting`, `observation_count`, `sample` totals and drops, `zero_count`,
  `one_count` and `response_mean`. The session retains the selected indices,
  fitted means and design. The batch result omits row identifiers and scores.
- `quasi_log_likelihood` sums `y log(p) + (1-y) log(1-p)` at the fitted
  means. `null_quasi_log_likelihood` uses the sample mean with an
  intercept and 0.5 otherwise. `mean_squared_error` averages squared
  response residuals. Binary event counts, LR tests and classification
  are unavailable for shares.
- `coefficients` include z statistics and two-sided normal inference with
  95% confidence limits. `covariance_matrix` follows coefficient order.
  The bread is inverse observed information at convergence. `covariance`
  is `robust_sandwich_n_over_n_minus_1` by default or with `robust`.
  `cluster(group)` uses `cluster_sandwich_g_over_g_minus_1` with score
  sums inside groups and reports the variable and retained group count in
  `cluster`. The normal approximation requires many independent units.
  `omnibus_wald` tests all slopes jointly against zero with a chi-square
  reference or reports an explicit unavailability reason.
- `iterations` counts evaluations. Both the largest absolute score and
  full Newton step in unit-column-norm coordinates must be at most 1e−10.
  Failure to converge, deficient rank or invalid coefficient variances
  clear the active fit while leaving the data and named estimates intact.
- `predict v, mean` and `predict v, pr` return current-row conditional
  means. `xb` reports the index and `pr se` the delta-method SE.
  `pr interval [level(95)]` appends `v`, `v_lower` and `v_upper` together.
  Apply the inverse link to the normal interval for the index. These limits
  quantify pointwise uncertainty about the mean, conditional on current
  predictors. Neither the outcome nor a cluster-only key is needed.
  Unseen levels, missing and nonfinite predictor values yield NULL.
  A missing required column or target collision publishes no new columns.

## Known measurement error in one logit predictor

`eivlogit y w, uniform01 ratio(r) [robust]` returns `EivLogitResult`.
The [first Table 26.1 replication](../../examples/mma26p1melogit/correction.md)
illustrates the assumed law and its limits.

- X is uniform on [0,1], W = X + U and the independent, mean-zero Gaussian
  U has SD sqrt(r/12). The binary response given X has log odds a + bX.
  `latent_distribution`, `measurement_error`, `ratio` and `measurement_sd`
  record this choice. Supply zero for error-free W, or 0.000001 ≤ r ≤ 100.
  Decimal underflow cannot request the error-free case.
- `outcome`, `proxy`, `observation_count`, `event_count` and `sample` give
  the complete finite cohort and exclusions. Up to 100,000 source rows and
  3 to 20,000 retained rows, both response codes, a varying proxy and an
  intercept are required. No weights or clustering. A finite W more than
  12 measurement SDs outside [0,1] fails, including any W outside [0,1]
  when r is zero.
- `log_likelihood` conditions on observed W. For r > 0 it integrates
  logistic probabilities against the normalized Gaussian kernel truncated
  to [0,1]. The proxy density is parameter-free. The integrator clips the
  kernel at a log-density drop of 80. `quadrature_nodes` and `check_nodes`
  are 64 and 128 for Gauss–Legendre integration, zero for direct evaluation.
  Probability tails, gradients and second derivatives are checked against
  the finer rule.
- `null_log_likelihood` uses the sample event fraction. `brier_score`
  averages the squared probability errors. `threshold_log_likelihood` is
  the best infinite-slope threshold limit over both orientations when
  r > 0, otherwise null. Require an improvement exceeding 1e−8 over that
  limit. `iterations` and `max_mean_score` summarize damped Newton steps
  with Fisher scoring fallback. Endpoint logits are bounded by 32 in
  magnitude. A numerically identified local maximum is required. No
  global optimality guarantee.
- `coefficients` are intercept and `latent(w)` in that order. `covariance`
  is the full 2 × 2 matrix. `covariance_type` names inverse observed
  information or the `robust` row-score sandwich with N/(N−1) correction.
  `reference_distribution` is asymptotic standard normal with 95%
  `confidence_level`. Inference conditions on the known measurement law.
- `predict p, pr` integrates over X conditional on the current W and
  `predict s, pr se` propagates coefficient uncertainty by the delta
  method. `predict p, pr interval [level(95)]` gives the probability and
  logit-Wald `p_lower` and `p_upper` atomically. Only W is needed, up to
  100,000 rows. Nonfinite or missing W gives NULL. A failed prediction
  preserves model and data. Failed fits clear active estimation.

## Current-row binary probability uncertainty

After a retained logit or probit fit, `predict target, pr se` appends a DOUBLE
column containing the pointwise delta-method standard error of the current-row
fitted probability. `predict target, pr interval [level(95)]` appends the point
probability and `<target>_lower`/`<target>_upper` DOUBLE columns. `level()` is
expressed as a percentage and must be finite and strictly between 0 and 100.
Intervals use an asymptotic-normal critical value on the latent-index scale;
the endpoints are transformed through the retained logit or probit link and
stay within [0,1]. They can be asymmetric. `se` and `interval` cannot be
combined; use separate requests for uncertainty and interval output.

Both operations use the full coefficient covariance selected by the fit:
model-based, independent-row robust, or one-way clustered with the estimator's
existing finite-sample covariance correction. The design vector includes the
retained intercept and expanded factor columns in coefficient order. Current
predictors are treated as fixed. This is parameter uncertainty conditional on
current X, not variation in future Bernoulli outcomes, uncertainty in X,
simultaneous bands or a few-cluster guarantee. Zero transformed variance gives
zero SE and point bounds.

Predictions score current rows rather than only the estimation sample, so a row
excluded for missing y can still be scored. Missing/nonfinite predictors and
factor levels not observed during fitting produce NULL in every requested
column. Target or bound collisions, invalid covariance calculations and
publication failures leave active data and retained fit unchanged. The
synthetic 240-row mixed-factor fixture is independently checked with Base R
4.6.2 for both links, model-based/robust/cluster covariance, all current rows,
and 90%/95% levels; values match within 2e-8 absolute tolerance. This validates
the method contract, not an additional Cameron–Trivedi illustration. See the
[workflow and reference](../../examples/binary-probability-inference/README.md).

## Listwise correlations and sample covariance

`correlate varlist [if expr] [, covariance]` and `corr` return CLI-v1
**CorrelateResult** in batch and script mode. Specify 2 to 64 distinct
numeric variables. A bounded Boolean condition selects true rows.
The same complete cases enter every cell. Omit rows with NULL or
nonfinite values in any requested column. Other columns are irrelevant.

- `variables` preserves the request order on both axes. `matrix` is a
  full symmetric numeric array. Text shows its lower triangle in blocks.
- `total_rows` counts the active data and `eligible_rows` counts rows
  passing the filter. `excluded_incomplete` counts incomplete eligible
  rows. `observation_count` is the remaining N and `degrees_of_freedom`
  is N − 1. This is the sample covariance denominator.
- `covariance: false` selects Pearson correlations. Constant columns
  have `null` correlations even on the diagonal. With `covariance: true`
  those entries are zero. Integer and decimal offsets are taken before
  float conversion. Centered cross-products use scaled, compensated
  accumulation on the common sample.

At least two complete rows are required. N times the squared variable
count may not exceed 200,000,000. Invalid columns, an invalid condition
or unrepresentable covariance fail before returning a matrix. Success
and failure preserve data, labels, the current fit and named estimates.
There are no weights, significance tests or pairwise deletion. See the
[RAND dollar example](../../examples/mma16p3selection/twopart.md).

## Summaries and percentiles

A summary uses `schema_version: 1`,
`result_type: "SummarizeResult"` and `data.rows`, with each row containing
`variable`, `count`, `mean`, `std_dev`, `minimum` and `maximum`.

Summary rows preserve requested order and duplicate variables; omitted variables
select numeric columns in schema order. `count` is the finite, non-NULL count and
`std_dev` is sample standard deviation (undefined below two observations).
Missing/undefined and non-finite values serialize as `null`, consistent with
CLI-v1 preview output. Extrema reuse preview scalar encoding: integers remain
JSON numbers, decimals are exact scaled strings. Consumers needing large-integer
precision should use a lossless JSON number parser. This is an additive result
surface, not full-command JSON support.

`summarize [varlist] [if <predicate>], detail` additionally reports percentiles
1/5/10/25/50/75/90/95/99 on that same per-variable finite sample. It uses type-7
linear interpolation after DOUBLE conversion, not an exact integer/decimal quantile
or a universal Stata percentile convention. Terminal output pairs each ordinary
summary with a percentile table. CLI-v1 adds `SummarizeDetailResult` with
`data.quantile_method: "linear_type_7"` and ordered rows containing `summary`
(the unchanged ordinary fields) and `percentiles` (`percentile`, nullable `value`).
Empty samples have undefined percentiles; singleton percentiles equal the one value.
Ordinary `SummarizeResult` is unchanged. No higher moments, weights, extreme-value
lists, configurable percentiles, grouped detail or other option combinations are
installed. Native finite-arithmetic limits remain. See `help summarize` and the
independent NumPy fixture `tests/fixtures/summary-detail-reference.json`.

`xtsum [varlist], i(panelvar)` returns `result_type: "XtSumResult"` with the
explicit `data.id_variable` and ordered `data.rows`. Each row contains
`variable`, `overall_n`, `overall_mean`, `overall_sd`, `overall_min`,
`overall_max`, `between_n`, `between_sd`, `between_min`, `between_max`,
`within_n`, `within_sd`, `within_min`, `within_max`, and `mean_t`. Counts are
JSON integers; defined moments and extrema are JSON numbers; undefined values
are `null`. Each variable uses its own finite non-NULL sample. Between moments
use equally weighted contributing panel means, and within values are shifted by
the pooled mean. This is read-only descriptive output with no retained panel
declaration or time-key check. See the [full command contract](../commands/xtsum.md).

`xtdes, i(panelvar) t(timevar) [patterns(#)]` (also `xtdescribe`) returns
`result_type: "XtDesResult"`. Its data includes the explicit key names, row/panel/
period counts, typed panel and time extrema, duplicate-key and missing-period
counts, an optional balance flag, type-7 `T_i` and distinct-period distributions,
the sorted observed time values, and bounded common-pattern rows. Each pattern's
`counts_by_period` aligns with `time_values`; zero means no row at that key and a
value above one preserves duplicate multiplicity. Pattern rows are ordered by
panel frequency descending, then dense numeric count vector ascending. Decimal
and wide integer key extrema use the same lossless scalar policy as previews.
Empty datasets have zero counts, NULL extrema/distributions and undefined
balance. This result is read-only and does not infer time spacing or retain panel
state. See the [full command contract](../commands/xtdes.md).

## Frequencies and conditional cohorts

Bounded one/two-way `tabulate` uses `result_type: "TabulateResult"` with
`data.headers` and `data.rows`. Header/cell order, value labels, counts and
percentages are supplied by execution without recomputation. Missing categories
are excluded by default and included last with `missing`; their cells serialize
as `null`. Two-way row/column percentage headers remain explicit. This does not
install the broader parser-only tabulation/aggregation forms.

Read-only `count if expr` returns existing `CountResult.data.row_count` for all
TRUE predicate rows, including rows with unrelated NULL/nonfinite values. FALSE
and UNKNOWN are excluded; empty selections return zero. It preserves the active
dataset, labels, named relation and cached fit/sample. Use it to check cohort size
before `summarize` (per-variable finite samples) or `tabulate` (category exclusions).
Bare count is unchanged; variable lists/options, grouped conditional counts and
function/logical-expression breadth remain unsupported. See `help count`.

Read-only `tabulate r [c] if expr` and equivalent single-variable
`rows()`/`columns()` forms select only TRUE predicate rows. FALSE/NULL rows are
excluded; category SQL NULLs are then excluded unless `missing`. All percentage
denominators use that selected category sample, not original dataset totals or a
cached estimation sample. Arithmetic/comparisons/boolean columns/NULL reuse the
bounded predicate subset; functions/logical-expression breadth, multiple keys
per dimension and value aggregation remain unsupported. Active data, labels,
named relations and cached fits/samples are preserved. Selected counts and
percentages are checked against a development-only pandas reference with exact
counts and absolute percentage tolerance `1e-10` (no production Python dependency).

## Linear index uncertainty

After `regress` (OLS, WLS or diagonal GLS) or `ivregress 2sls`, run
`predict out, stdp` or `predict out, xb se` for sqrt(x′Vx). Both forms map
to `linear_index_standard_error`. Use `predict out, xb interval [level(95)]`
to write x′β and `out_lower`, `out_upper`. An explicit `xb` is required
for the interval. The confidence level must be strictly between 0 and 100
with a finite positive Student t critical value. The CLI-v1 `PredictionResult`
keeps its dataset metadata shape. Inspect with `head` or `export`.

The covariance is the selected fitted matrix. The t reference uses N−K,
or G−1 with a one-way cluster sandwich. Regression diagnostics retain residual
N−K in `df_residual`. Limits are pointwise for a fixed current design. They
measure uncertainty in the fitted mean under the linear specification.
For 2SLS they instead refer to the structural linear index at the supplied
endogenous variables. The intervals omit future-outcome noise,
instrument-strength corrections and simultaneous coverage. See the
[GMM contract](#two-step-linear-iv-gmm) for normal limits after GMM.

Current predictors include the same intercept, dummy references and interaction
order used to fit. A row omitted during estimation can still be scored. Neither
the original outcome, weights, clusters nor excluded instruments are needed as
inputs unless also in the design. Missing or nonfinite values, unseen levels and
overflowing interactions yield NULL. Numerical failure in the estimate, SE or
limits, absent columns, a nonnumeric continuous field, or a name conflict fails
without replacing data or inference. The output columns publish together.
Current row count times squared parameter count is limited to 100,000,000.

The [PSID example](../../examples/mma09p1np/linear.md) compares three covariance
choices and two counterfactual profiles, including a slope-difference test.
Separate [current-row tests](../../crates/tabdat-runtime/tests/linear_prediction_contract.rs)
cover weighted, instrumented and selected designs.

## Selected-cohort regression

`regress y xvars if expr` now fits the existing bounded linear estimators
(OLS/WLS/GLS with nonrobust/HC1/cluster covariance and intercept conventions)
on the TRUE predicate cohort without filtering active rows. FALSE/UNKNOWN rows
are excluded before finite outcome/predictor, cluster and weight validation, and
the estimation sample keeps original active-row indices, total rows and
exclusion counts alongside aligned weights/clusters. Active data, schema, order,
labels, named relations and source stay read-only; a successful fit replaces the
cached model, while a failed attempted regression clears it under existing
policy. `lincom`/`test`/`estat vif` consume the retained selected design and
`predict` remains current-data prediction with fitted coefficients. Predicates
reuse the bounded TRUE subset (no numeric/string truthiness, functions or
logical breadth); temporary filtering and automatic refits stay unsupported.
Coefficients, inference, VIF and predictions are checked against a
development-only statsmodels selected-row reference with exact sample/cluster/
weight membership (no production Python dependency).

## One-way categorical factor design

`regress`, `logit` and `probit` accept explicit additive one-way categorical
terms in the predictor list:

- `i.var` treats `var` as categorical and omits the first sorted retained level.
- `ib(level).var` omits the named level instead. Levels may be quoted, and a
  numeric spelling such as `ib(1.20)` matches the DECIMAL `1.2` level.
- Text, boolean and finite numeric codes are accepted; other physical types are
  refused with `factor variables must be text, boolean, or finite numeric codes`.
- Levels are learned from the retained estimation sample only, so rows excluded
  by missingness or an `if` predicate cannot create empty dummy columns.
- Expanded columns are indicator (treatment) contrasts in sorted level order and
  are named `<variable>_<level>` with non-identifier characters replaced by `_`.
  Generated names never shadow a continuous predictor or an earlier column; a
  collision takes a `_2`, `_3`, ... suffix.
- `noconstant` retains every level and rejects `ib(level).var`, because nothing
  remains to contrast against.
- An intercept model whose factor has one retained level, and a reference level
  absent from the estimation sample, fail with explicit diagnostics.

Two-way `##` adds missing main effects in order and then all pairwise products
of their expanded columns. For example, `ib(West).region##c.x` includes region
indicators, x and one slope adjustment per nonreference region. A later
`i.region##i.period` reuses the fitted reference. The left operand varies
slowest. Single `#` contributes only products. With a factor, both main effects
must precede it. Factor products require an intercept. Three-way syntax,
repeated pairs, generated product name collisions and singular fits fail.
Product names join the two expanded names with `__interaction__`.
Stored `factor_interaction` terms carry `first_column` and `second_column`,
zero-based indices into preceding expanded predictors excluding the intercept.
See the [workflow and R evidence](../../examples/factor-interactions/README.md).

Retained metadata is additive. A factor fit records `design_terms` in
`RegressionResult` and `LinearRegressionState`, or in `BinaryLogitState` for a
logit/probit fit; stored `EstimateSnapshot` reports expose the ordered terms as
`linear_design_terms`, listing each factor's typed levels and reference label.
Plain numeric main-effect fits keep the previous envelopes and omit the field. Linear and
stored-table text reports add a factor-design block naming levels and references.

`predict` after a factor fit reconstructs the retained contrast columns from
current data rather than looking for columns named like expanded coefficients.
For OLS it supports xb/residuals; for logit/probit it supports xb/pr. A missing
factor cell, or a level absent from the estimation sample, produces a NULL
prediction for that row; no new level is folded into the reference. Binary
factor probability contrasts are available through
`estat margins, factor(variable)` as described above.

Factor terms are supported in `regress`, `logit` and `probit`; `summarize`,
`bootstrap` and other model commands keep rejecting `i.var`. OLS coefficients,
standard errors, p-values, R-squared and current-data predictions are checked
against a development-only R `lm` treatment-contrast reference on a synthetic
sample (`tools/capture_regress_factor_reference.R`), with no production R
dependency. Binary factor validation is recorded in
[`examples/binary-factor-design`](../../examples/binary-factor-design/README.md).


## Restricted cubic spline columns

`mkspline stub = variable, cubic knots(values)` reports `MksplineResult`
after appending K−1 DOUBLE columns. Supply 3 to 32 strictly increasing finite
knots with finite span, separated by spaces, and an unquoted identifier stub.
The source must be numeric. The command preserves row order, source columns,
labels, panel keys and the current fit. Its effects are read and write.

- `dataset`, `source`, `generated` and `knots` identify the resulting relation,
  source name, ordered output names (stub1, stub2, …) and the full knot list.
- `finite_rows`, `missing_rows`, `below_first` and `above_last` use the current
  rows. The latter two count strict inequalities among finite values. NULL or
  nonfinite inputs map to NULL across all generated columns.
- `basis=restricted_cubic`, `first_column=source`, `normalization=squared_outer_knot_span`,
  `tails=linear` and `estimation_state=unchanged` specify the transformation.

Write `T(c) = max(x-c,0)^3`, a and b for the last two knots and L for the
outer span. The first column copies x as DOUBLE. At each knot c before a,
append `(T(c) - ((b-c)T(a) - (a-c)T(b))/(b-a))/L^2`. The implementation
uses scaled products and an affine upper tail to avoid subtracting large
nearly equal cubes. See the [normalization](https://www.stata.com/manuals/rmkspline.pdf#page=6).

A target collision, invalid input, unrepresentable result or more than
2,000,000 output cells fails before publishing any generated column.
Columns remain fixed after edits to x. To score new rows, rebuild them with
the same knots and names. [The PSID example](../../examples/mma09p1np/spline.md)
tests the nonlinear columns jointly and exports pointwise limits.

## Local polynomial regression

`lpoly y x, bwidth(h) kernel(epan2) generate(name) [degree(0|1) at(grid) se(name) slope(name) slopese(name) neighbors(name)]`
returns `LpolyResult` after appending DOUBLE columns. `gen` is an alias for
`generate`. This read/write transformation keeps row order, labels, panel
keys and the previous fit. It has no separate prediction state.

- `dataset`, `outcome`, `predictor`, `at`, `degree`, `bandwidth`, `kernel`,
  `support` and `generated` describe the result. The ordered outputs are
  `target_variable`, `se`, `slope`, `slopese` and `neighbors`, omitting
  unrequested columns. Unrequested role names are JSON null. Slopes require
  degree 1 and `slopese` requires `slope`.
- `sample` retains the positions of all jointly finite x and y pairs and
  `observation_count` gives their number. `evaluation_rows` includes every
  finite grid value, defaulting to x, even when that row has no usable pair.
  Missing or nonfinite grid values produce NULL in every output.
- The compact Epanechnikov kernel weights each row by `1-((x-t)/h)^2`
  inside the open window `abs(x-t) < h`. Degree 0 gives the weighted mean.
  Degree 1 gives a weighted line centered at t. Its slope uses original x
  units. Equal locations reuse the same fit. Training rows sort by x then y
  for deterministic accumulation.
- `min_neighbors` and `max_neighbors` count positive weights. `fitted_rows`,
  `empty_windows` and `singular_windows` partition finite locations, counting
  repeated values separately. A deficient design gives NULL estimates and
  SEs, retaining the neighbor count. For degree 1 the weighted variance of
  horizontal distances divided by their maximum absolute distance must
  exceed 64 times binary64 machine epsilon.
- `se_rows` counts fits with positive residual degrees of freedom. With
  `covariance=local_hc1`, use WLS bread, squared weighted residuals in the
  sandwich and local N/(N−degree−1). This conditional uncertainty assumes
  independent rows and fixed design and bandwidth. `bias_correction=false`
  and `estimation_state=unchanged`. There is no simultaneous coverage claim.

Requires a nonempty sample, finite evaluation locations and finite positive
bandwidth. More than 50,000 current rows, more than 25 million training
row and distinct location pairs, invalid types, collisions or unrepresentable
results stop before publication. The [PSID example](../../examples/mma09p1np/local.md)
compares native estimates with the original SQL composition and R weighted QR.

## Ordered-row LOWESS smoothing

`lowess y x, gen(newvar) [bandwidth=span] [tiebounds(lower upper)]` returns additive `LowessResult` with
post-publication `dataset`, variable roles/target, bandwidth, joint-finite
`sample` (original0-based retained indices/total/dropped), `observation_count`,
`half_window` and `local_constant_windows`. Explicit method metadata identifies
centred-rank endpoint-shrinking tricube/local-linear windows, endpoint factor1.0001,
stable numeric-X/eligible-input-order sensitive ties, exact-zero-radius local
means, zero robust iterations and no interpolation/inference/out-of-sample model.
`estimation_state` is `unchanged`: a subsequent `predict` or `test` still uses the
previous retained model, not the smoother. Excluded rows get NULL in a new DOUBLE
column; source storage/order/labels remain. Validation/numerical/collision failures
publish nothing. Default2/3 and finite0<span<1 are unchanged parser semantics;
2<=retained N<=10000, N*span>=.5 and N*min(N,2k+1)<=23million are runtime bounds.
Equal X can have different fits; permuting within ties can change them. No slope,
SE, p-value or confidence band is implied. See `help lowess`,
[method/source evidence](../../examples/mma09p1np/lowess.md) and MIG-0023 for the
intentional distinction from Python/R nearest-neighbour/robust defaults.

The optional `tiebounds(lo hi)` adds a `tie_bounds` object only on request.
`lower` and `upper` name the two additional columns. `scope` is
`pointwise_at_each_predictor_over_all_tied_orders_and_ranks` and
`confidence_interval` is false. The three new DOUBLE columns are published
together and require distinct, unused names ignoring ASCII case. Each row
at the same eligible X receives the same range over all within-tie orders
and all ranks there. `gen()` retains the stable-order fit. Excluded rows
receive three NULLs. At k = 0 the extrema are the minimum and maximum Y
at each X. Endpoints at different X can require different tie orders.
See the [source and drawing checks](../../examples/lowess-ties/README.md).

## Explicit-formula nonlinear least squares

`nl y = expression, params(names) start(values) [robust noconstant]` returns
additive CLI-v1 `NlsResult`. It owns the indexed mathematical mean AST, ordered
parameter/data roles, starts, coefficients/SE/approximate-t95 inference, full GN
covariance/correction, RSS/variance/RMSE/nullable centred R², original-position
joint-finite sample, fitted means/residuals and score/full-step/work diagnostics.
`covariance` distinguishes `working_homoskedastic_gauss_newton` from
`hc1_gauss_newton`; `covariance_bread` is `inverse_jacobian_cross_product`, not the
observed loss Hessian. Independent rows/correct conditional mean are explicit
assumptions; inference is approximate Student-t(N-P). Genuine zero SE has null
t/p/CI. Log likelihood, LR and omnibus F are null, not invented nonlinear tests.

Adding `gaussian` selects CLI-v1 `GaussianNlsResult`. The mean formula, starts,
sample, P mean coefficients, P×P `covariance_matrix`, ordered predictions and
descriptive residual df (N−P) have the same roles. The additional `gaussian`
object contains `log_likelihood`, `sigma` (estimate with SE and symmetric
delta-method 95% interval), nullable `sigma_over_standard_error`,
`joint_parameter_names` and the full `joint_covariance_matrix`. Scale is last
and its name `sigma` is reserved in `params()` only with this flag. The scale
has null statistic and p-value. Mean inference uses asymptotic standard normal
z with null inference df. The top-level likelihood includes all constants and
uses ML variance RSS/N. LR and omnibus F remain null.

`gaussian_joint_observed_information` uses unit correction.
`gaussian_joint_score_sandwich_n_over_n_minus_1` uses the same inverse observed
information, independent joint scores and N/(N−1). The stored `gaussian_nls`
report has all P+1 coefficients and their full covariance, while `nls_model`
binds only the mean. Ordinary command and owned fit payloads omit the new field.
See the [Gaussian comparison](../../examples/mma05p2nls/gaussian.md).

The formula defines all mean parameters. There is no implicit intercept, and
`noconstant` does not alter it. The owned state uses additive `nonlinear_fit`,
retaining legacy `nonlinear` wire payload/tag. Default/xb/mean predictions evaluate
the nonlinear mean on current X; residuals additionally require current y.
Missing required inputs give NULL; complete-row arithmetic/collision failures
publish no column and preserve fit/data. An attempted fit clears stale estimation
but leaves data/labels/files unchanged on failure. Numeric +,-,*,/, unary minus,
exp and N<=10000/P1..32/node128/depth32/work bounds are explicit; zero residual
variance, rank deficiency, nonregular curvature, nonrepresentable arithmetic and
nonconvergence are errors, without pseudoinverse/ridge/approximate-success fallback.
No native weights, feasible GLS, general likelihood or prediction intervals. See `help nl`, MIG-0024 and
[contract/current evidence](../../examples/mma05p2nls/README.md); original-source
CLI replay, independent integration/source review and affected/reverse-consumer
checks pass; this is bounded-column evidence, not whole-method/table coverage.

## Expressions and recoding

`generate` and `replace` return additive `GenerateResult`/`ReplaceResult`
envelopes with `data.dataset` post-transform metadata. Source path, total row
count and ordered native schema are supplied, not changed-cell counts or overflow
diagnostics. Inspect values with `head`/`tail`. Numeric `generate` supports
one-argument `ln` (natural), `log` (base ten), `sqrt` and `exp` within
arithmetic and comparisons. Each call converts its input to `DOUBLE` and
returns `DOUBLE`. Arguments must be numeric. NULL, nonfinite inputs or
results, nonpositive log arguments and negative roots produce NULL per row.
A comparison still appends a `TINYINT` indicator. Target names must be new
under ASCII case folding. Numeric/string/NULL `replace` with boolean/NULL
conditions and other predicates retain their earlier rules and reject
function calls. Failed transforms preserve prior state.
Successful transforms retain the cached fit without refitting; replace removes
the target value-label attachment under existing rules. Metadata label/panel
fields remain null placeholders. See `help generate`/`help replace`.

`recode` returns additive `RecodeResult` with owned `data.dataset` metadata,
not rules, changed-cell counts or overflow diagnostics. Exactly one `generate()`
(new outputs in requested order) or `replace` target is required. Conditional
rules match original values in order (first match, no cascade); numeric ranges
are inclusive, `min`/`max` unbounded, and `else` is the final fallback. Unmatched
values remain unless an `else` rule supplies a value. `missing`/`nonmissing` mean
SQL NULL/non-NULL, not empty strings or general non-finiteness. Native output
schema/promotion is reported; text output uses text conversion. Replacing removes
selected value-label attachments, retains variable labels/definitions and cached
fits without refitting. Metadata label/panel fields remain null placeholders.
Parquet retains stored empty strings; CSV reload may turn empty fields into NULL.
See `help recode` for bounded eager syntax and failure limits.

## Grouped collapse

`collapse count x y, by(group)` and `collapse mean x y, by(group)` emit
`CollapseResult` with owned `data.dataset` metadata in CLI-v1 JSON and a readable
terminal row/column outcome. They replace active data with ordered group keys and
native BIGINT `count_x`/`count_y` or DOUBLE `mean_x`/`mean_y` columns. Counts exclude
SQL NULL independently per variable, unlike `by group: count` row totals; stored
empty/nonfinite values count as non-NULL. Means require numeric targets and use native
AVG with per-target SQL-NULL exclusion, retaining NaN/infinities, **not** finite-sample
`summarize`. Inspect values with `head`; its existing JSON policy maps both nonfinite
means and all-NULL means to null, without sample counts/diagnostics. NULL keys group
natively, NULL-last; empty input remains empty. Group labels survive, aggregate-source
labels prune, dictionaries remain and active named relations synchronize. Cached fits/
samples are not refitted: use aggregate columns for explicit refit/prediction before
persistence. Group aggregates are not individual observations or automatic model weights.
Repeated/colliding names can fail staged schema validation without repair. Sum/min/max
JSON remains unsupported; see `help collapse` for syntax and state/output limitations.

## Assertions and fingerprints

Read-only `assert` and `datasignature` now report in terminal/CLI-v1 JSON, enabling
script preconditions and current-data fingerprint records before analysis/persistence.
Successful `AssertResult` owns `data.checked`/`failed`; FALSE or SQL-NULL predicates
fail (empty data passes), and failure is an execution error, not a successful
assertion envelope. `DatasignatureResult` owns `data.algorithm`, `signature`,
`row_count` and `column_count`: the existing versioned SHA-256 protocol covers
public names/canonical types, row order and values, excluding labels/source paths.
Both inspect current data without changing named ownership, labels or cached models/
samples. No functions/logical breadth/Boolean literal keywords, `if`/options or `by:`
execution is added. Fingerprints are not file-byte checksums, authentication or
cross-package signatures; CSV re-inference may change them. See `help assert` and
`help datasignature` for bounded syntax and output-failure rules.

## Labels and category coding

Interactive `encode`/`decode` now report owned row/column outcomes, and `label`
responses show the action/message plus readable variable labels, attachments and
value-label sets. Names/text are quoted/control-safe. Mapping keys are explicitly
`integer`, `number` (exact source spelling) or `text`, retaining owned order and
wide integer precision without converting categories. Empty/absent dictionaries
are explicit. Filtered `label list names` still includes all variable labels.
These displays do not rescan data, change dictionaries/models or change JSON;
labels are not automatic factors or general metadata-aware formatting for other
commands. Nested terminal scripts stream the same leaf displays and can recover
from located errors; output failure stops later effects without rolling back
completed encoding, labels or files.

Bounded session-local `label variable`, `define`, `values`, `list` and `drop`
return `LabelResult` with `data.action`, `message` and owned `metadata` (null
when empty). Metadata contains ordered `variable_labels` and `attachments`
`[name, text-or-set-name]` pairs, and `value_sets` with `name` and ordered
`mappings` pairs `[key, display_text]`. Keys retain tagged `{kind, payload}`
forms: `integer` with an i64 JSON number (use lossless consumer parsing),
`number` with an exact numeric spelling string, or `text` with a string.
Names/attachments/sets are producer-normalized; mappings retain definition
order. `label list names` filters sets and matching attachments but still
includes all variable labels. Defining/replacing/clearing/dropping labels
changes metadata only, not data or cached models. Other dataset envelopes
retain their existing null label/panel placeholders. A new `use` replaces the active dictionary.
[Stata files](#saving-stata-files) restore supported labels. CSV and Parquet omit them.
`label save`/`label use` are not installed. See `help label`.

`encode`/`decode` report additive `EncodeResult`/`DecodeResult` with owned
`data.dataset` metadata, not code/mapping/count diagnostics. Encode maps sorted
non-NULL strings to 1..K, preserving SQL NULL and treating stored empty strings
as categories. Default/custom label dictionaries are inspected with `label list`;
custom names replace existing definitions, preserving other attachments to them.
Decode requires attached integer-key mappings and numeric input, uses native
SQL numeric equality (no explicit fractional truncation), and emits SQL NULL
for unknown/missing codes. Cross-type wide comparisons follow native coercion,
not a lossless DOUBLE/i64 equality guarantee.
Source columns/order/count/path and cached fits remain; generated variable labels
inherit their source label. Native schema is reported (small nonempty mappings
use INTEGER; empty/all-NULL encode uses BIGINT). Other dataset label/panel placeholders remain
null. Numeric codes alone do not install factor/dummy/ordinal model semantics;
choose a supported explicit design/transform. Dictionary persistence remains
uninstalled; CSV reload may turn empty strings into NULL. See `help encode`/`decode`.

## SQL and named relations

`tabdat_gauss_phi(x)` returns the standard normal CDF. For SQL simulation,
`tabdat_gauss_quantile(p)` computes the standard normal quantile in DOUBLE
precision. It returns exactly zero at 0.5 and uses the smaller tail to avoid
cancellation. It accepts 2⁻¹⁰²² ≤ p < 1. The SQL result is NULL for NULL,
nonfinite, subnormal and out-of-range probabilities. Both functions are
stateless. See [Figure 16.1](../../examples/mma16p1tobit/figure.md).

`sql SELECT/WITH ...` returns `TableResult` with owned `data.headers`/`rows`
using the existing scalar policy; headers can repeat, empty queries retain
headers, nonfinite numbers encode as null, and decimals stay exact strings.
Rows are not automatically truncated: specify SQL `LIMIT` when appropriate.
`sql ... into name` returns `SqlCreateResult`, and `use name` for a registered
named table returns `ActivateResult`, each with owned `data.table_name` and
`dataset`. Their source path is the named-table identifier, not the original
file. Named tables preserve literal, case-sensitive names, including names that
differ only by case. Publication/activation retains the cached fit/sample without refitting,
clears session labels, and reports native schema/count; transformations update
an active named table under existing rules. Dataset label/panel fields stay null.
Use explicit `ORDER BY` plus tie keys for reproducible query/cohort ordering.
Existing statement validation only checks the leading SELECT/WITH word; this
is not a SQL sandbox or general read-only guarantee. Native named publication
uses multiple steps, with no general atomic rollback guarantee. Ordinary
validation/binder/unsupported-cell failures are tested; do not infer whole-SQL,
composite-type, filesystem, lazy/remote or security support. See `help sql`.

## Joins and appends

Bounded `join lookup on keys [, how=inner|left suffix(...)]` returns
`JoinResult` with owned `data.dataset` metadata, not keys/matching/cardinality
or affected-row diagnostics. Join a registered named table after SQL setup and
primary activation. Inner is the default; left retains unmatched rows with
NULL right fields. SQL NULL keys do not match each other. Duplicate matches
multiply rows, grouped by prior active-row order and stored right-match order.
Right keys are omitted; nonkeys append with existing suffix/collision rules;
final native names/types/count/source are reported, without a wide cross-type
matching or case-collision naming guarantee. Labels/definitions/attachments for
retained left variables and the original cached fit/sample remain; explicitly
refit on enriched rows. Active named tables are updated under existing rules.
Dataset label/panel fields stay null placeholders; no cardinality validation,
right-label propagation, by/lazy/remote execution or general merge parity is
implied. See `help join`.

`append followup` returns `AppendResult` with owned `data.dataset` metadata,
not input paths or inferred added-row diagnostics. It requires the same column
names and equal canonical native types (including numeric width/decimal scale),
aligns right columns by name into left schema order, and preserves duplicates,
NULLs and left-then-stored-right row order. No schema union, automatic coercion,
sorting or deduplication is installed. Left labels/definitions/attachments and
the original cached fit/sample remain; explicitly refit combined data.
Append detaches active named-table ownership while retaining its source
identifier; registered prior named relations are unchanged, and `use name`
restores the preserved snapshot, not the stacked data. Metadata label/panel
fields stay null placeholders. Empty/self/repeated appends and ordinary
validation/type/file/output boundaries are checked; native publication faults
are not injected and no general atomicity guarantee is added. See `help append`.

## Key integrity

Read-only `duplicates [report] [varlist]` and `isid varlist [, missok]` now
report readable terminal diagnostics and additive CLI-v1 `DuplicatesResult` /
`IsidResult` fields, connecting key diagnosis/validation to lookup preparation.
Counters are owned current-data aggregates; `unique_groups` means all distinct
combinations (including duplicate/NULL groups), not only singletons. Default
isid rejects any SQL-NULL component; missok permits unique NULL-containing
combinations but never duplicates. Failures remain execution errors, with no
success-shaped or invented failure counters. Native grouping and stored-empty/
nonfinite distinctions are unchanged. Data/labels/named/model state is read-only;
no duplicate repair, key coercion, persistent cardinality rule or lazy loading
is installed. See `help duplicates` and `help isid` for exact fields/limits.

## Conditional summaries

Read-only `summarize [varlist] if <predicate>` (no options) now supports the
terminal and CLI-v1 `SummarizeResult` fields. It selects TRUE rows, then uses
per-variable finite/non-NULL samples for all aggregates; counts can differ,
not a fabricated global/model sample. Exact extrema, variable order/duplicates,
empty/singleton policy and native finite-overflow limits remain unchanged.
Predicates reuse the bounded keep-if rules, including explicit SQL-NULL and
native direct nonfinite versus safe-arithmetic handling. Data/labels/named state
and cached fits are untouched. One bare `detail` flag adds the percentile report
above. Functions/logical-expression breadth, other summary options and conditional
grouped summaries remain uninstalled. See `help summarize` and the
development-only NumPy/SciPy conditional-summary reference.

## Conditional selection

Conditional `keep if <predicate>` / `drop if <predicate>` now execute in the
CLI/REPL and CLI-v1 JSON, using existing KeepResult/DropResult dataset metadata.
Keep retains TRUE rows; drop removes TRUE rows and keeps FALSE/UNKNOWN, so they
partition input. Schema/types/source/relative order and labels survive; active
named tables synchronize. Cached inference/sample stay original until explicit
refit, while prediction uses current rows. Predicates reuse bounded comparisons,
arithmetic, Boolean columns, strings and SQL-NULL equality; no numeric truthiness,
functions, logical conjunction/disjunction or extra options. Direct NaN/infinity
comparisons remain native, not finite-sample filtering; safe arithmetic can turn
nonfinite/failed arithmetic into NULL/UNKNOWN. Stored empty strings are not NULL.
No predicate/affected/overflow counts or general native atomicity are implied;
column keep/drop remains unchanged. See `help keep`, `help drop`, MIG-0009.

## Reshape

Bounded `reshape long|wide` returns additive `ReshapeResult` with owned
`data.dataset` metadata, not inferred direction/stubs/changed-row fields.
Long requires complete `stub_suffix` columns and emits identifier/j/stub columns
in source-row then requested-stub/schema first-appearance suffix order; native
UNION promotion and NULL values are retained. Wide casts non-NULL j keys to text,
orders generated suffixes lexically, and uses native MAX for duplicate cells,
not uniqueness rejection or a general lossless pivot; NULL j rows contribute no
cell. Unrelated columns are omitted. Source identity is retained, named ownership
detaches (registered snapshots survive), and only surviving label names/attachments
remain; definitions and cached original fit/sample persist until explicit refit.
Missing old predictors fail rather than silently fitting a new model. Native
publication is not generally atomic; no panel/factor state is inferred. Empty
long works with valid stubs; empty/all-NULL-j wide fails. See `help reshape`.

## Grouped counts and means

`by groups: count` and `by groups: summarize [numeric_vars]` support CLI-v1 JSON
`ByResult` with owned `data.headers`/`rows`. Raw group keys preserve requested
order/duplicates; native group order is ascending NULLS LAST. SQL-NULL keys form
groups and stored empty strings remain distinct; no value-label substitution is
performed. Counts use COUNT(*) over all group rows. Means use existing native
AVG: SQL NULLs are excluded independently per target, but NaN/infinity remain.
Explicit targets preserve order/duplicates; defaults are numeric non-group columns
in schema order. This returns `mean_<variable>` columns only, not ordinary finite
`SummarizeResult` counts/SD/extrema or inferred sample diagnostics.

Empty input has headers and no groups. Existing scalar policy applies: exact
scaled decimals/wide integers and nonfinite cells encoded as null. Distinct native
NaN and SQL NULL keys can encode identically without merging groups; an all-NULL
mean and a native nonfinite mean can both encode null without implying the same
sample. Terminal output preserves native NaN/infinity explicitly. For x=[3,infinity],
the native mean is infinity (JSON null), while finite summarize reports N=1, mean=3.
A development-only standard-library `statistics.mean` fixture records per-variable
non-NULL input indices and tagged IEEE outputs; raw results are checked before JSON
encoding. No overflow/stability guarantee or numerical/backend change is added.

Inspection/reporting retains data/schema/source/order, labels, named state and
cached fits/samples. Conditional/options-bearing grouped summaries, other `by`
children and nested by remain unsupported. See `help by` for limits and reference
regeneration; this is not general by execution or full grouped descriptive statistics.

## Rename and column projection

Single-column `rename old new` returns additive `RenameResult` with the same
owned `data.dataset` post-operation metadata: native schema position/type, source
and total row count, not old/new-name or affected-cell fields. Values/NULLs and
row order are retained, including empty data and backtick-quoted names. Existing
targets (including the old name) and native case-insensitive collisions fail
without changing prior data/session state. Variable labels/value-label attachments
move to the new name; definitions remain. Cached fits retain their original names
and sample without refitting: post-estimation uses that fit, but prediction needs
its original predictor columns in current data. Normalize before fitting or
explicitly refit after renaming a predictor. Label/panel fields remain null
placeholders. See `help rename`.

Column-list `keep`, `drop` and `select` return additive `KeepResult`, `DropResult`
and `SelectResult` envelopes with the same `data.dataset` post-projection metadata.
`keep`/`select` use request order; `drop` preserves remaining schema order. Rows,
NULLs, native types and source are retained. Repeated keep/select names get native
unique aliases (e.g. `x`, `x_1`); repeated drop names remove a column once. Empty
data is supported; unknown columns or dropping every column fail without changes.
Labels/attachments for absent names are pruned, definitions and cached fits retained
without refitting. Prediction requires current predictors; post-estimation retains
the owned fit. Label/panel JSON fields remain null placeholders, not full snapshots.
Conditional row filtering also executes; see [conditional selection](#conditional-selection).
See `help keep`/`help drop`/`help select`.

## Sorting

`sort` (ascending) and `gsort` (per-key directions) return additive `SortResult`
and `GsortResult` envelopes with the same owned `data.dataset` metadata. Ordered
previews/predictions and exports use the actual current rows; result metadata
supplies no key list, changed-row count or cell values. NULLs are last for either
direction and full-key ties preserve their prior active-row order. Native schema,
source, row count, labels and the cached fit are retained without refitting;
retained sample indices still refer to the original fit, not reordered data.
Prediction evaluates current rows. Unknown keys fail without changes; unsupported
options/conditions fail before execution. Bounded local eager runtime only, not
lazy/remote or `by:` execution. Label/panel fields remain null placeholders.
See `help sort`/`help gsort`.

## Persistence

`save` (local Parquet or Stata) and `export` (local CSV) return `SaveResult`
and `ExportResult` with the requested `data.path` and output-oriented
`data.dataset`. The reported path is the destination. `describe` continues
to report the active source. Save includes predictions and preserves
the active data, labels, declarations and retained models. Dataset
label/panel placeholders stay null. Quote paths with spaces or commas.

### Saving Stata files

`save survey.dta [, replace]` writes a little-endian release 118 file.
`use survey.dta` restores the recorded data and supported dictionaries.
`label list` reports them. The reported output schema uses the DuckDB types
that [loading the file](#local-stata-input) will produce. This example
keeps the dictionary with the rows.

```text
use survey.csv
label variable employed "Employment status"
label define work 0 "No" 1 "Yes"
label values employed work
save survey.dta
use survey.dta
label list
```

The first scan selects storage from the full active relation. The second
writes rows in the same order. Consult the Stata references for
[storage limits](https://www.stata.com/manuals/ddatatypes.pdf),
[names](https://www.stata.com/manuals/u11.pdf#page=16) and
[labels](https://www.stata.com/manuals/dlabel.pdf).

| Active data | On disk and after reloading |
| --- | --- |
| `BOOLEAN`, `TINYINT` | byte (`TINYINT`), booleans as 0 and 1 |
| `UTINYINT`, `SMALLINT` | int (`SMALLINT`) |
| Larger signed and unsigned integers, scale-zero decimals | long (`INTEGER`) within −2,147,483,647 through 2,147,483,620. All integer classes widen through the next storage type as needed to avoid reserved codes, up to double (`DOUBLE`) in the exact range ±2^53. |
| `FLOAT`, `DOUBLE` | float (`FLOAT`) or double (`DOUBLE`). Float widens for values outside the present float range. Nonfinite values and numbers outside the Stata double range fail. |
| `VARCHAR` | Fixed-width UTF-8 through 2,045 bytes, reloaded as `VARCHAR`. Present empty strings and embedded NUL fail. |
| SQL NULL | Numeric system missing or an empty fixed-width string, both reloaded as NULL. |

Convert fractional decimals, dates and unsupported columns explicitly.
There must be 1 to 32,767 columns. Use valid Stata names up to 32
characters and variable labels of 1 to 80 characters. Each value-label
set can contain 1 to 65,536 distinct nonmissing long integer keys with
display text up to 32,000 characters. All sets are included, even without
attachments. Keys are sorted numerically in the file. Attach sets only
to numeric variables. Invalid names, labels or storage fail the whole
save. Calendar display formats, tagged missing codes, strL, model and
panel declarations are outside this contract.

The [optional R check](../../crates/tabdat-runtime/tests/fixtures/stata_save_reference.R)
reads generated files with `readstata13` 0.11.0, independently checking
label attachments, an unattached dictionary, missingness, order, numeric
limits and the maximum UTF-8 field width. From the repository root run
`Rscript --vanilla crates/tabdat-runtime/tests/fixtures/stata_save_reference.R target/release/tabdat-explore-rs`
after building the release binary.

### Publishing files

Existing destinations require `replace`. A refusal preserves the file.
Stata output is completed in a sibling file. A hard link installs a new
file without overwriting a concurrent writer. Replacement uses rename.
A filesystem that cannot install the file returns an error. CSV and
Parquet write through DuckDB and a native failure can leave partial
output. Created parent directories may remain. Neither CSV nor Parquet
stores the label dictionary.

A failed result stream stops later commands. Completed files remain on
disk. See `help save`, `help export` and MIG-0008.

## Competing-risk cumulative incidence

`stcif time cause` returns a `CompetingIncidenceResult` with the source
variable names, candidate and retained row counts, ascending nonzero
`causes` and increasing `steps`. Each step has a `time`, `at_risk`,
`censored`, `survival`, `survival_standard_error` and an `incidence`
array aligned with `causes`. Each incidence entry has the number of
`events` at that time, cumulative `probability` and `standard_error`.

The risk count includes tied events and tied censoring. State probabilities
are right-continuous estimates after the events at that step. Standard errors
use the infinitesimal jackknife with one independent spell per retained row.

## Two-step linear IV GMM

Use `ivregress gmm y [controls], endog(x) iv(z1 z2) robust` or replace
`robust` with `cluster(id)`. Add `noconstant` to omit the intercept.
The [worked examples](../../examples/mma04linear/gmm.md) define the sample,
score covariance, estimator, objectives and rank limits. Observation weights
are unsupported. A failed fit invalidates the previous active estimator.

CLI-v1 has two fit envelopes.

- `LinearGmmResult` reports `estimator: "two_step_linear_gmm"`, `pilot: "2sls"`,
  `outcome`, `predictors`, `exogenous`, `endogenous`, `excluded_instruments`,
  `instrument_names`, `instrument_count` and `include_intercept`. Instrument
  order is constant if included, controls, then excluded instruments.
  `moment_covariance` is `uncentered_row_hc0` or `uncentered_cluster_cr0`.
  Row inference has null `cluster_variable` and `cluster_count`.
- `ClusterGmmResult` retains the [Chapter 22](../../examples/mma22p1panel/gmm.md)
  shape for clustered fits with no constant or controls. It has
  `estimator: "cluster_two_step_gmm"`, `predictors` and `instruments`.
  `author_updated_inverse_information_covariance`, per-term
  `author_updated_standard_error`, `author_updated_j` and
  `author_updated_j_p_value` describe the separate final-residual convention.

Both give `observation_count`, `sample` with original zero-based indices
and groups, ordered `coefficients` with z inference and normal 95% limits,
`covariance_parameter_names`, `fixed_weight_sandwich_covariance`,
`covariance_correction` of 1, `overidentification_df`, `fixed_weight_j`
and `fixed_weight_j_p_value`. J fields are null when L = K. Reference
distributions are `asymptotic_standard_normal` and `asymptotic_chi_square`.

`estat overid` returns `HansenJResult` with `observation_count`,
`parameter_count`, `instrument_count`, `cluster_variable`, `cluster_count`,
`degrees_of_freedom`, `statistic` and `p_value`. The statistic is the minimized
objective with fixed 2SLS pilot weight. It uses the retained model after
data edits. Exact identification fails without discarding that model.

`lincom` and `test` return the ordinary normal and Wald chi-square results
with null residual df. `predict` supports structural `xb`, `residuals`,
`stdp`, `xb se` and `xb interval [level(95)]`. Pointwise limits use the
fixed-weight sandwich at current structural values. The prediction envelope
keeps the normal dataset metadata shape.

### Clustered GMM weight comparison

`estat gmmcompare [, into(TABLE)]` requires the retained `ClusterGmmResult`
design above, with all structural regressors endogenous, no intercept
and one cluster variable. The command reads the fitted sample. With `into`
it also writes a fresh inactive DuckDB table. Failed checks and name
collisions preserve the fit, data, named tables and stored reports.

`GmmComparisonResult` reports `outcome`, `cluster_variable`, `cluster_count`,
`observation_count`, `instrument_count`, ordered `coefficients`, `root_mse`,
`overidentification_df`, `fixed_weight_j`, `fixed_weight_j_p_value`,
`author_updated_j`, `author_updated_j_p_value` and `coefficient_table`.
The last field is dataset metadata or null. Each coefficient has `term`,
`estimate`, `fixed_weight_standard_error` and `author_updated_standard_error`.
The table inserts the zero-based `coefficient_index` and those four fields
in place of `coefficients` and omits its own metadata. Scalar statistics
repeat on every row. Both objective pairs are null at zero excess df.

Only the 2SLS pilot weight enters coefficient fitting and the primary
sandwich. The second SE comes from inverse information using the updated
weight. Both objectives use the same final residuals and asymptotic
chi-square reference. Structural RMSE is √(RSS/(N−K)). The divisor does
not change the uncorrected cluster covariance. See the
[paired example](../../examples/mma22p1panel/hours.md).

## Hausman–Taylor panel IV

`xtreg ..., ht id(unit) time(period) correlated(varlist)` returns a
`HausmanTaylorResult`. The result includes the key variable names, the
selected sample, the within-variation and unit-effect role of each
predictor, the ordered instrument names and the variance components.
The `coefficients` and `covariance` use intercept followed by the
specified predictor order, with model-based standard normal inference.
The result reports `residual_df` for the transformed variance estimate.

`fitted_level`, `residual_level`, `fitted_transformed` and
`residual_transformed` align with `sample.retained_indices`, the
zero-based source positions kept by the fit. `predict ..., xb` and
`predict ..., residuals` materialize population values on current rows.
When the fit has excess instruments, `estat overid` returns a
`SarganResult` for its quasi-demeaned structural residuals.

## Dynamic-panel GMM

`xtabond` returns a `DifferenceGmmResult` with the fitted coefficients,
covariance method and matrix, one-step coefficients, and ordered instrument
names. Each element of `equations` has a one-based source row, unit key,
integer time, observed difference, design and instrument vectors, fitted
difference and residual. Equations are ordered by their position in the
original active data. The result records the count of candidate level rows
and the count of units with at least one retained equation.
The optional `predetermined_predictors` and `endogenous_predictors` arrays
identify covariates with lagged-level instruments.
When `timeeffects` is used, `time_effect_periods` lists the equation periods
for the corresponding `D.time[period]` coefficients and indicator instruments.

`xtabond ..., system` returns a `SystemGmmResult` with `system: true`.
The same `equations` array records the difference block. The additional
`level_equations` array records `source_row`, `unit`, `time`,
`response_level`, `design`, `instruments`, `fitted_level` and `residual`.
Both arrays are in source order and use the same coefficient and instrument
order. With `system timeeffects`, `time_effect_periods` identifies the
periods for the `time[period]` terms in the level basis. `predict ..., xb`
and `predict ..., residuals` continue to materialize changes.

`estat abond` repeats the fit's `serial_correlation` as a
`DifferenceGmmSerialCorrelationResult`. The payload identifies the
outcome, stage and covariance method. The two test entries include
`order`, exact within-unit `pairs`, normal `statistic` and `p_value`.
An unavailable statistic and p-value are JSON nulls.
For system GMM, the pairs use the difference residuals, and the variance
correction uses the stacked unit moments and fitted-stage covariance.

`estat overid` returns `DifferenceGmmOveridResult` with the test method and
its statistic, chi-squared degrees of freedom and upper-tail probability.
The model-based one-step test uses the estimated level-error variance.
The two-step test uses the first-step unit-moment weight. A successful
`xtabond` appears in `status` under the `dynamic_panel` family.
One-step system GMM uses unit-robust covariance. Its overidentification
test becomes available in a two-step fit with positive degrees of freedom.

## SVG category bars

`bar variable, [missing] saving("chart.svg") noopen` publishes a local
`BarPlotResult` in CLI-v1. It reports `path`, `format="svg"`, `width`,
`height`, `variable`, `variable_label`, `include_missing`, `candidate_rows`,
`plotted_rows`, `omitted_rows` and the ordered `categories`. Each category
has `value` (DuckDB VARCHAR or JSON null), a unique display `label` and
a positive `count`. The variable label defaults to the column name.

- Group the full active column by native values and sort by descending
  count, breaking ties by ascending native key. Attached value labels do
  not change groups. SQL NULL is omitted by default. With `missing`, its
  category comes last. NaN, infinities and empty strings are categories.
- `<missing>` denotes SQL NULL. Collisions get suffixes that avoid every
  literal and previously generated label. Empty strings, boundary spaces
  and control characters use quoted display text. Shares use only
  plotted rows. Bar widths are proportional to those shares on a common
  zero-to-one scale.
- From 1 to 60 categories may be drawn. Subtitle and raw category text
  are limited to 80 characters each. Display text after escaping and
  disambiguation is limited to 104. Invalid XML text, unusable paths
  or occupied destinations fail without replacement. Data, labels and
  model state are unchanged. See the
  [fishing comparison](../../examples/mma15p1mnl/bar.md).

## SVG histogram artifacts

`histogram x, saving("figure.svg") noopen [bins=n | discrete] [density] [kdensity]` returns a
`HistogramArtifactResult` after complete SVG publication. The payload
contains `path`, `format`, `width`, `height`, `variable`, `candidate_rows`,
`finite_rows`, `omitted_rows`, `density` and `bins`. Each bin has
`lower`, `upper`, `count` and numeric `density`. The outer `density`
flag selects the vertical scale for the SVG. Both numerical summaries
are included in either mode.

Ten bins are used by default, with an explicit range of 1 through 512
bins. Finite float64 values determine the range and the denominator.
The lower edge is inclusive and the upper edge is exclusive, except
that the final bin also includes its upper edge. Constant samples use
a symmetric half-width of max(0.5, 0.05 times the absolute value).
The area of the density bars sums to one. Counts are unweighted.

With `discrete`, the payload adds `discrete: true`. Bins are centred on
each integer from minimum to maximum, including gaps and singletons.
Edges are half-integers. Values must be integral before float64 conversion,
have magnitude below 2^52 and span at most 512 levels. Omit `bins=n`.
Transparent SVG hit areas expose counts and percentages even at zero height.

With `kdensity`, the payload sets `density: true` and adds `kernel_density`
with `kernel` set to `epanechnikov`, numeric `bandwidth` and ordered `points`
each containing `x` and `density`. The [visit example](../../examples/mma24p2poiscluster/individual_histogram.md)
documents the unit-variance kernel, bandwidth, ties and interpretation.
The calculation uses 2–100,000 distinct finite float64 values and their
exact frequencies. Bar and curve heights share one axis. There is no
reflection, tail correction or renormalization to the displayed range.

The grid includes both exterior bin edges. Set R to the kernel radius
and S to the display span. Start with max(512, ceil(6 S/R)) intervals,
reject values above 16,384, then round up to an even number of intervals
per discrete bin or an even total for continuous data. This includes all
discrete centres. Nonfinite or indistinguishable grids fail before output.
Both new result fields are absent for ordinary histograms.

The command preserves the active data, its order, labels and retained fit.
Provide a new SVG path on a local hard-link-capable filesystem and include
`noopen`. As for other native plots, the complete file is published
without replacing an existing path. The result is additive to CLI-v1.

## Standalone SVG lines

`line y1 [y2 y3 y4] x, saving("figure.svg") noopen [title("text")]` returns
a CLI-v1 `LinePlotResult` after successful publication. `path`, `format` (svg),
`width`, `height`, `candidate_rows`, `x_variable`, `coordinate_precision`
(float64) and `lines` describe the artifact. Each entry of `lines` contains
`variable`, `point_count` and `omitted_rows`, in the requested order. A
single series uses its variable label on the vertical axis. Multiple series
share one scale and have separate labels and stroke patterns. Height depends
on the number of series. There are no scatter marks or jitter fields.

Use one to four unique numeric y columns and a numeric x column. The 10,000
candidate-row cap applies before omissions. Missing or nonfinite x removes
a row from all series. Finite x with an unavailable y breaks only that line.
Each series requires at least one adjacent finite pair after sorting by x and
then original row position. Counts include isolated finite vertices. The SVG
includes the original zero-based indices and numeric coordinates of finite
vertices, so review the artifact before sharing. Wide integers and decimals
may lose precision. Axes use the joint finite range with nominal 5% padding.
Titles and labels are limited to 80 valid XML characters. Tick labels are
rounded and long labels may not fit every font.

Publication and state guarantees are the same as for [scatter](#svg-scatter-artifacts).
The command does not fit a model, change row order or clear retained estimates.
[Worked examples](../../examples/mma-curves/README.md) cover eight graphs and
their independent numerical and geometry checks.

## SVG scatter artifacts

`scatter y x, saving("figure.svg") noopen [lines(p1 p2 p3) jitter(number) title("text")]`
returns additive `PlotArtifactResult`, not a dataset mutation or fitted model.
The CLI-v1 envelope shape/version and all existing results are unchanged. Batch,
script and typed execution share publication; readable text reports the same
counts and conventions. A result is returned only after complete no-clobber
publication. Example data payload for eight candidate rows and one line:

```json
{
  "path": "figure.svg",
  "format": "svg",
  "width": 900,
  "height": 660,
  "candidate_rows": 8,
  "x_variable": "x",
  "scatter": {"variable": "y", "point_count": 6, "omitted_rows": 2},
  "lines": [{"variable": "fitted", "point_count": 7, "omitted_rows": 1}],
  "jitter_y": 0.03,
  "jitter_convention": "deterministic_row_index_pattern_outcome_units",
  "coordinate_precision": "float64"
}
```

These are current-data display samples, not estimation exclusions. Each series
independently selects finite x/its own y; `point_count` means scatter marks or
finite line vertices, not stroke-segment count. Line vertices sort by ascending
x then original candidate-row index; finite x with missing/nonfinite line y
breaks the path. Missing/nonfinite x is omitted because it has no sortable
location. A scatter needs one finite pair and every requested line needs at
least one adjacent finite pair; a requested series is not silently discarded.
There are at most three unique line columns and 10,000 candidate rows.

Numeric coordinates are float64 conversions, not lossless wide integer/decimal
identities. The fixed 900x660 layout uses all displayed values with nominal 5%
padding (constant ranges expand; unrepresentable ranges fail), rounded tick text
and viewer-resolved fonts. Line values, including OLS fits, are not clipped to
[0,1]. Variable labels supply axis/legend labels; labels/title have 1–80 XML-valid
characters, without general long-label/font-metric layout guarantees.

`jitter_y` is a finite nonnegative y-only outcome-unit amplitude, default zero.
For original candidate row i (zero-based, before exclusions/sorting), the display
offset is amplitude * ((73*i mod 251)/125 - 1). This stateless ordinal pattern
is not RNG, Stata percentage jitter, seed state, uncertainty or anonymization.
The SVG embeds raw float64 x/y and display y for scatter marks, plus sorted raw
line vertices/original row indices and coordinate domains. It therefore contains
underlying data even when jittered; review before sharing. No arbitrary SVG,
external asset/script/font, browser opening or raster API is accepted.

Schema/data/render failures leave data, labels, row order and retained model
unchanged and create no artifact. Rendering finishes before filesystem effects;
parents may then be created. A fully written/closed sibling stage is published
by atomic no-clobber hard link, requiring a local hard-link-capable filesystem.
Existing files, directories and symlinks are never replaced. Owned-stage cleanup
is best effort on filesystem/crash failure; this is not crash durability or
atomic publication for the separate CSV/Parquet commands above. Unsupported
extensions/opening/default paths and `replace` are rejected with actionable
errors. Native state/file/concurrency tests and the exact
[Figure14.1 reference/geometry workflow](../../examples/mma14p1binary/README.md)
cover this subset; PNG/other plot families and broad platform/font parity remain
uninstalled/unverified.

## Variance and normality diagnostics

`hettest` and `estat hettest` return CLI-v1 **HetTestResult** after
unweighted, nonrobust OLS with a constant. The complete retained `sample`
includes zero-based positions. `outcome`, `observation_count`, `rhs` and
`directions` identify the auxiliary design. Use the retained fitted values
by default or the expanded slopes with `rhs`. Current columns are never
read. Define q as the direction count and regress squared residuals divided
by RSS/N on those columns and a constant.

- `method` is `normal` by default. `statistic` is half the auxiliary
  `explained_sum_squares`. With `iid` it is N times `auxiliary_r_squared`.
  Both use a chi-squared reference with `df_numerator` q and a null
  `df_denominator`. When all squared residuals coincide the default
  score is zero and R² is null.
- `fstat` uses the joint auxiliary F statistic with denominator df
  N minus q minus one. The two optional methods are mutually exclusive.
  `p_value` is the upper-tail probability for the indicated reference.
- Require 3 to 100,000 observations, 1 to 64 directions, positive
  auxiliary residual df and N times (q+1) squared at most 200 million.
  Zero or unresolved scale, rank loss and undefined requested tests
  fail without mutating session state.

`sktest varlist [if expr] [, noadjust]` returns CLI-v1 **SkTestResult**.
`total_rows` counts the active data and `eligible_rows` the rows passing
the filter. For each of 1 to 64 distinct numeric variables, `rows` records
`variable`, its own `observation_count` and `excluded_incomplete` among
eligible rows. Require 8 to 100,000 finite, nonconstant observations per
variable. A bad variable or unresolved transformation fails the whole
read-only command.

Each row carries `skewness` and non-excess `kurtosis` from moments with
divisor N, signed `skewness_z` and `kurtosis_z`, and two-sided normal
probabilities `skewness_p` and `kurtosis_p`. The transform uses the real
cube root. `raw_chi_squared` sums the two squared statistics. With
`adjusted` true, `chi_squared` applies the Royston correction. Otherwise
`noadjust` leaves the raw sum unchanged. `degrees_of_freedom` is two.
`log_p_value` is minus half the joint statistic, preserved even if
`p_value` underflows. These are approximate univariate diagnostics.
Very low kurtosis can make the transformation unstable. See the
[RAND reference and example](../../examples/mma16p3selection/residuals.md).

## Design condition indices

`condition varlist [if expr] [, noconstant]` and `estat condition` return
CLI-v1 **ConditionResult**. Both are read-only. The former reads distinct
numeric columns and complete finite values after conversion to double.
The latter takes the expanded, unprojected X of a retained OLS, WLS,
diagonal GLS or 2SLS fit. Neither robust covariance nor clustering changes
the definition. For IV this diagnoses the structural columns. Use
`estat firststage` for instrument diagnostics.

- `source` is `current` or `retained`. `estimator` and `weight_variable`
  are null on current data. On a retained fit these identify the estimator
  and any supplied WLS precision or GLS variance variable.
- `total_observations` and zero-based `retained_indices` refer to the
  indicated source. `eligible_rows` counts true filter rows on current
  data and is null for retained fits. `observation_count` is the design N.
- `parameter_names` orders rows of `variance_proportions`. A true
  `include_intercept` puts the constant first. With an intercept the
  current command reserves the name `intercept`.
- Multiply by square roots of effective precisions, then normalize columns
  to unit Euclidean length without centering. The direct one-sided Jacobi
  SVD returns descending `singular_values`. Their squares are `eigenvalues`
  of the scaled cross-product. `condition_indices` divide the largest
  singular value by each in turn. `condition_number` is the last index.
- `rank` counts values above `rank_tolerance` equal to N times binary64
  epsilon times the largest singular value. Indices at or below this
  singular-value threshold are null, including the condition number when
  rank is deficient.
- For each parameter j, normalize the squared right singular vector
  entries `V[j,i]^2 / eigenvalues[i]` to sum to one across components i.
  Text lists shares of at least one half. The full matrix is null when
  deficient or when a singular-value gap is at most the rank tolerance.
  These shares describe the design geometry, independent of the fitted
  covariance estimator.

Require 2 to 64 columns including the optional constant, N at least the
column count and at most 100,000. A zero column, absent fit provenance or
failure to converge within 60 sweeps and 200 million row and column-pair
visits fails without changing data, labels or fits. See the
[RAND design comparison](../../examples/mma16p3selection/diagnostics.md).

## VIF

`estat vif` returns an additive `TableResult` envelope with `data.headers`
(`Variable`, `VIF`) and ordered `data.rows`, including the supplied `mean_vif`
aggregate when available. It preserves the owned table rather than identifying
results by header/label heuristics. A predictor may itself be named `mean_vif`;
rows and labels are not deduplicated. Unavailable/non-finite cells encode as
`null`; finite zero remains numeric. Generic table serialization alone does not admit
commands: SQL has separate JSON admission, while other `estat` forms remain unsupported.

VIF uses **unweighted auxiliary regressions on the retained parent-fit sample**,
with the parent's intercept convention, including after WLS/GLS. It does not
rescan/refit changed current data or modify the dataset/model. Parent fit counts,
estimator and sample metadata remain in the preceding `RegressionResult`.
A lone no-intercept predictor now has VIF/mean-VIF 1: its zero-column auxiliary model
predicts zero, giving SSR = uncentered TSS and R² = 0. The library's all-zero design has
undefined R²; invalid/nonfinite input and general regression rank/zero-parameter rules
still reject as before. Other auxiliary failures remain execution errors. This corrects
the former valid-fit diagnostic failure, so subsequent script/batch commands can proceed
(MIG-0011). JSON null does not distinguish unavailable/infinite cells. See `help estat`.

## Conditional panel logit results

`xtlogit y xvars, fe [robust]` returns CLI-v1 `XtLogitRegressionResult`.
It requires `panel id time` and stores the exact conditional fit. Data include
`outcome`, `predictors`, `id_variable`, `time_variable`, `estimator` =
`conditional_fixed_effects_logit` and `include_intercept` = false.

- `sample.total_observations` counts candidates. `complete_observations`
  and `complete_groups` count finite joint rows and their units. `all_zero_groups`
  and `all_one_groups` count excluded units. `observation_count`, `group_count`
  and `event_count` describe informative rows, units and ones. Thus
  `sample.dropped_observations` includes both incomplete and constant-unit
  exclusions. CLI-v1 omits row indices and unit labels. See
  [MIG-0027](../migration/decisions.md) for the earlier Python count.
- `covariance` is `nonrobust` or `robust` and agrees with the `robust`
  flag. `covariance_method` is `inverse_conditional_information` or
  `unit_score_sandwich_g_over_g_minus_1`, with `covariance_multiplier`
  1 or G/(G−1). `covariance_parameter_names` orders the rows and columns
  of `covariance_matrix`. `coefficients` entries have `name`, `value`,
  `standard_error`, `statistic`, `p_value`, `confidence_lower` and
  `confidence_upper`. The last four are nullable when inference is
  undefined. The reference is standard normal with 95% intervals.
- `log_likelihood` and `null_log_likelihood` condition on the event totals.
  `iterations`, `max_abs_scaled_score` and `max_abs_scaled_newton_step`
  report solver checks. A failed new fit clears estimation.
- `predict v, xb` gives the slope index on current predictors. `pr` and
  `residuals` require matching declared keys and complete current rows,
  conditioning on the observed ones after current joint exclusions.
  Prediction failure preserves estimation and appends no column.

See the [MOM extension](../../examples/mma21p1panel/panel_logit.md)
for constraints and verification.

## Between regression results

`xtreg y xvars, be id(unit) time(year) [robust]` returns CLI-v1
`BetweenEffectsResult`. Explicit or declared keys follow the raw-key audit
[below](#one-way-within-fixed-effects-results). The model uses an intercept
and unweighted numeric columns with distinct names. Both `_cons` and
`intercept` are reserved for the constant. The source may be ragged or
interleaved. A unit with no jointly finite y/X rows drops. Singletons remain.

- `sample` gives original zero-based positions, candidate and excluded
  counts, and unit labels in `cluster_groups`. `observation_count` is the
  retained source count. `group_count` and `mean_fit.observation_count`
  count equally weighted mean rows. `units` carries each key, retained
  count, response mean and ordered predictor means in first retained
  occurrence order. `mean_fitted_values` and `mean_residuals` align to
  those keys. `entity_variable`, `entity_data_type` and `time_variable`
  retain the key specification.
- `estimator` is `between_effects`. `covariance` is `model_based_between`
  or `hc1_between_unit_means`. `covariance_correction` is 1 or G/(G−p−1)
  for p slopes. `covariance_parameter_names`, `covariance_matrix`,
  `coefficients` and `confidence_intervals_95` follow intercept-first order.
  Both covariances use `student_t` with G−p−1 df. The selected-covariance
  joint slope F is `mean_fit.f_statistic`, with `slope_test_numerator_df`
  and `slope_test_p_value`. Singular restrictions can leave the F and p
  null. A zero SE has no t, p or interval.
- `mean_fit` gives the mean regression's centered R², sums, root MSE
  and Gaussian profile likelihood with RSS/G. `overall_correlation_squared`
  and `within_correlation_squared` use the between slopes on original
  levels and unit deviations. Constant series have null correlations.
- G must exceed p+1. Rank failure, nonfinite fit arithmetic, weights,
  `cluster()` and unresolved residual variation are rejected. To avoid
  treating rounding error as precision, require ||e||₂ above
  64 times machine epsilon times (p+1) times the norm of the mean response.
  A failed fit clears the live estimate while preserving stored reports.
- `test`, `lincom` and `estimates store` use the retained fit. `predict`
  (default or `xb`) and `predict ..., residuals` use current predictors and,
  for residuals, the current outcome. Missing or nonfinite inputs/results
  yield NULL. See the [worked comparison](../../examples/mma21p1panel/native_between.md).

## One-way within fixed-effects results

Bounded unweighted `xtreg y xvars, fe id(unit) time(year) [robust | cluster(unit)]`
adds CLI-v1 **FixedEffectsResult**, `estimator: "within_fixed_effects"`. Distinct keys can be declared or explicit. All raw keys are audited (nonmissing/finite,
unique pair, exact numeric integer time) before joint-finite y/X selection and
unit centering. Source order is preserved; gaps/unbalanced units/singletons are
allowed. Invalid rank/DF or runtime fit failures clear stale estimation without
data mutation. Declared keys are preserved.

Fields:
- `outcome`, ordered `predictors`, `entity_variable`, `time_variable`,
  `entity_data_type`, `observation_count`, `group_count`, `slope_count`,
  `absorbed_intercepts` (=G), `df_residual` (=N-G-p), `inference_df` and
  `reference_distribution: "student_t"`.
- `covariance`: `nonrobust` or `cluster(unit)`, selected slope-only
  `covariance_matrix`, explicit `covariance_parameter_names`, ordered
  `coefficients` (`name`, `value`, `standard_error`, `statistic`, `p_value`).
  Classical variance uses RSS/(N-G-p), t/F DF N-G-p. Unit clustering uses grouped
  within scores, multiplier G/(G-1)*(N-1)/(N-p), and t/F DF G-1. `robust` aliases
  unit clustering here, unlike OLS HC1. Optional `cluster` has `variable`,
  `group_count`, `finite_sample_multiplier`,
  `correction_convention: "plm_arellano_sss_nested_unit_effects"` and
  `independence_assumption: "across_units"`.
- `within_r_squared`, `conditional_r_squared` (level fits including unit effects,
  **not Stata overall/between R²**), `root_mse`, `residual_sum_of_squares`,
  `within_total_sum_of_squares`; `minimum_group_size`, `maximum_group_size`,
  `singleton_groups`. Undefined/nonfinite optional measures encode as null.
- `common_intercept` is mean(y)-mean(X)beta on the estimation sample;
  `unit_effect_normalization: "estimation_observation_weighted_zero_mean"` remains.
  Available classical inference sets `common_intercept_inference: "classical_student_t"`
  and adds `common_intercept_statistics` (`name: "_cons"`, `value`, `standard_error`,
  nullable `statistic`/`p_value`, `ci_lower`, `ci_upper`, `confidence_level: 95.0`,
  `degrees_of_freedom: N-G-p`). Additive `normalized_level` has `parameter_names`
  (`_cons` then explicit slopes), `parameters`, full `covariance_matrix`,
  `inference_df` and `reference_distribution: "student_t"`. Existing top-level
  slope arrays remain unchanged. Var(a)=sigma²/N+mean(X)'Vb mean(X) and
  Cov(a,beta)=-mean(X)'Vb, conditional on retained units/design.
  Unit-cluster fits, name collision or unrepresentable/ill-conditioned new covariance retain
  `normalization_point_only` plus `common_intercept_inference_unavailable_reason`;
  no classical variance is substituted into clustered inference. The grand-mean
  contrast must recover sigma²/N within sqrt(f64 epsilon) relative error; otherwise
  the normalized model is withheld without discarding slopes/point fits. Degenerate zero
  variance gives zero SE/point intervals and null t/p. No individual unit-effect
  intervals or implicit intercept restriction are added.
- `unit_effects_f_test`, when present, tests that all unit intercepts are equal
  by comparing pooled and within RSS on the same estimation sample. It contains
  `f_statistic`, `df_num` (=G-1), `df_denom` (=N-G-p), `p_value`, and the
  classical pooled-vs-within reference label. The exact finite-sample F
  calibration assumes independent homoskedastic normal errors. It is withheld
  for unit-clustered fits; `unit_effects_f_test_unavailable_reason` records why.
- `sample` has `total_observations` and `dropped_observations`, not row vectors.
  No adjusted within R², panel/Gaussian likelihood, unit vectors or named FE
  snapshots are emitted. Existing non-FE result shapes remain unchanged.

`LincomResult`/`TestResult` use the retained classical joint normalized model
when available, including `_cons` and intercept–slope cross-covariance; otherwise
retained slopes only. They use the inference DF above even though fit residual
DF remains N-G-p. A real slope named `_cons` keeps that name; in that case no
common parameter is added. Owned moments do not recenter after active-data changes. Predictions append current-row
DOUBLE columns atomically: `xb` (also bare predict) is common intercept+X beta;
`xbu` is retained total unit intercept+X beta; `u` is retained normalized deviation;
`e` and `residuals` both give current y minus xbu. Conditional modes require matching ID name and
exact logical type, not time; xb needs no ID, u needs no y/X. Missing/nonfinite/
unestimated conditional IDs or required numeric cells yield NULL, never zero
effects; overflowing calculations also yield NULL. Retained centers/effects do
not change with current data. Missing columns, type mismatch, existing target
or unsupported modes/intervals preserve fit/data and publish nothing. Existing
`PredictionResult` metadata is unchanged; use export/head to access values.
See [audited Table21.2 Within portion](../../examples/mma21p1panel/README.md).

## Linear panel profile inference

After `xtreg ..., be`, classical `fe`, `re` or `mle`, `predict name, stdp`
and `predict name, xb se` return the pointwise SE of the common or
population index. `predict name, xb interval [level(95)]` returns `name`,
`name_lower` and `name_upper` in a single `PredictionResult`. Current X
is held fixed. Missing or nonfinite predictors give NULL on that row.
The fit's group, time and outcome are unnecessary. Collisions, invalid
types, unavailable level covariance, arithmetic overflow and more than
100,000,000 current rows times squared coefficient count fail atomically.
Individual effects and outcome variation are excluded.

Between uses t with G−K df on the mean regression. Classical FE uses the
observation-weighted normalization and t with N−G−p df. Here K includes
the constant and p counts slopes. Slope-only FE covariance, including
clustered FE, cannot supply a level SE. Existing FE slope inference remains.

Random-effects GLS and marginal ML use the stored beta block and normal
limits. `lincom` returns the usual `LincomResult` with z, two-sided p,
95% limits and null `df_residual`. `test` returns `TestResult` with
`is_chi2=true`, one df per independent restriction and null `df_residual`.
Use `intercept` or an unclaimed `_cons` for the population constant.
A displayed slope named `_cons` takes precedence. Zero-variance contrasts,
singular restrictions and clustered tests with at least G restrictions
fail. Unit effects and variance components are outside this parameter
vector. No data change or refit is required. See the
[Table 24.4 extension](../../examples/mma24p1olscluster/profiles.md).

## One-way random-effects results

`xtreg y xvars, re id(unit) time(year)` returns the existing
`RandomEffectsResult` for balanced Swamy–Arora GLS. Unbalanced retained counts
return the distinct `UnbalancedRandomEffectsGlsResult`; unbalanced Gaussian
marginal ML remains `UnbalancedRandomEffectsMlResult`. Balanced result fields and
the strict balanced statistics entry points retain their existing contracts.

All supported linear RE-GLS and marginal ML variants retain original-sample
random intercepts and quasi-demeaning weights. `predict` still returns one
`PredictionResult` with current dataset metadata. The fit report omits unit
vectors. Export the predicted column to obtain row values.

- Default or `xb` uses current X. `residuals` subtracts xb from current y.
- `theta` and `u` require only the fitted ID. For retained count T_i and
  V_i = sigma_e² + T_i sigma_u², theta is 1 − sqrt(sigma_e² / V_i).
  The random intercept is T_i sigma_u² / V_i times the original mean of y−xb.
- `xbu` adds that intercept to current xb. `e` subtracts xbu from current y.
- Keyed predictions require the same ID name and logical type. They use no
  current time or current group averages. Missing or unseen IDs and missing
  or nonfinite required inputs give NULL. Zero fitted unit variance gives
  zero theta and u on known keys. Incorrect types, missing columns, collisions
  and unavailable retained keys in legacy fit states fail atomically.

The domain state has an optional `unit_predictions` list in first-retained
order with `key`, `observation_count`, `theta` and `effect`. An absent
list reads as empty and preserves prior population prediction. Existing
`fixed_effects_response` and `fixed_effect` wire values continue to represent
`xbu` and `u`. New `idiosyncratic_residual` and `random_effects_theta`
select `e` and `theta`. See the [MOM example](../../examples/mma21p1panel/random_effects_residual_correlations.md).

Unbalanced Swamy–Arora uses a T_i-weighted between regression and the trace
correction
`(sum_i T_i ebar_i² - (G-p-1) sigma_e²) /
(N-tr((Z'WZ)^-1 Z'W²Z))`, where W=diag(T_i) and Z has an intercept plus unit
means. It transforms each retained unit with its own theta_i;
the intercept column is transformed by1-theta_i. The final model-based
quasi-demeaned covariance uses RSS/(N-K), K=p+1. Negative raw unit variance is
clipped to zero while preserving the raw estimate. Singleton units can be kept
when the within/between designs and residual degrees of freedom identify the fit.
Inference is asymptotic normal for coefficients and chi-square for the slope
Wald test; no t/F or few-cluster guarantee is implied.

The unbalanced JSON data includes the existing outcome/predictor/fit/covariance
fields and adds `balanced: false`, `minimum_group_size`, `maximum_group_size`,
`theta_at_minimum_group_size`, `theta_min`, and `theta_max`. Common `group_size`
and `theta` are null. `variance_component_method` is
`unbalanced_swamy_arora`; the `estimator` string is
`unbalanced_swamy_arora_random_effects_gls`. `sample` keeps total and dropped
counts without exposing row vectors. For `cluster(unit)` or its RE-specific
`robust` alias, `covariance` is `cluster(unit)`, covariance convention is
`unit_grouped_quasi_demeaned_scores`, and additive cluster metadata reports the
G/(G-1)*(N-1)/(N-K) multiplier and independence across units. The cluster option
changes covariance/inference, not variance components or coefficients.

For model-based balanced and unbalanced Gaussian marginal ML, `ml.variance_component_inference`
reports observed-information uncertainty for `sigma_e_squared` and, at an interior
fit, `sigma_u_squared`. Each component has an estimate, variance-scale
delta-method `standard_error`, `log_scale_standard_error`, and exponentiated
95% log-Wald `confidence_interval`. The object identifies its asymptotic normal
reference and method. At the zero-unit-variance boundary, `sigma_u_squared` is
null and `sigma_u_squared_unavailable_reason` explains why regular normal
inference is withheld; residual variance uncertainty remains available. These
are model-based interior intervals, not profile intervals or boundary tests.
Interior unit-cluster inference is the separate extension below.

These semantics apply to supported one-way random-intercept workflows with
audited ID/time keys. Weights, time-invariant
predictors, restrictions on variance components, boundary sandwich covariance
and general profile likelihood intervals remain unsupported.
The documented MOM sensitivity
cohort is an altered-sample method check, not a published textbook result.

### Interior RE-ML unit-score covariance

`xtreg ..., mle id(unit) time(year) [robust | cluster(unit)]` supports regular
positive-unit-variance fits for balanced/unequal retained counts. `robust` aliases
clustering on the declared unit. Existing result types, samples, point fits,
likelihood values, coordinate names and predictions are retained. The selected
covariance uses full joint marginal-likelihood unit scores with inverse joint
observed-information bread, multiplier G/(G-1), no N-K scale. Balanced log-variance
coordinates are log(a), log(a+T*u); unequal-count coordinates are log(a), log(u).

The JSON `covariance` is `cluster(unit)` and `covariance_convention` is
`unit_grouped_joint_ml_scores_observed_bread`. `covariance_matrix` is the selected
beta block; `ml.joint_covariance` is the full selected sandwich in the existing
`joint_parameter_names` order. `ml.cluster` adds `group_count` and
`finite_sample_multiplier`. Top-level `cluster` retains variable/count/independence
metadata with `correction_convention:
"gaussian_marginal_ml_full_joint_scores_g_over_g_minus_1"`; GLS keeps its different
correction and convention. Coefficients/intervals remain normal; the slope Wald
reference is asymptotic chi-square(p). Singular slope restrictions yield null
statistic/p with the existing reason field, retaining positive marginal SEs.

`ml.variance_component_inference.method` is
`unit_cluster_joint_score_log_wald`, using the selected full covariance for delta
SEs and exponentiated normal/log-Wald 95% limits. Under within-unit misspecification,
these concern working covariance parameters, not automatically true error-component
variances. Independent units, many-group asymptotics, mean/exogeneity assumptions
and a regular interior optimum remain necessary; there is no few-cluster guarantee.

`ml.likelihood_ratio_p_value` is null with an explicit unavailable reason. The
model-based `ml.unit_variance_test` is omitted and
`ml.unit_variance_test_unavailable_reason` explains the withheld mixture reference.
The raw slope LR/likelihoods remain descriptive; a restricted-null boundary is
allowed. These optional new fields default to absent when reading older/classical
serializations, preserving their prior shape. Non-unit clustering and full-model
zero-unit-variance boundary sandwich requests fail explicitly under the existing
failed-refit model-clearing/data-preservation rule. No silent model-based fallback,
G-1 t/F, survey/multiway inference, or robust boundary reference is supplied.

## Linear inference fields and conventions

Linear JSON results reuse the supplied statistics without recalculation:

- `RegressionResult`: `outcome`, ordered `predictors`, `estimator`, `covariance`,
  `observation_count`, `include_intercept`, `df_residual`, `r_squared`,
  `adjusted_r_squared`, `root_mse`, `sample` and ordered `coefficients`.
  Additive `covariance_matrix` contains the selected coefficient covariance,
  with explicit `covariance_parameter_names` row/column order. It is not a
  design or row-level data matrix. Additive `log_likelihood` is reported only
  for unweighted OLS (including robust/cluster covariance), with
  `log_likelihood_convention: "gaussian_working_model_ml_variance_rss_over_n"`.
  This Gaussian working-density value uses ML variance RSS/N, not the RSS/(N-K)
  variance used for coefficient covariance; it is not Bernoulli likelihood,
  robust LR inference or a cross-family LR test. WLS/GLS/2SLS and zero/nonfinite
  residual variance return null likelihood/convention, rather than inventing
  an unsupported weighted/IV or degenerate convention.
  `sample` contains `total_observations`/`dropped_observations`, or is null when
  unavailable. Coefficients contain `name`, `value`, `standard_error`, `statistic`
  and two-sided `p_value`. Training design matrices/row arrays are deliberately omitted.
  For `ivregress 2sls`, `first_stage` is additive and contains `test` (the
  conventional homoskedastic excluded-instrument partial F),
  `weak_iv_robust_inference_available: false` (these first-stage/coefficient
  summaries do not contain weak-IV-robust inference),
  `joint_ar_postestimation_available` (true for classical/HC1/one-way-cluster fits;
  actual null-specific auxiliary rank/variance checks still apply),
  `scalar_ar_confidence_set_available` (true for nonrobust single-endogenous fits,
  and robust/cluster fits with one endogenous regressor and at most twenty-five excluded
  instruments; numerical/rank/variance validation can still fail),
  `coefficient_inference = "conventional_t_not_weak_iv_robust"`, and ordered
  `rows` with endogenous name,
  excluded instruments, N, numerator/denominator DF, ordinary `partial_r_squared`,
  `shea_partial_r_squared`, F and p-value. Shea's statistic accounts for the other
  endogenous regressors and is independent of the requested covariance on an
  identical sample; with one endogenous regressor it equals ordinary partial R²
  when that diagnostic is defined. Missing/non-finite diagnostic scalars are null.
  OLS results omit `first_stage`.
- `CfRegressionResult` (`cfregress`) carries `outcome`, `exogenous`, one
  `endogenous`, `instruments`, `include_intercept`, `observation_count`,
  `sample` counts, `first_stage_coefficients`, `first_stage_r_squared`,
  augmented `coefficients` and `r_squared`. The last coefficient is the
  generated control. `covariance_parameter_names` orders the full joint
  `covariance_matrix` by `first:` then `main:`. The `covariance` labels
  `nonrobust`, `robust` and `cluster(name)` retain their Python spellings.
  `covariance_method` and `covariance_multiplier` distinguish unadjusted
  system homoskedastic, N/(N−1) row and G/(G−1) grouped stacked inference.
  `cluster` gives the variable and group count when used. Both equations
  use asymptotic normal z, two-sided p and 95% intervals. Unavailable
  inference fields are null. This changes the earlier second-stage-only
  uncertainty. See [sample and inference](../../examples/mma04linear/control_function.md).
  `estat firststage` and `estat endogenous` return `TableResult` with
  `Variable/Metric/Value` and `Test/Metric/Value` respectively. The latter
  tests a zero control coefficient, reports `normal` and `not_available`
  for df, and fails when the test is undefined. `predict`, `xb` and
  `residuals` use the current augmented equation.
- `FirstStageResult` (`estat firststage` after 2SLS) uses the retained
  `outcome`, `exogenous`, `excluded_instruments`, `include_intercept`,
  `observation_count` and complete `sample`. It leaves the current model
  and data unchanged. Its `rows` are in endogenous declaration order.
  Each includes `endogenous`, `r_squared`, `adjusted_r_squared`,
  `partial_r_squared`, `shea_partial_r_squared`,
  `adjusted_shea_partial_r_squared`, `f_statistic`, `p_value` and a
  nullable `unavailable_reason`. Undefined F and p are null, including
  perfect first stages and insufficient cluster rank.
  Write K for `auxiliary_parameter_count` (all instruments including
  controls and any constant), q for `numerator_df` (excluded instruments)
  and d = N − K for `residual_df`. Adjusted Shea equals
  1 − (1 − Shea)(N − 1)/(d + c) with c = 1 for an intercept and 0 otherwise.
  The `test` field distinguishes the covariance choices.
  - `nonrobust` uses `classical_excluded_instrument_partial_f`,
    `denominator_df` d and `covariance_correction` 1.
  - `robust` uses `hc1_excluded_instrument_wald_f`, df d and N/d.
  - `cluster` uses `cr1_excluded_instrument_wald_f`, `cluster_variable`
    and `cluster_group_count` G, df G − 1 and G(N − 1)/((G − 1)d).
    Both cluster fields are null otherwise.
  - `reference_distribution` is `f`. HC1 and CR1 use approximate Wald
    references. The classical F is exact under homoskedastic, independent
    normal first-stage errors conditional on the instruments.
    `weak_iv_robust` is false.
  - `minimum_eigenvalue_method` is `cragg_donald_f`. The classical
    `minimum_eigenvalue` uses the smallest generalized root of the fitted
    first-stage cross-product net of controls relative to the first-stage
    residual cross-product, scaled by d/q. With one endogenous variable
    it is the classical partial F. For robust, clustered, singular or
    undefined cases it is null with a `minimum_eigenvalue_unavailable_reason`.
    No critical values or p-value are attached to the root.
    See [DATA66 and the two housing examples](../../examples/mma04p4ivweak/first_stage.md).
- `WuHausmanResult` (`estat endogenous` after a nonrobust 2SLS fit):
  `test: "wu_hausman_augmented_regression_f"`, `covariance: "homoskedastic"`,
  `null_scope: "all_endogenous_joint"`,
  `null_hypothesis: "all_declared_endogenous_regressors_exogenous"`,
  `weak_iv_robust: false`,
  `assumptions: "valid_instruments_homoskedastic_errors_maintained_model_strong_identification_exact_F_requires_conditional_normality"`,
  ordered `endogenous` and `excluded_instruments`, `observation_count`,
  `numerator_df`, `denominator_df`, `statistic` and upper-tail `p_value`.
  The joint null sets all full-instrument first-stage innovation coefficients to
  zero in an OLS augmentation of the original model. F uses m and N-K-m DF,
  where m is the endogenous count and K the original parameter count including
  intercept. This is not Durbin LM or a covariance-difference/robust Hausman test.
  Just-identification is allowed. Valid instruments, homoskedasticity, maintained
  specification and conventional strong-identification regularity are required;
  exact F additionally requires conditional normality. Endogenous-subset forms
  are unsupported; robust/cluster parents return the distinct result below.
  Auxiliary predictors are rescaled,
  not redefined; all rows/designs come from the retained problem. No 2SLS refit,
  current-data scan or model/data mutation occurs. Rank/DF/finite/variance failures
  and relative innovation/augmented-residual norm at most 1e-12 (see `help estat`)
  are errors, not a claim of exogeneity. Failure to reject does not prove
  exogeneity or instrument validity. Text/scripts expose the same owned result.
- `RobustEndogeneityResult` (`estat endogenous` after HC1/one-way clustered 2SLS):
  `test: "endogeneity_augmented_regression_robust_wald"`,
  `covariance: "robust_hc1"` or `"cluster(variable)"`,
  `reference_distribution: "asymptotic_chi_square"`,
  `null_scope: "all_endogenous_joint"`,
  `null_hypothesis: "all_declared_endogenous_regressors_exogenous"`,
  `weak_iv_robust: false`,
  `assumptions: "valid_instruments_maintained_linear_model_strong_identification_independent_rows_or_independent_clusters_many_clusters_required_no_few_cluster_guarantee"`,
  ordered `endogenous`/`excluded_instruments`, `observation_count`,
  `auxiliary_parameter_count`, `auxiliary_residual_df`, `covariance_correction`,
  nullable `cluster_group_count`, `degrees_of_freedom`, `statistic`, `p_value`.
  Tests all m first-stage innovation coefficients jointly in retained-design
  augmented OLS, with HC1 N/(N-Kaux) or CR1 G/(G-1)*(N-1)/(N-Kaux), Kaux=K+m.
  Auxiliary residual DF is correction metadata, not an F denominator; Wald uses
  asymptotic chi-square(m). This is not an exact F, robust score/GMM C, subset,
  few-cluster or weak-IV procedure. Valid instruments and conventional strong
  identification are required. Uses retained cluster IDs, not current columns;
  no data/model mutation or 2SLS refit. Classical innovation/variance/rank guards
  still apply; singular/rank-limited Wald covariance fails, not a reduced test.
  Text/scripts expose the same result. Failure to reject proves neither
  exogeneity nor instrument validity.
- `RobustOveridScoreResult` (`estat overid` after robust or one-way clustered
  2SLS): `test: "wooldridge_residualized_instrument_overid_score"`,
  `covariance: "independent_row_uncentered_score_opg"` or
  `"one_way_cluster_uncentered_group_score_opg_cr0"`,
  `covariance_correction: 1.0`,
  `reference_distribution: "asymptotic_chi_square"`, `weak_iv_robust: false`,
  `null_hypothesis: "overidentifying_restrictions_hold_given_maintained_model"`,
  `assumptions` states independent rows or independent groups/many-group
  asymptotics as selected by the parent fit,
  ordered `endogenous`/`excluded_instruments`, `observation_count`,
  `instrument_parameter_count` L, `structural_parameter_count` K,
  `degrees_of_freedom` q=L-K, `statistic` and upper-tail `p_value`.
  Clustered results additionally include `cluster_variable` and
  `cluster_group_count`; these fields are absent for independent-row results.
  For independent rows, regress ones without an intercept on retained structural
  residuals times q independent directions from (I-P_Xhat)Z, where Xhat=P_Z X;
  N-RSS is computed as the fitted projection norm. Independent-row score OPG is
  uncorrected, not parent HC1. For a clustered parent, the score columns are summed within the
  retained groups; the test is T' V^-1 T, with T the sum of grouped scores and V
  their uncentered CR0 outer-product sum. It has no parent CR1 finite-sample
  multiplier. The chi-square(q) reference assumes independent rows or, for the
  cluster path, independent groups and many-group asymptotics; there is no
  few-cluster guarantee. This is not Hansen J, classical Sargan, a finite F,
  survey test or weak-IV-robust inference. No fit/data mutation, row selection
  or structural refit occurs. Just-identification, singular Z/Xhat/score spaces,
  zero/nonfinite structural residuals, insufficient clusters and auxiliary DF
  failures are errors; rank is not silently reduced. Rejection may mean invalid
  instruments or misspecification; failing to reject proves neither validity
  nor identification. Text/scripts expose the same result.
- `SarganResult` (`estat overid` after an overidentified nonrobust 2SLS fit):
  `test: "sargan_n_r_squared"`, `covariance: "homoskedastic"`,
  `reference_distribution: "asymptotic_chi_square"`, `weak_iv_robust: false`,
  `null_hypothesis: "overidentifying_restrictions_hold_given_maintained_model"`,
  `assumptions: "homoskedastic_errors_correctly_specified_maintained_model_strong_identification"`,
  ordered `endogenous` and `excluded_instruments`, `observation_count`,
  `degrees_of_freedom`, `statistic` and upper-tail `p_value`. Statistic is
  N*(u'P_Z u)/(u'u), with retained structural residuals and full instrument design;
  uncentered N*R² also defines noconstant behavior. DF = excluded instruments minus
  endogenous regressors. No N-K correction, Basmann, robust Hansen J or exact F.
  Strong-identification asymptotics, homoskedasticity and the correctly specified
  maintained model are required. Just-identified fits, zero or nonfinite residual
  variance and auxiliary rank/DF/numerical failures are errors. Robust and
  clustered parents return the distinct score result above, not Sargan.
  No sample rescan, 2SLS refit or state mutation occurs. Rejection can reflect
  invalid instruments or model misspecification; failure to reject does not prove
  instrument validity or resolve weak identification. The external AER example
  in `examples/cigarettes_iv/` records independent numerical and sample evidence.
- `AndersonRubinResult` (`estat ar, null(...)` after a nonrobust 2SLS fit):
  `test: "anderson_rubin_joint"`, `covariance: "homoskedastic"`,
  `null_scope: "all_endogenous_joint"`, `weak_iv_robust: true`, `assumptions`,
  ordered `endogenous`/`null_values`, `excluded_instruments`, `observation_count`,
  `numerator_df`, `denominator_df`, `statistic` and upper-tail `p_value`.
  Null values specify every endogenous coefficient in fit order. Included exogenous
  coefficients are unrestricted nuisance parameters. F uses q excluded instruments
  and N − rank[W,Z] residual DF, not 2SLS residual DF. Valid instruments and
  homoskedasticity are required; exact finite-sample F also requires conditional
  normality. Retained fit data are used without refitting 2SLS or mutating state.
  Wrong-sized/nonfinite nulls and undefined auxiliary variance/rank/DF are errors.
  Robust/cluster parent fits instead produce the distinct result below. No confidence-set or endogenous-subvector inference
  is implied; ordinary coefficient/tests remain conventional. The preceding
  first-stage availability flag remains false for those conventional summaries;
  the separate joint-AR availability flag advertises this post-estimation command.
- `RobustAndersonRubinResult` (`estat ar, null(...)` after an HC1 or one-way
  clustered 2SLS fit): `test: "anderson_rubin_joint_robust_wald"`,
  `covariance: "robust_hc1"` or `"cluster(variable)"`,
  `reference_distribution: "asymptotic_chi_square"`,
  `null_scope: "all_endogenous_joint"`, `weak_iv_robust: true`, `assumptions`,
  ordered `endogenous`/`null_values`, `excluded_instruments`, `observation_count`,
  `auxiliary_parameter_count`, `auxiliary_residual_df`, `covariance_correction`,
  optional `cluster_group_count` (null for HC1), `degrees_of_freedom`, `statistic`
  and upper-tail `p_value`. No denominator DF/F reference is reported. Auxiliary
  OLS regresses y-X_endog*b0 on included exogenous variables and all excluded
  instruments, then tests the complete excluded block with unrestricted
  auxiliary residual-score sandwich covariance. K_aux includes any intercept;
  HC1 correction is N/(N-K_aux), CR1 is G/(G-1)*(N-1)/(N-K_aux). The full Wald
  statistic uses asymptotic chi-square(q), with q equal to the excluded-instrument
  count. Assumes valid instruments, a correctly specified linear model and
  independent rows (HC1) or independent clusters and many-group asymptotics (CR1).
  This is neither an exact finite-sample test nor a few-cluster guarantee.
  Rank-limited restriction covariance (including q >= G), invalid nulls and
  auxiliary design/variance/DF failures are errors; restrictions are never dropped
  to manufacture a p-value. Retained sample/design/groups are used without 2SLS
  refits, current-column reads or state mutation. Broader multiple-instrument
  robust confidence sets and less-conservative endogenous-subvector tests remain
  unsupported. The synthetic
  `examples/robust-ar/` workflow records independent numerical/sample evidence.
- `AndersonRubinConfidenceSet` (`estat ar, ci [level(95)]`): scalar nonrejection
  set for exactly one endogenous coefficient, leaving included-exogenous
  coefficients unrestricted. Fields: `test: "anderson_rubin_scalar_confidence_set"`,
  `covariance: "homoskedastic"`, `weak_iv_robust: true`,
  `endogenous_nuisance_policy: "none_single_endogenous_only"`, `assumptions`,
  `endogenous`, `excluded_instruments`, `confidence_level` (percent),
  `observation_count`, `numerator_df`, `denominator_df`, `critical_f`, `shape`
  and ordered `intervals` with `lower`/`upper` bounds. Finite endpoints are closed;
  **null lower/upper means negative/positive infinity**, not an unavailable
  estimate. Shapes: `bounded`, `disjoint`, `all_real`, `empty`, `lower_ray`
  ((-inf, upper]), `upper_ray` ([lower, +inf)), `singleton` ([b,b]). Empty sets
  have no intervals; all-real sets have one interval with both bounds null.
  Analytic quadratic inversion uses no finite grid/truncation. Confidence levels
  are finite and strictly between 0 and 100. This homoskedastic result type
  rejects multi-endogenous and robust/cluster fits. Rank/DF/nonfinite/range failures and auxiliary residual
  variance that cannot remain positive for all nulls are errors, not empty sets
  (see `help estat` for the relative 1e-12 innovation-norm policy). Assumptions and
  retained sample/state semantics match the homoskedastic joint test; use the
  projected result below to leave other endogenous coefficients unrestricted.
- `RobustAndersonRubinConfidenceSet` (`estat ar, ci [level(95)]` after an HC1 or
  one-way clustered fit): robust scalar nonrejection set for exactly one
  endogenous regressor and one excluded instrument, with included exogenous
  coefficients unrestricted. It reports
  `test: "anderson_rubin_scalar_robust_confidence_set"`,
  `covariance: "robust_hc1"` or `"cluster(name)"`,
  `reference_distribution: "asymptotic_chi_square"`,
  `weak_iv_robust: true`, the endogenous/instrument names, level, N, auxiliary K
  and residual DF, correction, optional cluster count, `degrees_of_freedom: 1`,
  critical chi-square, `shape` and `intervals`. It analytically inverts the HC1/CR1
  auxiliary Wald test and uses the same interval shape and infinity conventions
  as `AndersonRubinConfidenceSet`. HC1 assumes independent rows; CR1 assumes
  independent groups with many-group asymptotics. Neither has a finite-sample or
  few-cluster guarantee. Multiple excluded instruments use the distinct result
  below; multiple endogenous regressors, robust projection and HAC/survey
  covariance are unsupported for this one-instrument result.
  Degenerate auxiliary-score covariance, rank, DF, cluster or numerical-range
  failures are errors. The retained sample/design/groups are used without
  refits, current-column reads or state mutation.
- `RobustMultipleInstrumentAndersonRubinConfidenceSet`
  (`estat ar, ci [level(95)]` after an HC1 or one-way clustered fit): robust
  nonrejection set for exactly one endogenous regressor and two through twenty-five
  excluded instruments, with included exogenous coefficients unrestricted. It reports
  `test: "anderson_rubin_multiple_instrument_robust_confidence_set"`, selected
  covariance, `reference_distribution: "asymptotic_chi_square"`,
  `weak_iv_robust: true`, endogenous/instrument names, level, N, auxiliary K and
  residual DF, correction, optional cluster count, and degrees of freedom equal
  to the excluded-instrument count (two through twenty-five), critical chi-square,
  `shape` and ordered `intervals`. Shapes include `multiple` for three through
  twenty-six components; null bounds mean negative or positive infinity. The boundary
  has degree at most 2q (up to degree fifty for twenty-five instruments), and is
  isolated through derivative roots without a finite search grid. Repeated/ambiguous roots, singular or ill-conditioned score
  covariance, rank, DF, cluster and numerical-range failures are errors. HC1
  assumes independent rows; CR1 assumes independent groups and many-group
  asymptotics, with no finite-sample or few-cluster guarantee. More than twenty-five
  instruments are unsupported by this result type. It remains a scalar result
  for one endogenous regressor; the separate robust projected result below is
  bounded to exactly two endogenous regressors and two excluded instruments.
  HAC/survey covariance remain unsupported. The retained sample/design/groups
  are used without refits, current-column reads or state mutation.
- `SubsetAndersonRubinResult` (`estat ar, subset(names) null(values)`)
  and `SubsetAndersonRubinConfidenceSet` (`estat ar, subset(name) ci [level(95)]`)
  follow homoskedastic multi-endogenous 2SLS. Both return
  `test: "anderson_rubin_subset"`, `covariance: "homoskedastic"`,
  `reference_distribution: "asymptotic_chi_square_upper_bound"`,
  `weak_iv_robust: true`, `assumptions` and
  `endogenous_nuisance_policy: "minimize_joint_ratio_under_null"`.
  `tested_endogenous` follows the request. `nuisance_endogenous` and
  `excluded_instruments` follow fit order. `observation_count`,
  `auxiliary_parameter_count` and `auxiliary_residual_df` use the retained
  full instrument design, including controls and any constant.
  `degrees_of_freedom` subtracts the number of nuisance slopes from the
  number of excluded instruments. The test returns matching `null_values`,
  `statistic` on the chi-square scale and `p_value`. Inversion returns
  `confidence_level`, `critical_chi_square`, `shape`, `intervals` and
  `all_real_conservative_fallback`. A strictly negative nuisance direction
  gives the full line with the flag false. Numerically ambiguous curvature
  gives the full line with the flag true. Both commands require at least
  one tested and one unrestricted endogenous coefficient, independent
  nuisance innovations and positive adjusted residual variance. Failures
  preserve state. See [the DATA66 example](../../examples/mma04p4ivweak/ar_subset.md)
  for assumptions and the rank failure.
- `ProjectedAndersonRubinConfidenceSet`
  (`estat ar, ci coefficient(name) [level(95)]` after a nonrobust multi-endogenous
  2SLS fit): analytic projection of the joint homoskedastic AR nonrejection region
  onto one named endogenous coefficient, leaving all other endogenous coefficients
  unrestricted. It reports `test: "anderson_rubin_projected_scalar_confidence_set"`,
  `coverage: "at_least_confidence_level_by_projection"`, the selected `coefficient`,
  ordered `nuisance_endogenous`, instruments, level, N, F numerator/denominator DF,
  critical F, `shape`, `intervals`, and
  `all_real_conservative_fallback`. The joint-region critical value uses
  F(q, N − rank[W,Z]); the projection is at least nominal and can be conservative.
  If unit-diagonal-scaled nuisance curvature has a Cholesky pivot at or below
  1e-12, the all-real set is returned conservatively and the fallback field is true.
  Valid instruments and
  homoskedastic errors are required; exact finite-sample coverage also requires
  conditional normality. Robust/cluster covariance, multidimensional regions and
  the less-conservative subvector AR test remain unsupported. The command uses the
  retained fit sample/design and does not mutate state.
- `RobustProjectedAndersonRubinConfidenceSet`
  (`estat ar, ci coefficient(name) [level(95)]` after an HC1 or one-way CR1 fit):
  closed conservative projection of the full robust joint AR region for exactly
  two endogenous regressors and two excluded instruments, leaving the other
  endogenous coefficient unrestricted. It reports
  `test: "anderson_rubin_projected_scalar_robust_confidence_set"`, selected
  `covariance`, `reference_distribution: "asymptotic_chi_square"`,
  `weak_iv_robust: true`, `coverage: "at_least_confidence_level_by_closed_projection"`,
  `projection: "closed_conservative_envelope"`, `closure_conservative: true`,
  the coefficient/nuisance/instrument names, level, N, auxiliary K and residual
  DF, HC1/CR1 correction, optional group count, `degrees_of_freedom: 2`, critical
  chi-square, `shape`, ordered `intervals`, and
  `all_real_conservative_fallback`. The boundary polynomial has total degree at
  most four in the target/nuisance coefficients; target cells are partitioned
  by resultant roots and roots where nuisance-polynomial coefficients vanish,
  without a finite grid. Singular points are included only through the closed
  conservative envelope; a covariance singular throughout the null plane is an
  error, while numerical boundary/covariance ambiguity yields an all-real
  fallback. CR1 requires at least three groups and independent groups with
  many-group asymptotics; no finite-sample or few-cluster guarantee is made.
  Other endogenous/instrument dimensions, HAC and survey covariance remain
  unsupported. The retained sample/design/groups are used without refits or
  state mutation.
- `PredictionResult`: `dataset`, using the existing load metadata shape; follow
  with head/tail to inspect values. Current prediction kinds are xb/residuals.
- `LincomResult`: `label`, `estimate`, `standard_error`, `statistic`, `p_value`,
  `ci_lower`, `ci_upper`, `ci_level`, `df_residual` (supplied Student-t inference
  for linear models; null for normal-reference Poisson/NB2 combinations).
- `TestResult`: ordered `constraints`, `statistic`, upper-tail `p_value`, `df`,
  `df_residual`, `is_chi2`; false means F with numerator/residual denominator DF.
  Binary logit/probit and Poisson/NB2 restrictions set `is_chi2: true`, use `df`
  as chi-square degrees of freedom and leave `df_residual` null. NB2 restrictions
  cover mean coefficients and use the mean block of its full joint covariance.

The current least-squares engine reports fit residual DF N − P. Nonrobust/HC1
coefficient and `lincom` Student-t inference and `test` F denominators use N − P;
clustered coefficient/`lincom` inference and `test` F denominators instead use
G − 1, where G is the number of retained clusters. Thus `RegressionResult`'s
`df_residual` remains N − P while clustered `LincomResult`/`TestResult` report
G − 1 in their inference `df_residual` fields.
`robust` means HC1 (N/(N − P)); `cluster(name)` uses covariance correction
G/(G − 1) × (N − 1)/(N − P). Reporting changes none of these conventions.

Finite statistics are JSON numbers; unavailable/non-finite values are null,
not zero. IV uses complete cases over the outcome, included and endogenous
regressors, excluded instruments, and requested cluster variable. Its first-stage
partial F is a relevance diagnostic, not weak-IV-robust inference; ordinary 2SLS
coefficient tests do not resolve weak identification. Samples and inference remain
estimator/mode-specific; reference tests cover named fixtures, not every accepted mode.

## Script exit categories

Script execution (`-f` or a positional script) exits 0 on success, 1 for command
execution/preflight or recursive inclusion failures, 2 for invalid script syntax,
directives, macros or control structure, and 3 for script-loading failures or a
missing data file. Nested failures retain the child source location and category.
Classification comes from the error source, not words such as “not found” or
“expected” in diagnostics. These deliberate corrections replace the old
message-based heuristic; JSON envelope fields and diagnostic text are unchanged.
Batch `-c` exit behavior is unchanged.

## Mean comparisons

Interactive mean comparisons now display the existing bounded `ttest` results:
`ttest x == 0` (one-sample), `ttest x == y` (paired), `ttest x, by(group)`
(pooled equal-variance), and `ttest x, by(group) welch` (unequal-variance;
`unequal` is an alias). `help ttest`/`?ttest` and `--json --help-topic ttest`
explain these forms, samples and limits; discovery links the packaged topic.
Output includes ordered sample summaries, fixed 95% Student-t intervals, the
mean/difference null, t statistic, reference DF (fractional for Welch), and
left-/two-sided/right-tail probabilities. Paired samples use joint complete
finite observations; independent samples exclude invalid tested values and
missing group keys. Independent group labels are rendered, then sorted as strings;
the contrast is the first label minus the second, not input-row or numeric key order.

Independent difference rows show `NA` for N because the owned legacy field is
not a sample count; real group counts and reference DF are shown separately.
Undefined statistics display `NA`, not invented zeros. Rendering does not change
calculations, samples, data, or the saved regression. Nested interactive `run`
streams these results; default quiet batch output is unchanged, with readable `--text` as a separate opt-in.

CLI-v1 JSON also supports all four bounded `ttest` forms. `TtestResult.data`
contains `varname1`, nullable `varname2`/`by_variable`, `is_paired`, `is_welch`,
`null_value`, `reference_distribution: "student_t"`, `ci_level: 95.0`,
`group1_stats`, nullable `group2_stats`/`combined_stats`, `difference_stats`,
`t_statistic`, `degrees_of_freedom`, and `p_left`/`p_two`/`p_right`.
Each summary contains `name`, `count`, `mean`, `standard_error`,
`standard_deviation`, `ci_lower`, and `ci_upper`. Counts are integer observation
counts, except independent difference `count` is null; its legacy DF/zero field
is deliberately not exposed as N. Sorted rendered-label order defines group1 minus
group2; paired tests use varname1 minus varname2. One-sample differences
report the tested mean, not the mean minus the null. Group intervals use their
own sample DF; the tested interval and probabilities use the supplied reference
DF, including fractional Welch DF. Missing summaries and non-finite statistics
serialize as null; finite zero remains a number. Rendering and serialization do
not change the estimation sample or saved model.

## Missingness and finite samples

`missing [variables]` now reports owned missingness rows in the shell and
CLI-v1 JSON. `MissingResult.data` contains `missing_definition: "sql_null"` and
ordered `rows` with `variable`, `data_type`, `total`, `missing`, `nonmissing`,
and `missing_percent`. Default order follows the loaded schema; explicit order
and repeated variables are preserved. Counts remain integer JSON numbers and
finite percentages are unrounded; non-finite percentages serialize as null.
An empty relation keeps the existing zero-count/0% convention.

Missingness means SQL NULL **after loading**. Stored NaN/infinity, empty strings
and sentinel codes are nonmissing; CSV loading can first turn empty fields into
NULL. `summarize`, `ttest`, and `regress` exclude non-finite numeric inputs
separately. Each summary variable uses one finite, non-NULL sample for count,
mean, sample SD (N-1), and extrema. All-invalid samples report count zero and
undefined statistics; singleton SD is undefined. Filtering preserves exact
integer/decimal extrema without casting the aggregate input. Very large finite
values can still overflow native aggregates; broader numerical stability is not
claimed. This deliberately corrects formerly poisoned/failed non-finite summaries
without changing result field shapes or finite-data behavior. Reporting
is read-only, retains types/data/model state, and streams in nested scripts.
Local CSV, Parquet and supported Stata files load eagerly into DuckDB.

## Local Stata input

`use source.dta` returns the existing `LoadResult` for the active DuckDB
relation. Column order and source row order are preserved. Stata byte,
int and long map to `TINYINT`, `SMALLINT` and `INTEGER`, float and double
map to `FLOAT` and `DOUBLE`, and fixed-width strings map to `VARCHAR`.
Stata numeric missing codes and empty fixed-width strings become NULL.
The imported variable labels and defined integer value-label sets are
available through `label list`. The stored active relation and label
state change only after all rows and supported metadata are read.

The adapter uses the MIT-licensed Rust `dta` crate, pinned to 0.6.0.
The validation covers original release 110 data and modern release 118
UTF-8 and tagged-missing storage. The read scope uses fixed-width
columns and preserves numeric calendar values in their original units.
See [saving Stata files](#saving-stata-files) for release 118 output.

## Column profiles

`codebook [variables]` now reports owned column profiles in the shell and
CLI-v1 JSON. `CodebookResult.data` contains `missing_definition: "sql_null"`,
`example_limit: 3`, `examples_nonfinite_encoding: "null"`, and ordered `rows`
with `variable`, `data_type`, `nonmissing`, `missing`, `distinct`, and `examples`.
Schema/requested order and duplicates are preserved. Distinct counts use native
non-NULL semantics; examples are up to three non-NULL scan values and can repeat.
Empty/all-NULL profiles have empty example arrays.

JSON examples reuse preview scalar encoding: integer numbers, exact decimal
strings, base64-prefixed bytes, and null for non-finite floats. Thus an encoded
null example can be a selected non-NULL NaN/infinity, not SQL missingness. The
terminal displays those non-finite examples directly. Types/counts, scans, data,
and model state are unchanged; unsupported composite example conversions still
fail meaningfully rather than produce a false profile.

## BootstrapOlsResult

IID and cluster OLS pairs results add `data.estimate_se_ratios`. Every
entry has a zero-based `coefficient_index`, the matching `name` and a nullable
`ratio` of the original estimate to the B−1 bootstrap SE. Slopes come first
and an included intercept comes last. With `noconstant` the list is in
coefficient order. The [availability rules](#poisson-pairs-bootstrap-ratios)
are shared with the Poisson reports. These values have no assigned t or
normal distribution. The [household example](../../examples/mma24p1olscluster/household_bootstrap_ratios.md)
also reads two distinct FE and RE bootstrap summaries via SQL.

`bootstrap y xvars, seed(integer) [reps(200) noconstant]` returns a read-only
`BootstrapOlsResult` with estimator `iid_pairs_bootstrap_ols`, current complete
sample metadata, outcome/predictor/intercept information, N/B, exact decimal-text
u64 seed and versioned RNG identifier. Coefficients carry original estimate,
bootstrap mean, bias, bootstrap SE and percentile95 bounds; covariance parameter
names and the full B-1 covariance matrix use the same order. Interval method is
`percentile_r_type7`; no analytic t/normal p-values or installed-fit replacement.
A failed replicate produces an indexed execution error, not partial uncertainty.
The pinned Python command catalogs remain unchanged as historical fixtures;
the native catalog permits table creation for the explicit `coefdraws` option.

## Poisson pairs bootstrap ratios

`ClusterBootstrapPoissonResult`, `ConditionalPoissonBootstrapResult`,
`GammaPoissonBootstrapResult` and `NormalPoissonBootstrapResult` include
`data.estimate_se_ratios` in CLI v1. Each entry carries `coefficient_index`
(zero-based within `data.coefficients`), the matching `name` and a nullable
`ratio`. Divide the original `estimate` by its B−1 bootstrap `standard_error`.
A zero SE, nonfinite input, overflow or nonzero estimate rounded to zero by
division yields JSON `null` and terminal `NA`. An exact zero estimate with
positive SE yields zero. These descriptive quotients have no associated
test law, degrees of freedom or p-values.

The list orders slopes as specified, then the intercept if present,
then the joint RE log variance if present. Conditional FE has slopes
only. The `coefficients`, `covariance_parameter_names`, covariance matrix
and replicate arrays keep their original order. See the
[three whole-commune lists](../../examples/mma24p2poiscluster/individual_bootstrap_ratios.md).

## ClusterBootstrapOlsResult

`bootstrap y xvars, cluster(unit) seed(integer) [reps(200) noconstant]` returns
flat CLI-v1 `ClusterBootstrapOlsResult`, estimator `cluster_pairs_bootstrap_ols`.
Common coefficient, covariance, ratio, seed and sample fields match `BootstrapOlsResult`. Additive cluster fields are `cluster_count`,
`cluster_sizes` in first-seen retained order, `cluster_order` equal to
`first_seen_complete_case`, and `replicate_observation_counts` in replication
order. Each draw selects G whole groups with replacement; unbalanced groups
produce variable replicate N. Keys support numeric/text/boolean values, exact
integer/decimal identity, merged floating signed zeros and excluded floating
NaN/infinity; other types fail. Complete-finite y/X and nonmissing keys jointly
define the sample. The cap is `G × largest_cluster_size × B × K² ≤ 200,000,000`.

This is current-column OLS with fixed supplied transforms, not automatic FE/RE,
wild/residual or survey resampling. B-1 covariance/SE and fixed type7 percentile95
intervals do not provide a few-cluster or nominal-coverage guarantee. Any failed
replication aborts without discard/redraw or retained-model/data mutation.

## Ordered OLS coefficient draws

Append `coefdraws(new_table)` to the IID or `cluster(unit)` OLS or
quantile pairs bootstrap to write a new session table. Whole-entity Gaussian identity GEE
also supports this option for `model(gaussian_exchangeable_gee)` and
`model(gaussian_ar1_gee)`. The default remains read-only.
For `quantiles`, K counts all fitted coefficients at all quantiles.
The terms are quantile-major, such as `q0.25:intercept` and `q0.25:x`.
An optional two-quantile `contrast` retains the same individual coefficients
with no additional contrast rows. The active table, its
metadata, the latest fitted model
and saved estimates stay in place. A name collision, failed refit or write
error leaves no partial table.

The CLI result keeps its usual type and fields. Only a successful request
adds `data.coefficient_draws` with `table_name`, `dataset`, `replicate_base`
(1) and `coefficient_index_base` (0). The new table has B × K rows, ordered
by replicate and then coefficient index. Use `use new_table` to activate it.

| Column | Type | Meaning |
| --- | --- | --- |
| `replicate` | BIGINT | One-based random draw sequence before percentile sorting |
| `observation_count` | BIGINT | Rows fitted including repeated observations or groups |
| `coefficient_index` | BIGINT | Zero-based position in `coefficients`, intercept first when included |
| `term` | VARCHAR | Corresponding coefficient name |
| `estimate` | DOUBLE | Refit coefficient for this draw |

These are paired coefficient vectors. Joining runs by replicate is meaningful
only when the resampling units, ordered samples, generator and seed agree.
See the [four manual matrices](../../examples/mma21p1panel/manual_bootstrap_matrices.md).

### Ordered Gaussian GEE coefficient draws

`Ar1GaussianGeeBootstrapResult` and `ExchangeableGaussianGeeBootstrapResult`
use the same table layout. The rows contain exactly the existing
`replicate_coefficients` in draw order. These use `_cons` for the intercept
(OLS uses `intercept`). The AR(1) count stays fixed on its balanced grid.
The exchangeable count follows `replicate_observation_counts` for the actual
entity copies. The original rho, scale and all refitted moments remain in JSON.
See the [three GEE matrices](../../examples/mma21p1panel/gee_bootstrap_matrices.md).

## Conditional quantile regression

`qreg y xvars [, quantile(value) robust | cluster(unit) noconstant]` returns CLI-v1
`QuantileRegressionResult`. Its `data` contains outcome, ordered predictors,
include_intercept, quantile, observation_count, ordered coefficients (intercept
first when present), covariance_matrix/covariance_parameter_names, check_loss,
nullable null_check_loss/pseudo_r_squared, sparsity, sparsity_observation_count,
bandwidth_probability, solver_iterations, relative_duality_gap,
max_score_violation and sample `{total_observations,dropped_observations}`.
Coefficient fields are name, value, standard_error, statistic, p_value, ci_lower
and ci_upper. No retained design or individual sample mapping is serialized.

Convention fields are `estimator: "linear_conditional_quantile"`,
default `covariance: "iid_location_hall_sheather_residual_spacing"`,
`reference_distribution: "asymptotic_standard_normal"`, confidence_level 95 and
`solver: "clarabel_0.11.1_rust_qdldl_dual_lp_qr_polish"`. Covariance has no
finite-sample multiplier. The default local spacing design uses ranks divided by N-K.

The mutually exclusive `robust` and `cluster(unit)` options select
`robust_hc0_hall_sheather_uniform_kernel` or
`cluster_cr0_hall_sheather_uniform_kernel` in `covariance`.
For either option, `sandwich` contains `median_absolute_deviation` (raw),
`residual_bandwidth` (half-width), `zero_residual_tolerance` and
`zero_residual_count`. Within that tolerance a residual contributes score
factor `tau`. The fields `cluster_variable`, `cluster_count`, `min_cluster_size`
and `max_cluster_size` are null for independent observations. Cluster sizes
use the retained rows after dropping missing or nonfinite keys.
`sparsity_observation_count` counts residuals within the half-width inclusive.
`sparsity` reports the marginal reciprocal density, `2*half_width*N/count`.
Covariance uses the full local design cross-product. The default result
omits `sandwich`. Typed `QregCommand` accepts an optional `cluster_variable`
which is omitted when absent. The existing `robust` field now requests
independent-score inference. A missing or invalid key, fewer than two
retained clusters, invalid bandwidth or a deficient local design fails the
requested fit. See the [commune example](../../examples/mma04p2qreg/sandwich.md).

Loss is `sum(r*(tau-I[r<0]))`; the intercept null uses an empirical type-1
quantile. Null loss/pseudo R² are absent without an intercept (or pseudo R²
without a positive null loss). These are not likelihood fields.

Sample preparation uses the ordered joint complete-finite numeric cases.
If the active design lacks rank for QR polishing, exact copies sharing
both outcome and design may combine dual slack at both endpoints.
Numerically close rows remain distinct. This leaves the LP, score,
residual and gap checks in force on the original sample.
QuantileFit is retained separately from legacy Quantile ModelState, so linear
fit APIs and existing serialized command fields are unchanged. Status reports
family quantile, with no invented linear regression metadata. Bare/current-row
`predict` uses xb. Point xb and residuals follow linear NULL/NaN/infinity
arithmetic. A failed new fit clears old inference.

Within the retained fit `lincom` returns `LincomResult` with z statistics,
normal 95% limits and null `df_residual`. `test` returns `TestResult` with
`is_chi2=true`, `df` equal to the number of independent restrictions and
null `df_residual`. Both use the selected full covariance in the displayed
order. `intercept` names the fitted constant. `_cons` aliases it unless a
regressor has that name. Zero-variance contrasts, singular restrictions
and clustered tests with at least as many restrictions as groups fail.

`predict name, stdp` and `predict name, xb se` write the same SE.
`predict name, xb interval [level(95)]` publishes `name`, `name_lower` and
`name_upper` together. These are pointwise normal confidence limits on a
conditional quantile at current X. They do not cover future responses.
Only current numeric predictors are required. A missing or nonfinite
predictor yields NULL for the uncertainty request. The shared bound of
100,000,000 current rows times squared coefficient count applies.
Prediction and restriction errors preserve data and fit. See the
[profile example](../../examples/mma04p2qreg/inference.md). Weighted and
survey inference, margins and named quantile reports remain unsupported.
Use `sqreg` for restrictions across quantiles.
See `help qreg` and the [household workflow](../../examples/mma04p2qreg/README.md)
for numerical bounds, assumptions and independent evidence.

## Retained joint conditional quantiles

`sqreg y xvars, quantiles(values) seed(integer) [reps(200) cluster(unit) noconstant]`
returns CLI-v1 `JointQuantileResult`. This native `read` command keeps
active data intact and replaces estimation. A failed fit clears estimation.
Require 2–19 increasing finite quantiles from .05 to .95 and unweighted
numeric columns with plain predictor names. The sample, common IID row
or whole-cluster pairs draws, seed string, work limits, B−1 covariance
and marginal type-7 percentile summaries follow `QuantileBootstrapResult`.
The read-only `bootstrap` syntax keeps its own result and state behavior.

`equations` follows the grid. `coefficients` and
`covariance_parameter_names` use percentile prefixes such as
`q05__intercept`, `q12_5__x` and `q50__x`. A fit retains common unsorted
draws privately. `restriction_reference` is `student_t_and_wald_f`,
`approximate_inference` is true and `inference_df` uses `inference_df_rule`
of `observations_minus_parameters_per_equation` (N−K) or `clusters_minus_one`
(G−1). There is no further covariance multiplier.

`lincom` and `test` project the same draws before computing the contrast
covariance. They return ordinary `LincomResult` and `TestResult` with
`df_residual` set to the reference df. Require independent restrictions
with positive, numerically resolvable variation, fewer than B and, for
clusters, fewer than G. The number of restrictions times total parameters
times B cannot exceed 100,000,000. `predict` requires `equation(name)`
and supports `xb`, `stdp`, `xb se`, `xb interval [level(95)]` and
`residuals` with `PredictionResult`. Current missing or nonfinite inputs
yield NULL. Residuals alone require the outcome. Limits are pointwise
t limits for the fitted conditional quantile. The fitted equations need
not preserve quantile order at every X. Prediction and restriction
errors preserve the current table and fit. See the
[paired inference example](../../examples/mma04p2qreg/joint.md).

## Bounded binary maximum score

`maxscore binary_y continuous_x` adds CLI-v1 `MaximumScoreResult` for one
numeric exact-0/1 outcome, one numeric predictor and an intercept. Jointly
missing/nonfinite rows are omitted; a finite nonbinary outcome in an otherwise
usable row fails. The runtime exhaustively scores both threshold directions
between distinct observed X values and both constant classifiers. There are no
weights, additional predictors or probability model.

`data` contains `outcome`, `predictor`, `sample` counts, and a nested `result`
with N, event/correct counts, empirical score, unit-norm intercept/slope,
confusion counts, every tied maximizing region, the selected rule and retained
row classifications. The top-level method metadata is
`estimator: "binary_maximum_score_exhaustive_one_predictor"`,
`coefficient_normalization: "euclidean_unit_norm"`,
`inference: "not_provided"`, and `probability_predictions: false`. The
normalized coefficient vector is a deterministic scale representative, not an
identified scale parameter. Confusion counts refer to the selected rule; tied
maximizers can have different confusion cells.

After a successful fit, `predict target, class` appends numeric 0/1
classifications for current rows in physical order; missing/nonfinite current X
values produce NULL. It returns the ordinary `PredictionResult` dataset
metadata, not row values. The prediction can be inspected or persisted with
`head`, `tail`, `save` or `export`. Bare `predict` remains xb for other installed
families, and a maximum-score fit accepts only explicit `class` prediction.

This result contains no covariance, SE, test, p-value, confidence interval or
probability. The author's approximate 50-replication standard errors are not
reported. The independent [MMA §14.7.5 workflow](../../examples/mma14p1binary/README.md)
checks both source maximizing regions and all 630 classifications against Base
R. Batch and script JSON admission includes `maxscore`.


### Joint IID and whole-cluster pairs-bootstrap quantiles

`bootstrap y xvars, quantiles(.25 .5 .75) [cluster(unit)] seed(integer) [reps(200) noconstant] [coefdraws(table)]`
returns CLI-v1 `QuantileBootstrapResult`, estimator
`iid_pairs_bootstrap_joint_quantiles`, or
`whole_cluster_pairs_bootstrap_joint_quantiles` with `cluster(unit)`. Existing
OLS bootstrap result/command shapes remain unchanged; typed commands use
`QuantileBootstrapCommand` wrapping its common bootstrap options and original
numeric quantile spellings. Plain requests omit `draw_table` and have
read-only effects. With `coefdraws`, the command declares read and write
effects and adds [draw table metadata](#ordered-ols-coefficient-draws).
Neither form installs or clears a retained fit. See the
[original DTA replay](../../examples/mma04p2qreg/original_dta.md).

The result contains outcome/predictors/intercept, N, ordered normalized quantiles,
B, exact decimal-string seed, versioned RNG, confidence_level95 and
interval_method `percentile_r_type7`. Coefficient rows contain name, estimate,
bootstrap_mean, bias, standard_error, ci_lower/ci_upper. Covariance names/order
are quantile-major, intercept then predictors; names are `q{normalized tau}:name`.
The full covariance includes cross-quantile blocks from common row or cluster
draws, with `covariance_convention=common_iid_pairs_b_minus_1` or
`common_whole_cluster_pairs_b_minus_1` and `simultaneous_coverage=false`. Clustered
results additionally report `cluster_variable`, `cluster_count`, first-appearance
ordered `cluster_sizes` and one `replicate_observation_counts` value per draw.
No analytic p-value/reference distribution is implied by marginal percentile
bounds. Singular covariance is retained rather than regularized. Optional
`contrast(variable)` is accepted only with exactly
two quantiles and adds a `contrast` object; the field is omitted when the option
is absent, preserving the serialized result shape. Its `parameter`, `lower_quantile`, `upper_quantile`
and `estimate` identify the higher-minus-lower original coefficient difference.
The `standard_error` is the B-1 sample SD of shared-replicate differences. When
inference is available, `statistic` is normal z, `p_value` is two-sided,
`reference_distribution` is `asymptotic_standard_normal`, `interval_method` is
`normal_wald`, and `ci_lower`/`ci_upper` form the normal 95% interval. These
nullable inference fields are null with `inference_unavailable_reason` for zero
or unrepresentable variance; zero variance retains standard_error 0. This is
one coefficient contrast, not a general restriction or simultaneous test.

CLI sample reports total/dropped counts; owned Rust results also retain the
complete-case source-index map. The same ordered finite/type rules and local
xoshiro256++/SplitMix64 draw contract as IID OLS apply. Weights are rejected.
Whole-cluster pairs resampling requires at least three retained clusters and
assumes independent sampled clusters with many-cluster asymptotics; it does not
claim few-cluster or survey inference. Any original or replicate fit failure
aborts without redraw or partial results. Numerical/work limits and statistical
assumptions are in help bootstrap.

## Quantile slope plot

`qregplot y xvars, coefficient(x) quantiles(values) seed(integer) [reps(200) noconstant cluster(unit) simultaneous] saving("file.svg") noopen [title("text")]`
returns CLI-v1 `QuantileSlopePlotResult` in batch and script execution. The
read-only command calculates one selected slope from the ordered joint
complete-finite current sample, common row or group pairs draws and an OLS
reference on the same sample/design. It does not change active data, labels,
named reports or retained fit. Estimation/rendering finish before filesystem
effects. Publication writes a complete sibling stage and then uses an atomic
no-clobber hard link; existing files, directories and symlinks are never
replaced. The destination filesystem must support local hard links. Stage
cleanup is best effort after filesystem or crash failures; this is not a
crash-durability guarantee, and parent directories may be created after render.

By default `data.analysis` reports `outcome`, ordered `coefficient`, normalized
`quantiles`, `observation_count`, `replications`, the exact decimal-text `seed`,
versioned `rng`, `confidence_level: 95`,
`reference_distribution: "asymptotic_standard_normal"`, `critical_value: 1.96`,
`band_method: "pointwise_normal_fixed_1.96"`,
`covariance_convention: "common_iid_pairs_b_minus_1"`,
`simultaneous_coverage: false`, `ols_coefficient`, ordered `points`, and
`sample: {total_observations,dropped_observations}`. Each point has
`quantile`, original-sample `estimate`, bootstrap `standard_error`, and fixed
`lower`/`upper` endpoints. `data.path`, `format`, `width` and `height` describe
the SVG artifact.

`cluster(unit)` resamples G whole groups in first-seen complete-case
order. Missing keys also exclude rows from the OLS reference. The
`estimator` becomes `whole_cluster_pairs_bootstrap_quantile_slope_bands`,
`covariance_convention` becomes `common_whole_cluster_pairs_b_minus_1`,
and `cluster_variable`, `cluster_count`, `cluster_sizes` and
`replicate_observation_counts` accompany the fit. At least three groups
are required. Apply the row and work bounds to G times the largest
group size. Inference presumes many independent groups.

With `simultaneous`, `simultaneous_coverage` and `approximate_inference`
are true. `coverage_scope` is `one_slope_on_requested_grid`. For
`band_method` of `simultaneous_grid_sup_t_type1` and
`reference_distribution` of `bootstrap_max_absolute_standardized_deviation`,
compute the largest absolute standardized deviation from the original
coefficient in each shared draw using that quantile's B−1 bootstrap SE.
`critical_value` is the order statistic at one-based `critical_value_rank`
of ceil(.95 B). Multiply it by each SE to get the half-width. The SVG
marks every evaluated point. Between-grid positions, other slopes and
OLS are outside the family. Unresolved variation or a zero critical value
fails before publication. Both options work together or separately.
See the [commune comparison](../../examples/mma04p2qreg/bands.md).

Quantiles must contain 2–19 strictly increasing values from .05 through .95;
replications are 2–5000 (default 200). The underlying fit requires N>K,
N≤10,000, K≤32 and N×K²≤10,000,000; the joint bootstrap also bounds
N×K²×Q×(B+1) at 100,000,000, where K includes the intercept. Predictors are
unweighted numeric columns, and `coefficient()` must select one listed
predictor. Robust score, factor, interaction, weighted and survey variants
are unsupported. The bootstrap SE is the square root of a diagonal in the joint
common-draw covariance with B−1 denominator. The default uses the author's fixed
`estimate ± 1.96 × SE` pointwise normal-approximation rule; it does not claim
simultaneous coverage or a survey-design interpretation. See
`help qregplot` and the [MMA Figure 4.1 workflow](../../examples/mma04p2qreg/figure_4_1.md)
for sample, limits and independent R/SVG evidence.
Terminal output includes retained/candidate/dropped counts, quantiles, seed/RNG,
the OLS reference and every point estimate, standard error and endpoint.
