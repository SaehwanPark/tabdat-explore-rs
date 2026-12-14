# bootstrap

`bootstrap y xvars, seed(integer) [reps(200) noconstant] [cluster(unit)] [quantiles(values) [contrast(variable)]] [coefdraws(table)]`

By default, compute a read-only pairs-bootstrap OLS report on CURRENT complete-finite
outcome/predictor rows, with an intercept unless noconstant is specified. At
least one slope is required. The existing OLS sample/type rules apply; there are
no weights, analytic robust covariance modes, factors or if clauses on this bounded command.
Without cluster(unit), do not pairs-resample person-years when independent units are people. For a
Between regression, first form the audited person means and resample those rows.

The explicit unsigned64-bit seed is REQUIRED; a script's context-only seed does
not initialize this command. Replications are integers2..5000 (default200), with
N*replications*K² <=100,000,000 for IID mode, K including the intercept. Original OLS must be
identified with N>K. Without cluster(unit), each draw samples N whole (y,X) records with replacement.
Any replicate rank/numerical failure aborts with its index: no discarded draws,
redraws or conditional-on-success uncertainty. Full-rank exact fits are allowed.

RNG contract: xoshiro256++ initialized from the seed via SplitMix64, pinned
rand_xoshiro0.7.0; each index uses next_u64(), rejecting values >=
(u64::MAX-u64::MAX%N), then taking remainder N. The local stream restarts on each
command. There is no global stream consumption or cryptographic use. Identical
seed/sample order/design/replications give the same draws under this versioned
contract and stable physical sample order; changing row order changes the sample-index mapping.
The canonical backend enables preserve_insertion_order; this command uses a
plain SELECT projection of the active materialized relation, with no joins/groups. Seed is decimal
text in CLI-v1 JSON, preserving exact identity beyond IEEE754's integer range.

Report original coefficients, replicate means, bias (mean-original), bootstrap
SE/full covariance with B-1 denominator (possibly singular) and fixed95% percentile intervals using
R type7 linear interpolation. There are no analytic normal/t p-values or BCa,
basic/studentized intervals. Finite B has Monte Carlo error; percentile intervals
are not a finite-sample or coverage guarantee. This is not residual/parametric,
weighted/survey, wild or time-block resampling, nor generic command-prefix syntax.

Data/order/labels/current fit/named reports stay unchanged on success or failure.
The bootstrap report is not installed as a fit or covariance for predict/test.
Fit `regress` explicitly if you need predictions or analytic post-estimation.
JSON returns BootstrapOlsResult; terminal/text displays the same report.

See examples/mma21p1panel/README.md for the seeded Between person-mean workflow.

With cluster(unit), first select joint complete-finite outcomes/predictors and
nonmissing keys; floating NaN/infinite keys are excluded. Numeric/text/boolean
keys are supported; wide integer and decimal identities are exact, floating
signed zeros share a group. Other key types fail. Group order is first appearance
in the retained sample, with original within-group row order. At least two
groups are required; no few-cluster accuracy guarantee is supplied.

Each replication draws G groups uniformly with replacement and appends all
member (y,X) rows for each selected group, including duplicated blocks. RNG
rejection uses G in place of N. Unbalanced group sizes imply variable replicate
N, reported for every replication. The work cap uses
G*largest_group_size*replications*K²<=200,000,000 before fitting; the IID
work cap remains100,000,000.
ClusterBootstrapOlsResult adds first-seen cluster_sizes/count/order and replicate
observation counts to the common report; IID BootstrapOlsResult is unchanged.

Supplied transformations are fixed: this is OLS on current columns, not an
automatic within/RE fit or re-estimation of variance components. For the bounded
manual-program within workflow, joint-case person means are computed first and
whole persons are resampled afterward. No retained model or analytic test
covariance is installed.

## Inspect individual OLS and Gaussian GEE refits

```text
bootstrap y x, cluster(person) seed(10001) reps(500) coefdraws(refits)
use refits
sql SELECT term, stddev_samp(estimate) AS bootstrap_se FROM active GROUP BY term
```

For IID or whole-cluster OLS and quantiles, and for whole-entity Gaussian
exchangeable or AR(1) GEE, `coefdraws(table)` stores the actual replicate coefficients in
a new session table. GEE names the intercept `_cons` and OLS uses `intercept`.
The original data remain
active. Use a fresh identifier. An invalid name, existing table or failed
replication leaves the data, fit and registry unchanged. No file is written.
To save the draws, activate the table and use `export`.

