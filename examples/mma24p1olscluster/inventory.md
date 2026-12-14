# Chapter24 clustered household/individual companion inventory

## Scope and acceptance

This source-scoped inventory covers both May2005 §24.7 companion programs,
not every empirical illustration in Chapter24 or the book. It adds no runtime
capability. Every analytical source block must identify its data/preparation,
model, inference, post-estimation/report needs and either a linked executable
workflow with independent evidence or explicit required work. Administrative
Stata setup/log/clear commands are not empirical illustrations.

Acceptance for this documentation slice:

1. Pin both source programs and author logs by URL/SHA256 and cite source lines.
2. Map all descriptive, graphical, estimation, diagnostic, comparison and
   bootstrap blocks; distinguish source/log facts from native validation.
3. Link existing workflows and references without promoting partial coverage
   to whole-table parity; preserve unresolved precision/convention differences.
4. Reconcile SPEC, roadmap and coverage-ledger pointers and validate local links.

Important failure case: author comments, requested bootstrap counts or parser
acceptance must not be used as evidence of executable native coverage. No new
estimator, numerical result, historical-RNG parity or survey-design claim is
part of this slice.

## Pinned sources

Line numbers below refer to these exact publisher `.do` files (CRLF line
endings retained when hashing). Author logs are observations, not an independent
numerical oracle. Publisher data/programs/logs are not bundled.

