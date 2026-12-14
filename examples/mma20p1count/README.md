# Native Poisson ML / robust QMLE and NB2: RAND doctor visits

Start with [the original person-years, visit frequencies and corrected
covariate summaries](visits.md) for Tables 20.3 and 20.4. The comparison
keeps the two upper-tail cutoffs and the remaining CHILD difference visible.

[Estimate the uncertainty in expected doctor visits](mean_intervals.md)
using Poisson and NB2 with the original person clusters. Use `mu interval`
for a fitted mean and `n interval` for a future count.

[Compare hurdle Poisson and NB2](hurdle.md) with a logit for any visit
and a separate count equation for the number of visits given any.

[Compare ZIP and ZINB2](zero_inflated.md) on the original Stata rows
with a second equation for structural zeros, person-level uncertainty
and retained fit diagnostics. This is a separate model extension.

This is a bounded Cameron and Trivedi, *Microeconometrics: Methods and
Applications* (2005), §20.3, pp. 671–674 replication: the **Poisson coefficients
and model-based/independent-row robust statistic columns of Table 20.5 (p. 673)**.
The book/author display calls these t-ratios; native inference is asymptotic
**normal z**, not Student t. It is not the complete table, count illustration,
chapter, or Poisson/NB graduate-method requirement. The separate
[NB2 extension below](#nb2-joint-mean-and-dispersion-workflow) validates the NB
coefficient/model-based/independent-row robust statistic portion of the same table.
The [original-person Poisson extension below](#poisson-with-original-person-clustered-inference)
adds independently validated clustered covariance, not a printed Table20.5 column.
The [NB2 person extension](#nb2-with-original-person-clustered-joint-inference)
separately validates full joint beta/lnalpha grouped-score inference.

`poisson.td` loads the prepared source, validates export-position uniqueness,
summarizes counts, fits both covariance modes, reports diagnostics and continuous
partial effects, predicts conditional means/indices, and exports every input and
prediction in order. Terminal, JSON, scripts and piped sessions use the same fit.
No production R/Python or new native dependency is required.

## Exact source, sample and design

Author files (November 2006 revision, which also adds Table 20.6):

- [mma20p1count.do](https://cameron.econ.ucdavis.edu/mmabook/mma20p1count.do)
- [mma20p1count.txt](https://cameron.econ.ucdavis.edu/mmabook/mma20p1count.txt)
- [mma20p1count.asc](https://cameron.econ.ucdavis.edu/mmabook/mma20p1count.asc)
- optional [randdata.dta](https://cameron.econ.ucdavis.edu/mmabook/randdata.dta)

The executable uses **all five years**, despite an earlier stale year-2-only
comment. Each observation is a person-year; the author explicitly warns that
clustering is needed and fits additional clustered models not reported in the
book's table. **Neither covariance mode below is panel-robust.** Do not interpret
this reproduction of the independent-row columns as a dependable panel analysis.

The original DTA has 20,190 rows. Removing missing `educdec` at original 1-based
row positions 9746, 10153, 10400 and 10859 gives the author's **20,186 × 18**
complete prepared ASCII. No additional exclusions, selection, weights, exposure
or offset are used. The token order is:

```text
MDU LC IDP LPI FMDE PHYSLIM NDISEASE HLTHG HLTHF HLTHP LINC LFAM EDUCDEC AGE FEMALE CHILD FEMCHILD BLACK
```

`MDU` is the outcome; the other 17 numeric columns and an intercept form the
design, in that order. Native parameter order is intercept first. Source tokens
span physical lines (7/7/4 fields); `count_to_csv.awk` assembles 18-field records,
preserves decimal tokens and assigns **prepared_row**, an export position, **not
a person ID, year, or original DTA row ID**. No author data/code is redistributed.

The sample has count total **57,746**, **6,308 zeros**, maximum **77**, mean
**2.8606955315565243** and sample variance **20.292904425798213**. These raw moments
motivate checking the fitted variance assumption; they do not themselves test
conditional overdispersion.

The optional `audit_source.R` verifies every prepared count and predictor against
DTA order after the education exclusion. Counts match exactly; predictors differ
by less than 5e-6 from the author's ASCII export precision. This is **input
quantization**, not an estimator tolerance. The ASCII and original-DTA R log
likelihoods are respectively -60087.622048947298 and -60087.622072360973; maximum
coefficient difference is 2.7274857983261569e-8. Native validation uses the **exact
ASCII design**, not a widened comparison against different DTA inputs.

## Reproduce in a fresh directory/session

From the repository root, with the pinned Rust toolchain:

```sh
export PATH="$HOME/.cargo/bin:$PATH"
cargo build --locked --bin tabdat-explore-rs
repo="$PWD"
work="$(mktemp -d)"
cd "$work"
for file in mma20p1count.do mma20p1count.txt mma20p1count.asc; do
  curl -fsSL "https://cameron.econ.ucdavis.edu/mmabook/$file" -o "$file"
done
shasum -a 256 -c <<'SHA256'
e433604d496293bc58119f7984ca009266870adadeb0eaf580e48b3fb5b700c7  mma20p1count.do
3694a7d94359a23d51c7acb9f4ebfad3443974bb8c4cb575d0a73c764f72658c  mma20p1count.txt
c8b1eee8ae1f637f4d4e4c6aa6b2dcbf2b8aa98f276b9369adcb4f02a528c58a  mma20p1count.asc
SHA256
awk -f "$repo/examples/mma20p1count/count_to_csv.awk" mma20p1count.asc > sample.tmp &&
  mv sample.tmp mma20p1count.csv
"$repo/target/debug/tabdat-explore-rs" --json \
  -f "$repo/examples/mma20p1count/poisson.td" > native.jsonl
```

Run `--text -f ...` or pipe `run ".../poisson.td"` into a new no-argument session
in a **different fresh directory containing the same input CSV** to inspect
readable tables. JSON contains `PoissonResult`, `PoissonMarginalEffectsResult`
and ordinary prediction/export metadata. Full predictions are in
`poisson_predictions.csv`, with all 19 input fields followed by classical mean,
classical xb, robust mean and robust xb. Means are **not probabilities** or
integer draws; do not clip at one. The two covariance modes have identical point
estimates/predictions, not identical inference.

Outputs are no-replace. An existing file/directory/symlink at the export path is
preserved and stops the script at its originating line. Source bytes are never
changed. The script is **not transactional**: completed fits/column additions
precede a later export failure. Recover deliberately in a fresh output directory
and session, not by silently overwriting or automatically deleting old results.

## Independent development validation

With development-only R **4.6.1** and Python 3 (no third-party Python packages):

```sh
Rscript "$repo/crates/tabdat-stats/tests/fixtures/poisson_reference.R" \
  mma20p1count.asc R_predictions.csv > R_reference.csv
python3 "$repo/examples/mma20p1count/check_poisson_reference.py" \
  R_reference.csv R_predictions.csv native.jsonl poisson_predictions.csv
```

Base R `glm` followed by a score-fixed-point update reevaluates Poisson
information. The reference independently computes the full covariance, normal
inference, LR/Wald, diagnostics, predictions and conditional-design delta effects.
It checks **1,095 numerical quantities** across both covariance modes and every
field/identity/mean/xb of all **20,186** records. Metadata checks require the exact
sample positions, parameter order, covariance correction and reference law.
The R generator without arguments also regenerates the **469-quantity synthetic
fixture** covering multiple predictors, no constant, intercept only, positive
constant responses and an all-zero no-constant interior optimum.

Tolerances: coefficient/covariance/SE/z/CI/effects/predictions and ordinary
statistics **1e-10 absolute**; accumulated likelihood/LR/deviance/Pearson totals
**1e-7 absolute** over 20k rows (bounded well below 1e-11 relative at this scale);
input design **1e-12 absolute**; tails **1e-10 relative + f64 minimum positive
normal**. No tolerance is widened for the DTA/ASCII difference. True float64
underflow may be zero; representable small tails may not be clipped to zero.

For the optional original-source audit, install development R `foreign` and `MASS`:

```sh
curl -fsSL https://cameron.econ.ucdavis.edu/mmabook/randdata.dta -o randdata.dta
printf '%s\n' '8364cf9e53e32c794bcf0313a1590adcedf4e0526ba792884c7978cde169a628  randdata.dta' | shasum -a 256 -c
Rscript "$repo/examples/mma20p1count/audit_source.R" mma20p1count.asc randdata.dta
```

Run the standalone [year-2 hypothesis investigation](investigate_table206_year2.R)
against the same checksum-verified DTA to reproduce the filtered sample, NB2
fit, and first three averaged count probabilities:

```sh
Rscript "$repo/examples/mma20p1count/investigate_table206_year2.R" randdata.dta
```

## Statistical and state contract

- Exact nonnegative integer **loaded values** ≤2^53−1, joint finite complete
  sample, N>K and full-rank design. DECIMAL/wide integers are checked before
  conversion; this does not recover decimal digits already rounded by a loader
  into DOUBLE. Invalid finite counts on complete rows fail; a missing/nonfinite
  model cell excludes the row. These two unclustered `poisson.td` fits use no
  weights or cluster groups; see the separate original-person extension below.
- Unit-column-norm Newton/Fisher QR, deterministic bounded backtracking, at most
  100 outer Newton iterations, up to50 backtracking candidates per iteration.
  The reported count excludes candidates. Both absolute scaled score and **full** Newton
  step must be ≤1e-10. Numerical/domain admission does not guarantee a fit: strict
  convergence/rank/finite-representability bounds can reject extreme finite
  inputs. This is not an analytic existence/boundary classifier.
- Model-based inverse Poisson information has no N−K scaling. `robust` is the
  independent-row score sandwich **N/(N−1)**, not OLS HC1, Pearson-dispersion
  scaling or panel/cluster covariance. Coefficients have fixed normal 95%
  intervals. Zero robust variance retains estimates but z/p/CI are unavailable,
  not exact significance/intervals.
- Intercept null uses the estimated overall mean; `noconstant` null fixes all
  coefficients at zero, μ=1, not a fitted intercept. Robust LR p/reference are
  unavailable; likelihood/McFadden remain descriptive and selected-V zero-slope
  Wald is asymptotic chi-square, with explicit rank/unavailability reasons.
  Intercept-only models do not invent a slope test.
- Residual deviance and Pearson χ²/(N−K) are descriptive diagnostics, not panel
  or general specification tests. They do not rescale the selected covariance.
- `predict newvar, n` uses current predictors and exp(xb); `xb` and **bare predict**
  return the index. Outcome values are irrelevant to prediction. Missing/nonfinite
  current indices and overflowing means yield NULL; finite negative-index
  exponential underflow is represented by zero. Publication is atomic, preserves
  order/labels/fit and never replaces an existing column.
- `estat margins` uses the owned retained design: continuous column derivative
  βj*mean(μ), with full selected-covariance delta gradient
  βj*mean(μX)+ej*mean(μ). It is conditional on observed X, not discrete changes,
  original-variable interaction/log chain rules or random-X uncertainty. These
  effect/diagnostic reports are native validated extensions, not extra claimed
  book columns. Current edits do not change the retained effects. A failed new
  runtime fit clears stale inference without changing data/labels/order.

The bounded Poisson/NB2 `exposure(var)` option is implemented and validated as
synthetic method evidence in [exposure.md](exposure.md); it adds no new RAND or
Table20.5 illustration. Exposure integrations beyond these two estimators,
household/site/multiway/survey inference and weights remain, as do the unresolved
printed Table20.6 NB2 row, other formal NB specification tests,
factors/discrete changes, and the [two printing discrepancies](visits.md). Immutable
Poisson/NB2 named reports are
available through `estimates store/table/drop`; they do not restore or persist
fits.

## NB2: joint mean and dispersion workflow

`nb2.td` uses the **same 20,186 prepared records, source/order and 17-predictor
plus intercept design**, not a different cohort. It fits NB2 under both covariance
modes, reports dispersion/diagnostics/continuous effects, predicts means and
indices, and exports `nb2_predictions.csv`. This is the NB coefficient and
model-based/independent-row robust statistic portion of Table20.5, not the whole
illustration, Table20.6 or a dependable panel analysis.

NB2 defines mu=exp(X beta), Var[y|X]=mu+alpha*mu², alpha=exp(lnalpha)>0,
size=1/alpha. **Joint beta/lnalpha observed-information inverse** is the
model-based covariance. Independent-row robust uses that full bread and joint
scores with **N/(N-1)**, not HC1. This matters: MASS::glm.nb's conditional/Fisher
LC SE is0.0127027993483, versus joint observed0.0128694197000. The robust joint
LC SE0.0156237866368 and lnalpha SE0.0187562319316 match the rounded author values.
No fixed-alpha substitution is made for effects: their zero direct lnalpha
partial derivative still uses the beta block of FULL joint V.

### Reproduce and independently check NB2

After the checksum/conversion steps above, use a fresh session/output directory
containing the same `mma20p1count.csv` and checksum-verified `mma20p1count.asc`
(`repo` is the repository path):

```sh
"$repo/target/debug/tabdat-explore-rs" --json \
  -f "$repo/examples/mma20p1count/nb2.td" > nb2_native.jsonl
Rscript "$repo/crates/tabdat-stats/tests/fixtures/nb2_reference.R" \
  mma20p1count.asc R_nb2_predictions.csv > R_nb2_reference.csv
python3 "$repo/examples/mma20p1count/check_nb2_reference.py" \
  R_nb2_reference.csv R_nb2_predictions.csv nb2_native.jsonl nb2_predictions.csv
```

The R reference uses R4.6.1/**MASS7.3.65** for an independent ML start, then
joint score-fixed-point polishing with `dnbinom`, `digamma` and `trigamma` and
numerical score-differentiation checks of the observed Hessian. It validates
**1,191** full-covariance/beta/normal-CI/tail/dispersion/null/LR/Wald/diagnostic/
conditional-X effect quantities and every field/mean/index of **all20,186** rows.
The added one-sided boundary likelihood-ratio statistic compares NB2 with a
separately fitted Poisson model on the same design and sample; only model-based
fits report its asymptotic 50:50 chi-square(0)/chi-square(1) p-value. For this
source sample, LR=34,620.0220788 and the float64 p-value underflows to zero; this
is not an exact zero probability. Robust/clustered fits expose the statistic but
not a classical p-value. The reference follows the regular one-parameter
boundary case described by [Self and Liang (1987)](https://doi.org/10.1080/01621459.1987.10478472).
This extension does not reconcile the authors'
documented Table20.6 NB2 discrepancy. Without arguments it regenerates754
synthetic quantities across multiple,
no-constant and intercept-only designs. The tolerances above remain unchanged,
including1e-10 ordinary/Wald and1e-7 accumulated totals; no relaxation for an
ill-conditioned quadratic or different DTA input is used.

The separate `nb2_scalar_reference.R`/CSV stresses20 count/dispersion points up
to y100000 and |lnalpha|11:120 PMF/score/observed-curvature checks. Scalar PMF
uses1e-10 absolute; derivative stress comparisons allow1e-8 absolute+1e-12
relative because the independent R digamma/trigamma differences amplify rounding.
This is not a relaxation of the full fitted-inference tolerance.

Native LL is-42777.61100954579, alpha1.1822516830333165, lnalpha0.16742082612579268;
restricted NB null alpha1.4709552441411557 is separately estimated. Source audit
finds original-DTA LL-42777.611007044703, maximum beta difference4.3703871e-8
and alpha difference1.93e-10 from ASCII quantization. These are different inputs,
not fitting tolerances. Historical Stata stopping/rounded values are also not the
converged float64 score fixed point (e.g. HLTHP approximately0.4256563 versus
0.42565748); the published four-decimal coefficient display agrees. Do not force
historical lagged/stopped estimates into the independently converged result.

### NB2 numerical, inference and state limits

- Exact loaded counts **0..100000**, to bound the integer gamma-ratio/derivative
  cache; the converter does not silently discard/clip larger counts. N>K+1,
  full-rank design, distinct names including reserved `lnalpha`. Missing/nonfinite
  model cells are excluded before rejecting invalid finite counts, as for Poisson.
- lnalpha strictly**(-12,12)**; unit-norm mean columns and lnalpha*sqrt(N)
  coordinates. At most100 outer Newton iterations per full/restricted fit,
  each with at most20 damping attempts/50 backtracking trials per attempt.
  Reported iterations count full-model outer steps, not candidate evaluations
  or restricted-fit work. Final UNDAMPED joint
  information must be positive definite and both absolute scaled score/full step
  <=1e-10. Poisson-limit/boundary/nonrepresentable fits fail, not clip alpha or
  silently fall back to Poisson. These are numerical limits, not an existence test.
- Beta has normal95 inference. lnalpha has joint SE/normal CI; alpha SE is delta
  and its CI exponentiates log-CI endpoints. A one-sided NB2/Poisson
  likelihood-ratio statistic is available on the same sample/design/offset, with
  the boundary-mixture p-value only under model-based covariance. Robust/clustered
  fits have no reference distribution or p-value for this statistic. **No normal
  Wald alpha=0 test** is supplied. Zero variance does not imply exact
  significance/intervals.
- Model-based slope LR compares a restricted NB null with dispersion reestimated:
  intercept-only mean, or fixed mu1 without intercept. Robust LR p/reference are
  unavailable. Selected-V robust Wald excludes lnalpha; it tests beta slopes only.
- NB deviance at fitted alpha and Pearson/(N-K-1) are descriptive, not formal
  specification/panel tests or covariance multipliers. Their improvement over
  Poisson does not establish an adequate conditional distribution/dependence model.
- `predict ..., n`/xb and bare-xb use current predictors only, atomic publication,
  null overflow/nonfinite and finite negative exponential underflow0. Retained-X
  effects are continuous beta_j*mean(mu), full-joint-V conditional-X delta normal95,
  not factor/discrete changes, chain rules or random-X uncertainty.
- Owned `negative_binomial_fit` state preserves old `negative_binomial` placeholder
  reads without promising restoration. Failed new fits clear stale inference,
  not data/labels/order. Unsupported post-estimation/prediction and collisions
  preserve state. JSON adds `NbregResult`/`NbregMarginalEffectsResult`; other
  schemas remain unchanged. Fresh JSON/text/piped runs publish identical CSVs.

No original IDs occur in the ASCII: the two `nb2.td` fits are unclustered;
independent-row robust NB2 is **not panel-robust**. The separate person extension
below attaches audited DTA identities and uses full joint grouped scores.
Exposure integrations beyond Poisson/NB2, household/site/multiway/survey methods, weights,
the unresolved printed Table20.6 NB2 row, other formal NB specification tests
and other required count analyses remain open.
Joint named NB2 reports are available but do not complete the count family or book.

## Poisson with original-person clustered inference

`poisson_clustered.td` extends the **same Table20.5 Poisson conditional-mean
design** to one-way original-person covariance. This is a native analysis extension,
not a person-cluster column printed in the book/author log. It does not fit FE/RE,
resolve RAND household/site/randomization dependence, correct a misspecified mean
or establish causal insurance effects. Independence ACROSS chosen people is required.

The ASCII has no IDs. `prepare_person.R` independently checks all20,186 ASCII
outcomes/predictor rows against the original20,190-row DTA, excluding only the four
education-missing original positions listed above. Counts/order agree exactly;
<5e-6 predictor export differences are source quantization, not model tolerances.
Only AFTER that audit it adds `original_row`, actual `zper` as `person_id`, and
actual `year` as `study_year`; `prepared_row` remains a prepared export position,
NEVER a substitute person ID. Person IDs are finite exact integers; person-year
keys are unique. All five years have5638/5574/5545/1715/1714 records. G=5908,
with1/2/3/4/5 records per person for265/246/3743/70/1584 people respectively.

In a fresh output directory containing the checksum-verified ASC/DTA above:

```sh
Rscript "$repo/examples/mma20p1count/prepare_person.R" \
  mma20p1count.asc randdata.dta mma20p1count_person.csv
"$repo/target/debug/tabdat-explore-rs" --json \
  -f "$repo/examples/mma20p1count/poisson_clustered.td" > person_native.jsonl
Rscript "$repo/crates/tabdat-stats/tests/fixtures/poisson_cluster_reference.R" \
  mma20p1count.asc randdata.dta R_person_predictions.csv > R_person_reference.csv
python3 "$repo/examples/mma20p1count/check_poisson_cluster_reference.py" \
  R_person_reference.csv R_person_predictions.csv person_native.jsonl poisson_person_predictions.csv
```

Development R uses `foreign0.8.91`/`sandwich3.1.1` under R4.6.1. Preparation
stages a complete CSV and hard-links without replacing files/directories/symlinks;
failed audits leave no output. The independent reference reads ASC/DTA itself,
not the converted CSV. **551 quantities and every original/prepared/person/year/
source/design/mean/index field of all20,186 rows** match;467 synthetic multiple,
no-constant, intercept-only and singleton quantities are also validated. References
regenerate byte-identically; prior ordinary/total/design/relative-tail tolerances
are unchanged. These R programs are development data/reference tools, never
invoked by TabDat; ordinary user CSV cluster fits need no R. Native DTA access
remains an unimplemented required foundation, not a newly installed backend.

The reference warm-starts `glm` at its fixed point before `vcovCL(type='HC0',
cadjust=TRUE)`: ordinary likelihood convergence can leave stored QR/working
weights at the previous IRLS point (initial covariance difference2.95e-8).
Synchronized weights differ from means by1.95e-12; trusted vcovCL and an explicit
converged-information/group-score covariance agree within1.12e-14. No native
tolerance was widened to match lagged reference weights.

Covariance is B[sum_g S_g S_g']B*G/(G-1), S_g=sum_i_in_g X_i*(y_i-mu_i),
with converged Poisson inverse information B. Sum BEFORE outer products; no
row-score substitution, HC1, Pearson scaling or centering. Inference is normal95,
not G-1 t; LR p/reference unavailable; beta-slope Wald guards q>=G with no reduced
q/pseudoinverse. LC SE is0.022682392509641616,p0.059567525116940544; Wald(17)
827.0703031869317,p7.73648862864e-165. Point coefficients/means and descriptive
diagnostics remain those of the same Poisson mean model. Few clusters can still
give unreliable inference despite G/(G-1).

`cluster(var)` accepts numeric/text/boolean keys, excludes SQL NULL/nonfinite
numeric keys jointly BEFORE rejecting finite invalid counts, and preserves wide
integer/DECIMAL identities before f64 rounding. Loaded empty text is a group;
CSV loader NULL conventions still apply. G>=2/N>K/full rank and existing strict
Poisson numerical bounds remain. Failed new runtime fits clear only stale
inference; bad prediction/options preserve state. Retained-X effects carry
original groups/selected covariance despite edits/drop ID, while current n/xb
need only mean predictors, not outcomes/IDs. JSON adds optional cluster metadata
ONLY for clustered results; old noncluster shapes/owned-state reads are preserved.
JSON/text/piped native runs publish identical ordered CSVs without replacing targets.

Household/site/multiway/survey/few-cluster methods, exposure integrations beyond Poisson/NB2,
the unresolved printed Table20.6 NB2 row, other formal tests, broader
count-family workflows and remaining required count/book analyses remain open. This is not
whole count-family/panel/chapter/book/goal completion. No author data/program
is redistributed.

## NB2 with original-person clustered joint inference

`nb2_clustered.td` uses the SAME audited original-person CSV, source order,
20,186 rows/5,908 people and Table20.5 mean design as above. It is a native
extension, NOT a person-cluster column printed in Table20.5. Do not fabricate
IDs from prepared positions. Person independence is an assumption, not proof
of RAND household/site/randomization-design adequacy or causal identification.

Use a fresh output directory containing the audited `mma20p1count_person.csv`
and checksum-verified ASC/DTA from the preparation above:

```sh
"$repo/target/debug/tabdat-explore-rs" --json \
  -f "$repo/examples/mma20p1count/nb2_clustered.td" > nb2_person_native.jsonl
Rscript "$repo/crates/tabdat-stats/tests/fixtures/nb2_cluster_reference.R" \
  mma20p1count.asc randdata.dta R_nb2_person_predictions.csv > R_nb2_person_reference.csv
python3 "$repo/examples/mma20p1count/check_nb2_cluster_reference.py" \
  R_nb2_person_reference.csv R_nb2_person_predictions.csv nb2_person_native.jsonl nb2_person_predictions.csv
```

The independent R4.6.1/MASS7.3.65/foreign0.8.91 reference reads checksum-pinned
ASC/DTA directly, not the converted CSV. MASS provides starting values ONLY;
joint beta/lnalpha score polishing and observed information include cross terms.
Normalized numerical score differentiation corroborates the full curvature;
EVERY grouped score is additionally checked by differentiating the grouped
`dnbinom` log-PMF. This is not `vcov(glm.nb)`/conditional Fisher covariance or
`vcovCL` with a held-fixed dispersion. No R package is called by TabDat.

For full joint inverse observed information B and Sg=sum_i_in_g joint_score_i,
V=G/(G-1)*B[sum_g Sg*Sg']B. Group full joint scores BEFORE outer products,
retaining cross-parameter and within-person cross-observation terms. No row-score
substitution, centering, HC1 or Pearson scaling. Normal95 beta/logalpha intervals
and transformed alpha CIs use selected joint V; no normal-Wald alpha=0/G-1 t/few-cluster
guarantee. The dispersion boundary LR statistic is descriptive under clustered
covariance and has no reported p-value. Wald tests beta slopes ONLY with G-1 rank
guards; slope LR reference is unavailable, while descriptive restricted NB
likelihood refits dispersion.
Mean fitting/null/convergence/domain and N-K-1 diagnostic DF remain unchanged.

**535 synthetic/599 empirical quantities and every source/original/prepared/
person/year/design/mean/xb field of all20,186 records match.** Singleton grouping
matches141 shared existing row-robust quantities exactly. References regenerate
byte-identically with unchanged ordinary1e-10/totals1e-7/design1e-12/relative-tail
contracts; no variance clipping hides reference failure. R LC SE is
0.023680432374019001, log-alpha SE0.025259893808035162; Wald(17)
1034.4344578749151,p3.8645239892533305e-209. JSON/text/piped prediction CSVs
are identical, preserve every source identity/order and never replace targets.
Twenty deliberate corruption probes reject cross-covariance removal/row-robust
substitution/wrong correction or DF/null dispersion/fake alpha tests/symmetric
intervals/tiny tails/IDs/year/order/design/clipped means. Full previous
Poisson/NB2/person-Poisson reference regressions remain passing.

Exact joint count/ID missingness, numeric/text/boolean/wide integer/DECIMAL keys,
G>=2 and strict NB2 bounds follow `help nbreg`. The Poisson starting fit receives
the same rows/design with group metadata detached only for initialization;
original groups remain in owned NB2 state. Retained-X margins keep original
full joint V/groups across edits/drop IDs. Current n/xb needs mean predictors
only. Failed new runtime fits clear stale inference only; unsupported prediction/
postestimation and output collisions preserve state/targets. Cluster metadata is
conditional, preserving noncluster JSON/old owned reads, not fit restoration.

This does not remove required weights or exposure integrations beyond Poisson/NB2, appropriate
household/site/multiway/survey/few-cluster methods, FE/RE/panels, other formal
boundary/specification tests, native DTA,
richer counts or remaining book analyses. No source data/program is redistributed;
R/Python remain development-only reference/conversion tools.

## General Wald restrictions after Poisson and NB2

[`wald_test.td`](wald_test.td) runs retained-fit linear restrictions on the
Table20.5 cohort after model-based and robust Poisson/NB2 fits. The independent
Base R comparison, covariance contract, eight actual-sample statistics and
limitations are documented in [wald-test.md](wald-test.md). See also the
[normal-reference linear-combination workflow](lincom.md); other formal count
specification tests remain unsupported except for the bounded NB2 grouped test
below.

## Retained observed/fitted probability-frequency analysis

`count_probabilities.td` loads the same audited ASCII design, guards prepared-row
keys, fits Poisson and NB2, calls `estat countprob, max(10)` after each, predicts
means/xb and exports them without replacing targets. The report gives observed
counts/fractions, fitted fractions and expected counts for exact0..9 and **>=10**.
`max(m)` admits integer1..100; the tail is inclusive, not exactly m.

Use a fresh directory with `mma20p1count.csv` and checksum-verified ASC prepared
as above. No new production dependency or native DTA loader is needed:

```sh
"$repo/target/debug/tabdat-explore-rs" --json \
  -f "$repo/examples/mma20p1count/count_probabilities.td" > count_probability_native.jsonl
Rscript "$repo/crates/tabdat-stats/tests/fixtures/count_probability_reference.R" \
  mma20p1count.asc R_count_probability_predictions.csv > R_count_probability_reference.csv
python3 "$repo/examples/mma20p1count/check_count_probability_reference.py" \
  R_count_probability_reference.csv R_count_probability_predictions.csv \
  count_probability_native.jsonl count_probability_predictions.csv
```

The fitted fraction is mean_i Pr(Y_i in bin|X_i,fitted parameters), **not** the
probability at the average mean. Uses ORIGINAL retained y/means/NB2 alpha/sample;
current data edits/drop y/X/IDs do not change it. Covariance selection on the same
sample does not change probabilities or prove the full Poisson/NB2 law. Robust/
cluster QMLE need not give correctly calibrated distributional probabilities.
This command is a descriptive comparison with **no SE/interval/p-value or test**,
not a robust distribution correction or random draw. The separate NB2 test below
has its own model-based reference. This report uses the retained sample; see the
current-row prediction workflow below for PMF/CDF predictions.

R4.6.1/MASS7.3.65 independent original-ASC fits use converged Poisson and joint
NB2 score polishing, then `dpois/ppois/dnbinom/pnbinom`, not a native recurrence.
**2090 scalar probabilities/37 stress cases and95 empirical aggregate/model
quantities**, plus every source/design/mean/xb field of all20186 records, match.
A separate native stats-helper probe additionally matches **444092 individual
PMF/survival probabilities** with relative1e-10 plus minimum-normal floor; this
is development evidence, not an installed export UI. The normal checker above
compares aggregates and all source/mean records; an optional fifth CSV from that
probe enables the individual-probability comparison. Aggregate tolerances1e-10,
LL1e-7/design1e-12 are unchanged. Existing twice-generated scalar/empirical
reference outputs are byte-identical.

Scalar cases include means1e-300/1e-8, .306/3/23.5,750/1000/1e6; cutoffs1/10/100;
NB2 alpha near both allowed limits and representative interior values. Log PMFs
preserve higher-count mass even when p0 underflows; direct small gamma/beta tails
and well-conditioned complements preserve representable tails. Compensated
integer log-factorials/products avoid general log-gamma/cancellation errors,
without changing legacy inference paths. No clipping/renormalization hides a
failure. The independent R near-Poisson stress partition residual reaches1.77e-13;
this is recorded oracle floating-point error, not a widened native comparison.
Actual JSON/text/piped exported means/xb are byte-identical; source unchanged,
stderr empty.20 corruption probes reject wrong laws/alpha/averaging-at-mean,
cutoffs/tails/samples/counts/means/probabilities and manufactured tests/uncertainty.

## NB2 grouped count goodness of fit

[`count_gof.td`](count_gof.td) runs `estat countgof, max(10)` after the same
unclustered NB2 specification. It reports observed and mean conditional fitted
frequencies for cells0..9 and >=10, then the Andrews score-adjusted grouped
statistic. For the default 11 cells it uses `chi-square(10)`, following the
book's `J-1` rule. The 2006 author program passes 9 degrees of freedom; the
discrepancy is retained in the report rather than copied into the test.

The command supports a retained model-based unclustered NB2 fit or a one-way
clustered NB2 fit, both unweighted and without an offset. It uses that fit's
original sample, fitted means and individual beta/lnalpha scores without
refitting or changing state. The clustered form uses a cluster-summed
score-adjusted moment covariance with `G/(G-1)` correction and an asymptotic
chi-square reference when the covariance is full rank. It assumes independent
clusters and many clusters; there is no few-cluster guarantee. Row-robust fits,
weights, offsets and multiway clusters are not supported.

RAND records are repeated person-years, so use the audited
[`cluster_count_gof.td`](cluster_count_gof.td) workflow when the original person
key is available. The prepared ASCII alone omits those IDs. The clustered test
has both a synthetic Base R reference and an independent fit of the audited
20,186 person-years / 5,908 people. It returns `M=62.0783423878654`, df=10,
`p=1.46222048715161e-9`; the original author program does not print this test.
Person independence remains an assumption and does not establish household/site
or other panel inference.

The derivation, synthetic reference and conditions are described in
[`cluster_count_gof.md`](cluster_count_gof.md). The unchanged independent-row
reference and the cluster extension details are collected in
[`count_gof.md`](count_gof.md).

After preparing the checksum-verified person CSV with `prepare_person.R`, use a
fresh directory containing `mma20p1count_person.csv` to run and compare the
clustered source workflow:

```sh
"$repo/target/debug/tabdat-explore-rs" --json \
  -f "$repo/examples/mma20p1count/cluster_count_gof.td" > cluster_count_gof_native.jsonl
Rscript "$repo/examples/mma20p1count/cluster_count_gof_author_reference.R" \
  mma20p1count_person.csv cluster_count_gof_reference.csv
python3 "$repo/examples/mma20p1count/check_cluster_count_gof_author_reference.py" \
  cluster_count_gof_reference.csv cluster_count_gof_native.jsonl
```

The independent R reference also verifies its analytic cell-probability
derivative against finite differences. It compares149 retained quantities,
including the full 10-by-10 moment covariance; the maximum absolute difference
is `2.11003e-10` in log likelihood.

In a fresh directory containing `mma20p1count.csv`, the same audited input used
above, run:

```sh
"$repo/target/debug/tabdat-explore-rs" --json \
  -f "$repo/examples/mma20p1count/count_gof.td" > count_gof_native.jsonl
Rscript "$repo/crates/tabdat-stats/tests/fixtures/nb2_count_gof_reference.R" \
  mma20p1count.asc > count_gof_reference.csv
```

R4.6.2/MASS7.3.66 independently report `N=20,186`, CGF
`123.15399170935741`, `df=10`, and `p=1.1576503947859055e-21`; Rust reports
`123.15399170936661` and `1.157650394780931e-21`. The maximum absolute
difference across statistic, df, p-value, and observed count/fraction, fitted
fraction and expected count for all 11 cells is `9.60654e-12` (47 comparisons). The author
program reports `123.15368`, `df=9`, and `p=3.019e-22`; the approximately
`0.000312` statistic difference is unresolved. It is not attributed to a
specific cause or absorbed by a widened tolerance. The author ASCII remains
external and is checksum-verified by the independent reference.

The independently polished fit also matches Rust on18 coefficients, alpha and
log likelihood (20 quantities; maximum absolute error `2.11003e-10`). Base R's
maximum absolute likelihood score is `2.54e-11`; the Rust fit reports scaled
score `7.98e-15` and scaled Newton step `2.19e-14`.

### Printed Table20.6 discrepancy remains unresolved

The [2005 book Table20.6, printed p674](https://openeclass.panteion.gr/modules/document/file.php/PMS152/Textbooks/Cameron%20A.C.%2C%20Trivedi%20P.K.%20Microeconometrics%20Methods%20and%20Applications.pdf)
NB2 row starts30.9%,19.6%,13.6%. The [authors' November2006 program revision](https://cameron.econ.ucdavis.edu/mmabook/mma20p1count.do),
which says it adds Table20.6, instead gives approximately31.8268%,19.07193%,
12.75572%. Its NB2 code fits `nbreg`, obtains the fitted conditional mean and
`1/e(alpha)`, and applies the negative-binomial probability recurrence; its
comment after the reported probabilities says the result differs from the table
for an unknown reason (source lines235–236). The audited source bytes have
SHA-256 `e433604d496293bc58119f7984ca009266870adadeb0eaf580e48b3fb5b700c7`.
Independent native/reference zero shares are Poisson
10.6764074201% and NB2 **31.8267999426%**; the latter differs from the printed
30.9% by **0.9267999426 percentage points**, not a stopping/rounding tolerance.
No parameters, samples or tolerances are tuned to manufacture printed agreement.
This workflow validates the specified native/author-program design/laws, **not
literal whole Table20.6 reproduction**; the printed NB2 row remains visible
unresolved required coverage. Source book/program/data are not redistributed.

The stale year-2 comment is not evidence of an applied year-2 filter. The
authors' official [October 24, 2005 program bundle](https://cameron.econ.ucdavis.edu/mmabook/mma10252005.zip)
(SHA-256 `22f62b083ce1e9a287c20814c9cad5c18173b9a4088e3276a4ce3f504eb37734`)
contains a May 20, 2005 `mma20p1count.do` (SHA-256
`0992963d42923affdfe992c0e89f93a54e429d4e7fe5bf3ed07fc5862a8b017e`). It
retains the stale year-2 comment, then explicitly says the analysis uses all
years; the only sample deletion is missing `educdec`. Its accompanying log fits
NB2 on 20,186 observations (`alpha=1.182251`, log likelihood `-42777.611`),
but predates the Table20.6 probability calculations added in November 2006.

The simpler hypothesis that the printed row came from a year-2-only NB2 fit
also fails. On the checksum-verified original DTA, filtering to year 2 and
excluding missing `educdec` leaves 5,574 rows. A converged independent
`MASS::glm.nb` fit with the documented 17 regressors gives average NB2
probabilities for counts 0, 1, and 2 of **33.528317%, 19.016655%, and
12.441741%**. This calculation used R 4.6.2 and MASS 7.3.66 and is far from
the printed **30.9%, 19.6%, and 13.6%**. It rules out that sample-filter
explanation; it does not explain the printed row. Preserve the book and
executable values and leave the conflict as an explicit coverage gap pending
new primary-source evidence.

Exposure integrations beyond Poisson/NB2, weights, appropriate survey/multiway/panel methods,
other formal specification tests,
richer counts and other remaining illustration/core/book work remain required.

### Current-row count probability prediction extension

The [complete synthetic method workflow](../count-probability/README.md) extends
the retained Table20.5 Poisson/NB2 ln-mean specifications with explicit
`predict p, pmf(k)` / `predict p, cdf(k)` for exact k=0..100000, with a
10,000,000-term additional-work bound above99. The separate descriptive table
keeps its tail cutoff1..100. This is a method
extension of the documented RAND mean model, not a new replicated printed row.
PMF means P(Y=k|current X, offset); CDF means P(Y<=k|current X, offset).
Pointwise PMF/CDF SEs and logit-Wald intervals use the selected covariance,
including NB2's joint beta/lnalpha block, with current predictors and fixed
offsets/exposure treated as known. `interval [level(95)]` appends the point
estimate and `<target>_lower`/`<target>_upper` atomically. These are pointwise
parameter-uncertainty intervals, not future-count prediction intervals or
simultaneous bands; separate PMF intervals need not sum to one and CDF intervals
need not be monotone. Covariance selection does not establish either
distributional law.
The separate `predict target, n interval [level(95)]` command returns discrete
equal-tail future-count bounds conditional on the fitted mean and NB2 alpha,
with current predictors and offsets/exposure fixed. Its integer endpoints are
stored as DOUBLEs and do not include parameter uncertainty from the covariance.
`predict residual, residuals` separately returns the raw current response
residual `y - exp(xb)` for native Poisson/NB2, including current predictor and
fixed offset/exposure values. It requires a current numeric outcome; missing or
nonfinite outcomes/model inputs return NULL, and finite outcomes must be exact
counts in Poisson `0..2^53-1` or NB2 `0..100000`. These are not Pearson,
deviance or standardized residuals and do not use covariance uncertainty.
Preserve bare xb, n, retained fit/sample, current row order, labels and atomic
prediction failure. Missing/nonfinite/unrepresentable current indices yield NULL;
exp-underflow zero means use their point-mass-at-zero limit. Current outcomes and
cluster IDs are not required for PMF/CDF and n-interval predictions; fitted
offsets are. Independent base-R checks
cover direct probabilities, changed-current-row predictions, finite-difference
PMF/CDF SEs, 44 logit-Wald interval endpoints and independent Poisson/NB2
future-count quantile/coverage references. A separate 36-row fixed-offset
Poisson/NB2 fixture compares changed-current-row residuals against base R
`glm`/MASS `glm.nb`. Runtime/CLI checks cover
offsets, sample/fit reuse, atomic failures and export.