Rows are in `replicate` order (1 through B), then `coefficient_index`
order (from 0 as in the covariance matrix). `term` is the parameter name,
`estimate` is the refitted value and `observation_count` is that replicate's
N including repeated clusters. The original point fit is separate. When
combining coefficient draws, match on the replicate number and check the
sampling unit, order and seed. This table omits individual sample indices.

## Reading OLS and Poisson bootstrap ratios

IID and cluster OLS and the four whole-group Poisson reports also list
original estimates divided by bootstrap standard errors. Read slopes first, then the intercept when
fitted and finally any log variance. These ratios are descriptive only.
The terminal shows NA for zero SE or an unrepresentable quotient. JSON
keeps the existing coefficient and covariance order and adds
`estimate_se_ratios` with zero-based `coefficient_index`, `name` and a nullable
`ratio`. No t or normal reference distribution is assumed.

## Whole-cluster pooled Poisson

`bootstrap y xvars, model(poisson) cluster(unit) seed(integer) [reps(200)]`

This explicit model selects a read-only unweighted pooled Poisson report, not
OLS or a command prefix. An intercept and cluster(unit) are required;
noconstant, quantiles, contrast, offsets and weights are not supported. Counts
must be exact nonnegative integers at most2^53−1 on the joint complete-finite
outcome/predictor/cluster sample, using the same loaded-type checks as poisson.
Fit the original pooled Poisson and then refit all coefficients on each of B
whole-group copies. Repeated groups are duplicated blocks; group membership is
not a fixed/random effect. Any original/replicate rank, zero-outcome,
numerical-boundary or convergence failure aborts without redraw or a partial
report; the bounded solver is not a general analytic separation/existence test. The original data and any retained fit/named reports remain unchanged.
Fit poisson explicitly before this command if predictions are needed.

Bounds: B=2..500 (default200), G=2..256, K<=16 including the intercept,
G*largest_group_size<=40,000 and G*largest_group_size*B*K²<=2,500,000,000,
using checked arithmetic. This is a conservative work bound, not a runtime
promise; the underlying Poisson iteration limit applies to every refit.
The existing continuous local xoshiro stream and first-seen cluster ordering
apply; this mode additionally aborts if a replication needs more than G+1024
RNG words. Independent clusters are assumed. Bootstrap covariance is B−1 and
intervals are marginal type7 percentile95; finite B has Monte Carlo error. No
normal/t p-values, BCa/studentized intervals, few-cluster guarantee, survey
weights/design or causal inference are supplied.

CLI-v1 `ClusterBootstrapPoissonResult` includes the full covariance, original
and replicate coefficients, replicate sizes and ordered zero-based cluster
indices for every draw. `cluster_labels` and `cluster_sizes` are in first-seen
complete-case order; each index selects the corresponding label and size.
Labels are exact internal key strings, not necessarily display formatting: for
example DECIMAL `9007199254740993.1` is `90071992547409931e-1`.
The seed is decimal text. Terminal output shows the original/mean/bias/SE and
intervals; the full matrix and draw audit are available in JSON. See
examples/mma24p2poiscluster/individual_pooled_bootstrap.md for the bounded
Chapter24 individual workflow and independent evidence.

## Whole-group conditional Poisson FE

`bootstrap y xvars, model(conditional_poisson) cluster(unit) seed(integer) [reps(200)]`

This read-only report refits the existing conditional Poisson fixed-effects
model: cluster(unit) is BOTH the FE identifier and the resampling unit. There is
no common intercept; noconstant, quantiles, contrast, offsets and weights are
unsupported. As in xtpoisson, every raw unit key must be nonmissing and finite,
including keys on rows omitted for missing y/X; supported numeric, boolean and
text types preserve exact group identity. Joint-finite selection happens before
checking exact counts 0..100000. Groups with zero selected count totals are
excluded BEFORE defining the bootstrap frame; positive singletons remain but
contribute no slope information. Group order is first-seen among retained
positive-total complete cases. Current data and any retained model/named reports
are unchanged; fit xtpoisson separately for prediction.