| Artifact | Publisher URL | SHA256 |
| --- | --- | --- |
| Household program | [mma24p1olscluster.do](https://cameron.econ.ucdavis.edu/mmabook/mma24p1olscluster.do) | `74672f14199ad5925594132e223887db61eb35752624a567818f433e4b38b2d3` |
| Household log | [mma24p1olscluster.txt](https://cameron.econ.ucdavis.edu/mmabook/mma24p1olscluster.txt) | `5e74c8de58eaf833b0070d68b289d61fad43831f3eb8b57c06818a6bf549837e` |
| Individual program | [mma24p2poiscluster.do](https://cameron.econ.ucdavis.edu/mmabook/mma24p2poiscluster.do) | `746da2eca6d5970a045c137f106cfe33514e2f6e9595f26cb5451b3eb4bd2376` |
| Individual log | [mma24p2poiscluster.txt](https://cameron.econ.ucdavis.edu/mmabook/mma24p2poiscluster.txt) | `b86983173c9c712d10df522a0d3ce566fd7c03b77d9f9739b9e776c44223d33e` |

## Shared sample/design and status rules

The [household preparation/evidence](README.md) pins `vietnam_ex1.asc` and
`.dta`, label decoding, source ordering and conversion. There are 5,999 source
households, 993 missing outcomes and 5,006 complete cases in 194 communes.
H-model rows below use `lnexp12m ~ 1 + lnhhexp + age + sex + hhsize + farm + educ`.
FARM/EDUC are numeric codes and SEX is 1/2, not automatic factors. The source
additionally generates `HHEXP=exp(LNHHEXP)` for descriptive output; its ASCII
export omits that derived field. Descriptions use variable-wise available
source cases, not the regression cohort by default.

The [individual preparation/evidence](../mma24p2poiscluster/README.md) pins
`vietnam_ex2.asc` and `.dta`. There are 27,766 source people and 27,765 complete
cases in 194 communes. I-model rows use a log mean with intercept and ten slopes
`lnhhexp insurance sex age married illdays actdays injury illness educ`, outcome
`pharvis`. Conditional FE removes commune64's 94 all-zero people, leaving
27,671 people/193 groups and no common intercept; shared-gamma RE retains that
commune and integrates a shared mean-one gamma effect, not rowwise NB2.

Commune is a cross-sectional group, not time. Native `source_row` is an ordering
key added during preparation. None of these workflows uses survey weights,
strata, finite-population corrections or a causal identification design.

**Validated bounded** means the linked native script and independent R audit
cover the stated method/sample, subject to their documented limits. It does
not mean printed-table or whole-program parity. **Partial** means relevant
pieces exist but the specified output is not fully evidenced. **Open** means
required work with no validated workflow for this exact block. All open/partial
entries remain required, not exclusions. Linked workflow documents contain the
executable `.td`, reference `.R`, checker, exact inference conventions,
tolerances and failure/state evidence; this audit did not rerun their numerical
tests or change their evidence.

## Household program: 17 analytical/preparation/report blocks

| ID / source lines | Analysis, inference and post-estimation/report need | Status / executable workflow and independent evidence |
| --- | --- | --- |
| H-LOAD / 55–67 | Read/describe original DTA, rename eight fields, derive HHEXP | Validated bounded [household archive](native_sources.md), [script](households.td). All eight original columns, storage types, six labels, two attached dictionaries, both summary stages and the generated double HHEXP are checked. After reloading, OLS uses all 5,006 complete rows. |
| H-DESC / 69–72 | Table24.3 household source summaries, including level HHEXP and commune | Validated [companion workflow](household_descriptives.md)/[script](household_descriptives.td),45 independent R count/mean/sample-SD/min/max fields, all5999 source/prepared records and per-variable membership on ASCII/precise DTA, plus45 printed DTA log facts. Outcome N5006 versus other source-variable N5999 is deliberate; generated HHEXP is DOUBLE, not default historical float. All-missing/singleton/permutation, JSON/text, state/export/failure/forgery controls included. [Chapter 4 supplies urban status and schooling years](summary.md) after exact checks of the six shared fields. Household size and total expenditure still differ. |
| H-EXPORT / 74–77 | Eight-field ASCII source export, including missing outcomes and value labels | Validated bounded [ordered CSV](native_sources.md). All 47,992 positions match the labelled ASCII within its displayed precision, including 993 missing outcomes. Numeric codes remain in the DTA. CSV uses blank missing fields and one record per line. |
| H-OLS-IID / 84–86 | OLS coefficients, classical t/F, R²/N, stored olsiid | Validated bounded [OLS workflow](README.md), [script](household_ols.td): base-R QR/full covariance and source/prediction audit. |
| H-OLS-HC1 / 88–90 | Same OLS mean, row-HC1 t/F, stored olshet | Validated bounded [OLS workflow](README.md): R row-score sandwich; N/(N−K), t(N−K), not cluster inference. |
| H-OLS-CR1 / 92–94 | Same OLS mean, commune-CR1 t/F, stored olsclust | Validated bounded [OLS workflow](README.md): R commune scores; G/(G−1)*(N−1)/(N−K), t(G−1). Final lnhhexp test/interval and population predictions are native extensions. |
| H-RE-GLS / 96–100 | Random-intercept feasible GLS, coefficient/SE/z, components/theta, stored refgls | Validated bounded [equal-group-between workflow](household_equal_group_re.md), [script](household_equal_group_re.td): direct R/full covariance and 14 printed DTA coefficient/SE facts. Default [trace-corrected Swamy–Arora](household_re_gls.md) is independently validated but uses a different unbalanced component convention. |
| H-FE / 105–107 | Within commune FE, normalized intercept, slope inference, stored fe | Validated bounded [FE workflow](household_fe.md), [script](household_fe.td): full-dummy R QR/common-intercept covariance, all source and population/unit-specific predictions. |
| H-RE-ML / 112–116 | Gaussian marginal ML, joint information, components, likelihood/LR, stored remle | Validated bounded [ML workflow](household_re_ml.md), [script](household_re_ml.td): R profile/analytic joint information/nlme, 210 quantities and all predictions. Historical five coefficient-SE and both component-SD-SE differences remain unresolved; do not mark printed inference parity. |
| H-BP / 118–121 | Refit RE then Breusch–Pagan random-effect LM diagnostic | Validated bounded [BP LM workflow](household_bp_lm.md), [script](household_bp_lm.td): 69 independent R QR/plm quantities and all source/prediction rows on ASCII/precise DTA; balanced, unbalanced/singleton and negative-score controls. Uses the legacy squared-score chi-square1 reference, not a one-sided variance test or ML boundary LR; DTA LM matches logged432.75. Native workflow retains pooled OLS and does not need an RE fit. |
| H-HAUSMAN / 123–127 | Classical FE-vs-RE slope specification test | Validated bounded [joint Hausman workflow](household_hausman.md), [script](household_hausman.td): all six FE/equal-group-between RE slopes, separate native covariance scales and full matrices, parent-scaled SPD-only difference,139 independent R QR quantities/all source and prediction rows on ASCII/precise DTA, plus20 printed DTA author facts. DTA17.8864248463/p.00652238245 matches17.89/.0065. Retained RE ownership, model/design mismatch, indefinite/singular/cancellation and current-data/state/export paths are tested. Classical IID assumptions only; not robust/survey, common-scale or generalized/rank-reduced inference. |
| H-GEE / 129–133 | Gaussian identity exchangeable population-averaged fit, working inference, stored pa | Validated bounded [GEE workflow](household_gee.md), [script](household_gee.td): dense R/geeM and 16 printed DTA facts; RSS/N/pair moments/normal inference. Native uncorrected commune sandwich is an additional separate uncertainty choice. |
| H-REPORT-OLS / 135–138 | Named olsiid/olshet/olsclust coefficient/t/R²/N comparison | Validated [three OLS columns](household_comparisons.md). All 48 compact author cells checked against the precise-DTA fits. IID and HC1 use residual t(4999) and CR1 uses t(193). |
| H-REPORT-MIXED / 139–140 | Named pa/fe/refgls/remle coefficient/t/R²/N comparison | Validated [four panel columns](household_mixed_report.md) and [combined report](household_comparisons.md). The compact author display agrees on 65 numbers and 71 blank cells. Named FE retains within fit measures. Named ML includes component SDs, delta SEs and descriptive ratios. Seven detailed historical ML SE differences remain open. |
| H-BOOT-OLS / 142–155 | Whole-commune OLS B500, bias/SE/95% intervals and displayed estimate/SE ratios | Validated bounded [OLS bootstrap](household_ols_bootstrap.md), [script](household_ols_bootstrap.td): independent R refits/full B−1 covariance/type7 intervals, native non-Stata stream. All seven [tols ratios](household_bootstrap_ratios.md) checked separately for native and historical output. Historical draws and interval method unverified. |
| H-BOOT-FE / 157–166 | Whole-commune FE B500 and tfe display | Validated bounded [FE bootstrap](household_fe_bootstrap.md), [script](household_fe_bootstrap.td): all500 R QR distinct-copy fits, re-normalized intercept/full covariance/ordered draws. All seven [tfe ratios](household_bootstrap_ratios.md) checked within each stream. Historical repeated-ID, draw and interval behavior unverified. |
| H-BOOT-RE / 168–171 | Whole-commune RE-GLS B500 and tre display | Validated bounded [RE bootstrap](household_re_bootstrap.md), [script](household_re_bootstrap.td): all500 R component/quasi-GLS refits with distinct copied IDs/full covariance/draws. All seven [tre ratios](household_bootstrap_ratios.md) checked within each stream. Numerical gates apply. Historical draws remain unverified. |

## Individual program: 17 analytical/preparation/report blocks

| ID / source lines | Analysis, inference and post-estimation/report need | Status / executable workflow and independent evidence |
| --- | --- | --- |
| I-LOAD / 60–69 | Read/describe original DTA, rename six fields | Validated bounded [individual archive](native_sources.md), [script](../mma24p2poiscluster/individuals.td). All 12 original float columns, their summaries and six renames are checked. The wholly missing row stays in position 27,734 and drops from the clustered Poisson fit. |
| I-DESC / 71–74 | Table24.3 variable-wise source summaries | Validated [companion workflow](../mma24p2poiscluster/individual_descriptives.md)/[script](../mma24p2poiscluster/individual_descriptives.td),60 independent R fields, all27766 source/prepared records (retain wholly missing27734) and333180 available variable/key pairs on ASCII/precise DTA, plus60 printed DTA log facts. Per-variable N27765 is not source N27766; partial/all missing, N0/N1, permutations, JSON/text, state/export/failure/forgery controls included. [Compare both individual samples](summary.md). Age and binary injury differ, and three medical spending measures are absent. |
| I-DETAIL / 75 | Detailed LNHHEXP quantiles/tails | Validated [companion distribution](../mma24p2poiscluster/individual_distributions.md) with type 2 and type 7 percentiles, population-standardized skewness and kurtosis, sample variance and key-resolved extremes. All 24 printed DTA facts agree. The ties leave the historical quantile rule unidentified. |
| I-FREQ / 77–79 | Table24.5 PHARVIS frequency/percent/cumulative percent | Validated. The [frequency report](../mma24p2poiscluster/individual_distributions.md) matches all 90 log facts for 22 observed counts on 27,765 available rows, on both input modes. [All 11 book counts](../mma24p2poiscluster/visits.md) match before the empty record. The final 32 records include 29 zeros. Three fractions differ from rounding. |
| I-GRAPH / 81–82 | Discrete PHARVIS histogram plus kernel-density overlay | Validated [histogram and density overlay](../mma24p2poiscluster/individual_histogram.md). 27,765 individuals with observed counts, 31 unit bins and 993 Epanechnikov vertices on both source modes. Independent raw-sample R and SVG geometry checks. Historical smoothing and pixels unavailable. |
| I-EXPORT / 84–86 | Twelve-field ASCII source export | Validated bounded [ordered CSV](native_sources.md). All 333,192 positions match the ASCII within its displayed precision and recover the original floats after conversion. The wholly missing row remains present. Line wrapping and decimal rendering differ. |
| I-POIS-IID / 93–95 | Pooled Poisson model covariance/normal95/LR, stored poisiid | Validated bounded [pooled workflow](../mma24p2poiscluster/README.md), [script](../mma24p2poiscluster/individual_poisson.td): R GLM/full covariance/source/prediction audit; retained-X continuous effects are an extension. |
| I-POIS-ROBUST / 97–99 | Same mean, row-score robust normal/Wald, stored poishet | Validated bounded [pooled workflow](../mma24p2poiscluster/README.md): independent R N/(N−1) row-score covariance; not OLS HC1 or clustered uncertainty. |
| I-POIS-CLUSTER / 101–103 | Same mean, commune-score normal/Wald, stored poisclust | Validated bounded [pooled workflow](../mma24p2poiscluster/README.md): G/(G−1) covariance; one printed clustered ACTDAYS SE final digit unresolved, no tolerance widening. |
| I-RE / 105–109 | Shared-gamma RE Poisson joint coefficients/dispersion/information/boundary LR, stored poisre | Validated bounded [RE workflow](../mma24p2poiscluster/individual_gamma_re.md), [script](../mma24p2poiscluster/individual_gamma_re.td): direct R integrated likelihood/full covariance/236 quantities/all source and marginal predictions; 29 printed DTA facts. |
| I-RE-REPEAT / 111–112 | Repeat RE with explicit i(COMMUNE) | Source repetition, not a separate covariance method: executable command has no cluster option despite the preceding comment. Native [RE workflow](../mma24p2poiscluster/individual_gamma_re.md) specifies id(commune); no robust-RE coverage inferred. |
| I-FE / 117–119 | Conditional Poisson FE, slopes/information/normal95, stored poisfe | Validated bounded [FE workflow](../mma24p2poiscluster/individual_conditional_fe.md), [script](../mma24p2poiscluster/individual_conditional_fe.td): R dummy-GLM/direct conditional audit, 179 quantities, 20 printed DTA facts, retained-normalization predictions and zero-total exclusion. |
| I-REPORT-POOLED / 124–130 | poisiid/poishet/poisclust coefficient/statistic/R²/N comparison | Validated [named comparison](../mma24p2poiscluster/README.md#named-pooled-comparison) on 27,765 selected records and 194 communes. All 516 stored R quantities and 69 compact author cells checked on ASCII and DTA. Detailed ACTDAYS SE and printed Table 24.6 differences remain separate. |
| I-REPORT-MIXED / 131–132 | poisre/poisfe coefficient/statistic/R²/N comparison | Validated [two named columns](../mma23p1pannonlin/mixed_poisson.md) on ASCII and DTA with 339 R checks per source, 46 printed values and six blanks. Conditional FE removes 94 zero-group rows. Integrated gamma RE retains them. |
| I-BOOT-POOLED / 134–147 | Whole-commune pooled-Poisson bootstrap and tpois ratios | Validated bounded [pooled bootstrap](../mma24p2poiscluster/individual_pooled_bootstrap.md), [script](../mma24p2poiscluster/individual_pooled_bootstrap.td): 500 independent R QR refits/full covariance/type7 intervals/97,000 native-stream draws. All 11 [tpois ratios](../mma24p2poiscluster/individual_bootstrap_ratios.md) checked in native B=500 and historical B=50 displays independently. Historical draws unverified. |
| I-BOOT-FE / 149–155 | Whole-commune conditional-FE bootstrap and tpoisfe ratios | Validated bounded [FE bootstrap](../mma24p2poiscluster/individual_conditional_fe_bootstrap.md), [script](../mma24p2poiscluster/individual_conditional_fe_bootstrap.td): 500 R refits/96,500 ordered draws, distinct-copy IDs and193-group sample. All 10 [tpoisfe ratios](../mma24p2poiscluster/individual_bootstrap_ratios.md) checked within each stream. Nine of ten author original points match. MARRIED final digit and historical draws remain unresolved. |
| I-BOOT-RE / 157–160 | Whole-commune shared-gamma-RE bootstrap and tpoisre ratios | Validated bounded [RE bootstrap](../mma24p2poiscluster/individual_gamma_re_bootstrap.md), [script](../mma24p2poiscluster/individual_gamma_re_bootstrap.td): 500 R joint refits/97,000 draws/full covariance, all194 groups. All 12 [tpoisre ratios](../mma24p2poiscluster/individual_bootstrap_ratios.md) checked independently within each stream. Ten of twelve author original points match. Two final digits and historical repeated-ID treatment remain unresolved. |

## Source conflicts and next delivery

- P1 line51 calls ex2 household data; P2 lines53–56 call its people household
  data, claim N5006 and reverse the ex1 description. Actual data/log/native
  audits establish the household/individual cohorts above. Do not copy these
  comments into sample contracts.
- P2 header says Table24.6, analysis heading says p851, and report heading p852.
  [Compare the printed table on p. 852](../mma24p2poiscluster/visit_models.md)
  on two samples. Truncating the first segment's pooled coefficients gives all
  11 printed cells. All 54 detailed log z statistics match on the full sample.
  The printed cluster and panel inference remains different.
- P2 line138 says B500, but executable line139 sets50 and all three author-log
  bootstrap tables show50. P1 executable sets500 and its three log tables show500.
  Native workflows use B500/seed10001 and a specified non-Stata stream; source
  programs do not set that seed. Native percentile95 and source displayed
  normal/percentile/bias-corrected intervals must not be conflated.
- H-BP is a pooled-residual LM diagnostic; H-RE-ML's one-sided variance LR is
  not a substitute. H-HAUSMAN must not be implemented as a generic inverse of a
  possibly indefinite covariance difference or advertised as cluster-robust.
- Bootstrap coefficient/SE ratios are descriptive source displays, not evidence
  of valid finite-sample t tests. Current B−1 covariance/percentile evidence does
  not automatically validate those separate displays or their historical RNG.

**Required inference follow-up:** the five printed household ML coefficient-SE
and two component-SD-SE discrepancies. [Reference reconnaissance](https://github.com/SaehwanPark/tabdat-explore-rs/pull/431#issuecomment-6704387880)
ruled out ordinary expected Fisher, merely changing SD coordinates and evaluating
the printed parameter centres; the official2005 wrapper delegates covariance to
`_XTRENORM`, whose implementation was not in the archive. No historical core/VCE
or compatible licensed reference run is available locally; the cause remains
unverified. Do not change native inference or tolerances to manufacture parity.

The two compact comparisons have separate checks for the printed numbers and
blank equation cells. [Table 24.4](household_models.md) also contrasts the
program with fixed-correlation GLS. All 22 single-commune omissions giving
4,977 households miss the printed expenditure statistic at rho 0.12.
[Table 24.3](summary.md) separates recovered urban residence
from the unavailable individual medical spending measures. The detailed ML
standard errors still need independent reconciliation.
This inventory closes neither Chapter24 nor
the full-book inventory requirement; no required illustration is excluded.