Each replication samples G original retained groups with replacement and
refits all slopes with a distinct FE identity for each copied group. B=2..500
(default200), G<=512 with G>K, K=1..16 slopes, G*largest_group_size<=40000,
and G*largest_group_size*B*K²<=2500000000. Checked limits are conservative;
the underlying FE fit also enforces its original sample, rank, numerical and
convergence guards. Any failure aborts the entire report without redraw; the
bounded optimizer is not a general proof of existence or identification.
At most G+1024 RNG words may be used per replication. The same local stream,
B−1 covariance, type7 marginal percentile95 and seed serialization as pooled
Poisson apply. Finite B has Monte Carlo error; no BCa/studentized interval,
analytic bootstrap p-value, RE, few-group coverage, survey or causal inference
is claimed.

CLI-v1 `ConditionalPoissonBootstrapResult` includes original slopes, full
covariance, every replicate's slopes and N, and ordered zero-based group draws.
`cluster_labels`/`cluster_sizes` are in first-seen positive-total order, and
`zero_total_group_count`/`zero_total_observation_count` disclose the exclusion.
Labels use exact internal key strings, not necessarily display formatting.
Terminal output gives slope/mean/bias/SE/interval summaries. See
examples/mma24p2poiscluster/individual_conditional_fe_bootstrap.md for the
bounded Chapter24 workflow and its independent evidence. The source-sized
Chapter23 patents B500 workflow (324 positive firms) is documented at
examples/mma23p1pannonlin/native_conditional_fe_bootstrap.md, including independent
R refits and RNG checks. Conditional FE and shared-gamma RE permit512 groups;
pooled Poisson retains its256-group bound.

## Whole-group shared-gamma Poisson RE

`bootstrap y xvars, model(gamma_poisson_re) cluster(unit) seed(integer) [reps(200)]`

This read-only report refits the existing shared-gamma Poisson random-effects
model. The cluster(unit) is BOTH the shared-effect group and resampling unit;
every sampled copy gets a distinct shared gamma effect, so copies of the same
source group are not merged. Joint-finite cases define the frame; zero-total
and singleton groups remain. Every raw group key must be nonmissing and finite,
including on rows omitted for missing y/X. Numeric, boolean and text types
preserve exact group identity. Selected counts and group totals must be exact
integers 0..100000. Group order is first-seen among complete cases. All
intercept/slopes and ln(alpha) are refit; this is not independent-row NB2,
conditional FE, a posterior-effect forecast or a retained bootstrap model.
Fit xtpoisson ..., re separately for marginal predictions.

B=2..500 (default200), G<=512 with G>K, K=slopes+2 joint parameters including
intercept and ln(alpha), slopes1..14, G*largest_group_size<=40000 and
G*largest_group_size*B*K²<=3000000000. Checked limits are conservative; the
underlying RE fit also enforces its original sample, count-total, rank,
dispersion, information and convergence guards. Every failed original or
replicate fit aborts without partial report, redraw or pooled-model fallback;
the bounded optimizer is not a general existence or separation test. At most
G+1024 RNG words may be used per replicate. The same local stream, B−1
covariance, marginal type7 percentile95 and seed serialization as the pooled
Poisson bootstrap apply. Finite B has Monte Carlo error; no BCa/studentized
interval, analytic bootstrap p-value, survey inference, few-group guarantee or
causal inference is claimed. Offsets, weights and noconstant are unsupported.

CLI-v1 `GammaPoissonBootstrapResult` includes original joint parameters, full
covariance, every replicate's coefficients/N and ordered zero-based group
indices; `cluster_labels`/`cluster_sizes` follow first-seen complete-case order.
`zero_total_group_count` and `singleton_group_count` disclose original groups.
Labels are exact internal key strings, not necessarily display formatting.
Terminal output gives the same parameter/mean/bias/SE/interval summaries.
Data, labels, named reports and retained fit remain unchanged on success or
failure. See examples/mma24p2poiscluster/individual_gamma_re_bootstrap.md for
the bounded Chapter24 workflow and independent validation evidence. The
Chapter23 source-sized B500 workflow (346 firms, including22 zero-total firms)
is at examples/mma23p1pannonlin/native_gamma_re_bootstrap.md: independent R
joint refits/full covariance and raw-score/RNG/empirical identities validate
all three parameters, including nuisance ln(alpha). Historical RNG/SE/interval
parity is not claimed.

## Whole-entity Gaussian AR(1) GEE

`bootstrap y xvars, model(gaussian_ar1_gee) cluster(unit) time(period) seed(integer) [reps(200)] [coefdraws(table)]`

Resample complete entities from the current unweighted, balanced panel on
2–10 consecutive exact integer periods. The intercept and all slopes are
included. Each draw samples the original number of entities in first-seen
entity order. Each copy keeps the original period grid and contributes
separately to the GLS and Pearson moments. The intercept, slopes, working
rho and scale are re-estimated in each replicate.

The report gives B−1 coefficient covariance and type-7 percentile 95% intervals.
CLI-v1 also includes every ordered draw index, coefficient vector, rho and
scale. The command accepts 2–500 replications, with
`rows * replications * (slopes + 1)^2 <= 50000000`, and uses the other
AR(1) sample and solver bounds in `help xtgee`. A failed point fit aborts
the report at the offending replication without redraw. The active data,
retained fit and named reports are preserved.

## Pooled-pivot GEE stability

`bootstrap y xvars, model(gaussian_pooled_pivot_gee) diagnose cluster(unit) time(period) seed(integer) [reps(200)]`

Check how often score periods change when whole entities are drawn with
replacement. Specify `diagnose` explicitly. Use a complete balanced Gaussian
identity-link design with an intercept and the same 2–10 time values for
each entity. The original point fit must succeed. As for `xtgee` with
`moments(pooledpivot)`, all periods enter the scale and candidate moments.
Only the selected positive-pivot block enters the coefficient equation.

Each attempt starts from pooled OLS and estimates a fresh working matrix.
Repeated selections are separate full-length copies. An unsuccessful
refit keeps its draw and reason. The next attempt uses the next draw.
The terminal counts selections among converged attempts. JSON gives
first-seen labels, zero-based sampled indices, each status, successful
point coefficients, scale, score periods, iterations and convergence check.
The limit is 2–500 attempts with `rows * K^2 * attempts <= 50000000`.

Changes of score periods and failed fits complicate inference. Even when
all draws converge this diagnostic supplies no resampling SEs, intervals
or `coefdraws()` table. It preserves the live fit and session data.
For analytic uncertainty conditional on the original selected periods,
fit `xtgee` separately and inspect its working and unit sandwich reports.

## Whole-entity Gaussian exchangeable GEE

`bootstrap y xvars, model(gaussian_exchangeable_gee) cluster(unit) seed(integer) [reps(200)] [coefdraws(table)]`

Resample complete entities from the current unweighted Gaussian identity-link
design with replacement. The command has no time key: each entity contributes
all of its selected rows, and repeated selections receive distinct copied
entity identities. The intercept, slopes, working exchangeable correlation
rho and Pearson scale phi are re-estimated for every draw. Unbalanced entities
and singleton entities are admitted when at least one within-entity pair exists
and the number of entities is greater than the parameter count.

The report gives B−1 coefficient covariance and type-7 percentile 95% intervals.
CLI-v1 also includes first-seen complete-case entity labels and sizes, ordered
zero-based draw indices, copied observation counts, every replicate coefficient,
rho and scale. The command accepts 2–500 replications, with
`G * largest_selected_entity_size * K^2 * reps <= 50000000` and at most 40000
copied rows. A failed original or replicate point fit aborts without redraw or
partial output. The active data, retained fit and named reports remain unchanged.

Factors/interactions, weights, offsets, noconstant, quantiles and contrast are
unsupported. Finite B has Monte Carlo error; no BCa/studentized interval,
analytic bootstrap p-value, survey/few-group guarantee or causal inference is
claimed. This report is a whole-entity pairs bootstrap, not an IID row,
residual, wild or pooled fallback.

## Whole-group normal-log-effect Poisson RE

`bootstrap y xvars, model(normal_poisson_re) cluster(unit) seed(integer) [reps(200)]`

Read-only joint coefficient/log-variance pairs bootstrap of the mean-zero Gaussian
log-effect model, not mean-one gamma RE or conditional FE. cluster(unit) defines
both the shared effect and resampling unit. Every repeated selection has a fresh
independent effect; zero-total and singleton groups remain. Joint-finite y/X
cases define the frame; every raw key must still be nonmissing/finite, even on
omitted rows. Exact numeric, boolean and text group identities are preserved.
No offsets/weights/noconstant/quantile/contrast/robust options. Counts and group
totals must be exact integers0..100000. Fit `xtpoisson ..., re distribution(normal)
id(unit)` separately when owned population predictions are wanted.

B=2..500 (default200),1..14 slopes, joint K=slopes+2, G>K and G<=512. Original
normal fit uses80/96 GH nodes and all its existing bounds: candidateN<=40000,
176*candidateN*K²<=20000000, full design rank, log variance strictly(-8,8),
linear predictors[-40,40], representable population means and strict joint
score/undamped-step/positive observed-information/paired-quadrature gates.
Every copy uses the fixed176/208 pair and the original joint raw coefficient/
log-variance point converted to its own RMS design. This is one deterministic
initializer, not a failed-fit retry, prior retained model or precision option.
Conservative guards BEFORE fitting require G*largest_group_size<=40000,
384*G*largest_group_size*K²<=20000000 and the same work times B<=3000000000.
These are workload guards, not exact CPU operation counts. No tolerance is
relaxed for resampling; any failed original/copy aborts without partial report,
redraw, failed-copy dropping, covariance repair or pooled fallback.

CLI-v1 `NormalPoissonBootstrapResult` has ordered zero-based draw indices,
first-seen complete-case labels/sizes, every joint replicate coefficient/N,
full B-1 covariance and original point/mean/bias/SE/marginal type7 percentile95
intervals. Profiles and `original_joint_estimate_raw_to_copy_rms` initializer
are explicit. lnsigma2=0 means variance1, not no heterogeneity; its percentile
interval is not an invented natural-sigma interval. There are no analytic
bootstrap p-values, BCa/studentized intervals, survey/few-group/causal guarantees.
Finite B has Monte Carlo error. Data/labels/named reports/retained fit remain
unchanged on success AND failure; bootstrap does not become the prediction model.

The bounded patents source/control workflow, independent R evidence and current
raw-equation audit status are documented at
examples/mma23p1pannonlin/native_normal_re_bootstrap.md.
This is a native resampling extension of the normal model, not one of the five
bootstrap blocks in the author program or historical/table/chapter parity.

## Joint conditional quantiles

For a retained model with cross-quantile `lincom`, `test` and selected
`equation()` predictions, see `help sqreg`. It uses common pairs draws
and t and F reference distributions for restrictions. The following
report leaves the current model in place.

`bootstrap y xvars, quantiles(.25 .75) [cluster(unit)] [contrast(x)] seed(integer) [reps(200) noconstant] [coefdraws(table)]`

Use `coefdraws(table)` to inspect paired coefficient draws in a fresh
session table. The active data and retained model remain unchanged.
`term` includes the quantile, as in `q0.25:x`. Match within `replicate`
to form a slope difference before computing its standard error.
The table contains refitted coefficients. It excludes derived contrasts.
A failed replication stops the request without publishing any rows.

```text
bootstrap y x, quantiles(.25 .75) contrast(x) seed(10101) reps(200) coefdraws(pairs)
use pairs
sql SELECT replicate, term, estimate FROM active WHERE term IN ('q0.25:x','q0.75:x') ORDER BY replicate, coefficient_index
```

With quantiles(), fit unweighted conditional quantile regressions instead of OLS.
Supply 1..19 strictly increasing finite values from .05 to .95. Without
`cluster()`, each replication draws N complete rows once and fits all requested
quantiles on those identical rows. Adding quantiles does not consume extra
random draws. There is no shared global RNG state.

With `cluster(unit)`, the method is a whole-cluster pairs bootstrap. The same
ordered complete-finite sample must have at least three retained clusters. Each
replication draws G clusters uniformly with replacement and includes every
retained row from each draw in source order. Cluster draws are shared across
quantiles; unequal cluster sizes make replicate N vary. Cluster order follows
first appearance in the retained sample. Missing/nonfinite outcomes, predictors
or cluster keys are excluded before cluster counts are formed. The minimum of
three groups is a computational admission rule, not evidence that few-cluster
inference is reliable.

Report QuantileBootstrapResult: coefficients/covariance in quantile-major order,
intercept first within each quantile, with names such as q0.25:intercept and
q0.25:x. The full joint covariance includes cross-quantile blocks and uses B-1.
Its JSON `covariance_convention` is `common_iid_pairs_b_minus_1` for row
resampling and `common_whole_cluster_pairs_b_minus_1` for whole-cluster
resampling. Clustered JSON results also report `cluster_variable`,
`cluster_count`, `cluster_sizes` and each `replicate_observation_counts` value.
The matching estimator tags are `iid_pairs_bootstrap_joint_quantiles` and
`whole_cluster_pairs_bootstrap_joint_quantiles`.
Marginal percentile95 intervals use R type7; they are NOT simultaneous coverage
bands. Without contrast(), no analytic coefficient p-values or tests are added.
Covariance may be singular (rank at most B-1); the report does not silently
regularize it.

Optional `contrast(variable)` requires exactly two requested quantiles and one
unique coefficient name from the fitted design. It reports the higher-quantile
coefficient minus the lower-quantile coefficient. This includes `intercept`
when present; with `noconstant` only predictors can be selected. Unknown or
ambiguous names fail before bootstrap fits. The point difference uses the
original fits. Its standard error is the sample standard deviation (B-1) of
the shared-replicate coefficient differences, computed directly for numerical
stability. The zero-difference statistic and two-sided p-value use an
asymptotic standard normal reference; its 95% interval is a normal-Wald
interval. B-1 is the variance divisor, not Student-t degrees of freedom. This
single contrast is not a general restriction interface, multiplicity
adjustment, simultaneous test, or finite-sample coverage guarantee.

If the contrast variance is zero or unrepresentable, the valid marginal
bootstrap report remains available and the contrast carries an explicit
unavailable reason with null normal inference fields. No retained bootstrap
fit or automatic figure is installed.

IID pairs inference permits heteroskedastic conditional outcomes under
independent row sampling. Whole-cluster pairs inference instead assumes
independent sampled clusters and many-cluster asymptotics; it does not provide
few-cluster or survey/design-based inference, including for the source household
survey. Neither method supplies finite-sample coverage guarantees. This is a
defined whole-cluster pairs procedure, not the Hagemann wild-gradient bootstrap
exposed by the `cluster` argument in R `quantreg::boot.rq` (see the
[quantreg reference](https://cran.r-project.org/web/packages/quantreg/refman/quantreg.html)
and [Hagemann (2017)](https://doi.org/10.1080/01621459.2016.1148610)).

Quantile LP bounds are N>K, K<=32 and maximum replicate N<=10000,
max-replicate N*K²<=10000000; additionally
max-replicate N*K²*number_of_quantiles*(replications+1)<=100000000. For cluster
resampling, maximum replicate N is bounded by G times the largest retained
cluster size. The total-work limit counts original fits and all resampled fits,
not worst-case LP iteration cost. Each coefficient fit retains the existing solved/identification/numerical-certificate
requirements. A failed first solve may refine the SAME LP at stricter solver
tolerance once; all active-constraint/gap/score checks remain unchanged. This
never redraws a sample. Iteration/time limits apply per attempt.

Bootstrap fits require point coefficients only; no IID residual-spacing SE is
estimated on a replicate. Ambiguous or numerically unresolved coefficients,
rank deficiency, lack of representable response variation or failed convergence
abort with original/replicate index and quantile. No draws are discarded/retried.
The original data and retained model stay unchanged. Fit qreg explicitly for
current-row predictions; the bootstrap report does not replace that fit.
See examples/mma04p2qreg/bootstrap.md for the original 19-quantile workflow.

## IID matching comparisons

`bootstrap y treatment xvars, model(psmatch) seed(integer) [reps(200)] [nearest] [radii(values)] [kernel(h)] [strata(K) [alpha(p)]] [comsup]`

Choose one or more methods. Use one to five distinct whitespace-separated radii
in (0,1], positive Gaussian bandwidth, 1..256 initial blocks and 0 < alpha < 1
(default 0.005). The treatment must be exactly 0 or 1 on the joint finite
sample. Supply 1..16 numeric predictors for the assignment logit with intercept.
Draw complete rows with replacement, sharing the ordered draws across methods.

Nearest, strict radius and Gaussian kernel reuse one refit per draw. Strata
carry the original fitted probabilities and original full-sample adaptive block
IDs with each copy. In both cases comsup reselects controls in the inclusive
draw-specific treated range. See `help psmatch` for ties, reuse and weighting.
Only radius also reports the raw control-pair frequency comparison.

Report the original, draw mean, bias, B-1 sample SD, original/SD when defined,
and empirical type 7 percentiles. These are descriptive. In particular, the
usual IID bootstrap can fail for fixed-neighbor matching. No p-values or
confidence intervals are supplied. JSON includes zero-based complete-sample
draw indices, assignment diagnostics and matched counts in method order.

Use 2..500 draws. Limits include 100000 input rows, 20000 complete cases,
N*(B+1) <= 4000000, N*(B+1)*(predictors+1)^2 <= 1000000000 and 3000000000
treated-control candidate pairs before support across samples and methods.
The psmatch limits apply per method and sample. A failed replication aborts
with its one-based number. There are no retries, discarded draws or changes
to data or estimates.

`bootstrap earnings treated age educ, model(psmatch) seed(10101) kernel(0.06) strata(5) comsup`
