# Chapter21 manual-program inventory

**Scope:** all29 analysis/preparation/reporting requirements of the March2005
`mma21p2panmanual.do`, not a claim of complete Chapter21/book inventory or execution.
The [first-program inventory](inventory.md) remains separate. Native implementation,
source equivalence and independently audited inference are distinct statuses here.
Shared analyses overlap the first program;29 source requirements do not mean29
new or independent textbook illustrations.

## Publisher catalog and provenance

The live [publisher program index](https://cameron.econ.ucdavis.edu/mmabook/mmaprograms.html)
(lines1014–1065 as retrieved2026-11-04) lists:

| Program | Actual source | Coverage inventory |
| --- | --- | --- |
| First: FE/RE | [mma21p1panfeandre.do](https://cameron.econ.ucdavis.edu/mmabook/mma21p1panfeandre.do) | [20 first-program requirements](inventory.md) |
| Second: transformed OLS | [mma21p2panmanual.do](https://cameron.econ.ucdavis.edu/mmabook/mma21p2panmanual.do) / [output](https://cameron.econ.ucdavis.edu/mmabook/mma21p2panmanual.txt) | This document's29 requirements |
| Third: residual analysis | [mma21p3panresiduals.do](https://cameron.econ.ucdavis.edu/mmabook/mma21p3panresiduals.do) | [Source-scoped inventory](residual_inventory.md); level, pooled/FE/RE/annual-FD matrices, individual lag,1979 fit and combined residual report validated within bounded contracts; exact historical RE mean digit and external FD reload identity remain open |
| Fourth: pooled OLS/GLS | [mma21p4pangls.do](https://cameron.econ.ucdavis.edu/mmabook/mma21p4pangls.do) | [GLS source inventory](gls_inventory.md); bounded independent-, exchangeable- and AR1-working reports are validated; period-standardized unstructured GEE is executable but differs from Stata's documented formula and author output; bootstrap and mixed reporting remain open |

The overview inside both first/second programs instead spells the second
`mma21p2panfeandre.do` and fourth `mma21p4panpangls.do`. Those exact live URLs
returned HTTP404 on2026-11-04. They are stale overview names, **not** evidence of
two additional implemented/absent analyses. The actual filenames above are supported
by live index links, successful HTTP200 source retrieval and matching program headers.
An exact Wayback CDX query for `cameron.econ.ucdavis.edu/mmabook/mma21p4panpangls.do`
(status200 filter, collapsed digests) returned an empty list; no archived content or
capture timestamp was recovered. That does not prove the alias never existed.

SHA256 of retrieved, unmodified source bytes (line references below preserve the
360-line manual program; do not normalize CRLF before checking hashes):

| Source | SHA256 |
| --- | --- |
| Program index | `d9f01aa7013e38ecf715b59a63f70f6de0b2a3c8cacbb80c2e47f3343fb11728` |
| Manual .do,13291 bytes | `0d02574be8958fbb7c67f41e488da9eb5c5d221d48acb106ce926f2f6c4e97f7` |
| Manual .txt,50856 bytes | `4de5e4335efb939deacf30a52b533b0959b371e1e78b9d33e64652fce56f126d` |
| Residual .do | `6c4ccfa560eb8f818412e87895e4c205f51c1e00865346f3b0c532902b7a43e8` |
| Actual GLS .do | `dde40722e3de67cb2b447792e28ffc14e7b6144ad6dae89ecb23f0e0fa694b6f` |

Raw MOM.dat is the same5,320-row/532-person/1979–1988 eight-column source pinned
in [inventory.md](inventory.md). This program explicitly assumes one wage slope,
complete balanced T10 people and no extra covariates. It is not the higher-precision
Chapter22 data. Its header cites§21.3.1–3 pp709–714; block7 cites§21.4.3 pp717–719,
and the final tables identify Table21.2 p710. No publisher program/data is vendored.

## Semantics that prevent false coverage

- Baseline native Between/FE/RE-GLS/ML fits run first; GLS and ML each save their
  own variance components and `theta=1-sqrt(sigma_e²/(10*sigma_u²+sigma_e²))`.
  The later OLS transformations freeze those original theta values. They are not
  component-refitting bootstraps or marginal-ML observed-information inference.
- `N=5320`, `G=532`, two-parameter auxiliary OLS has residual DF5318; canonical
  absorbed one-slope FE uses4787. Equal-person Between OLS has N532/DF530.
  The augmented Hausman auxiliary regression has three parameters/DF5317.
  Reusing canonical FE covariance does **not** validate manual auxiliary covariance.
- The centered FE auxiliary intercept is numerically zero, not the normalized
  level intercept. The RE auxiliary intercept is `(1-theta)*population_intercept`.
  Intercept labels/scales and named coefficient ordering must remain explicit.
- Ordinary auxiliary OLS uses RSS/(N-K); row-HC1 uses N/(N-K) score correction and
  is **not panel robust**. Person-cluster auxiliary OLS uses grouped scores and
  G/(G-1)*(N-1)/(N-K), t/F denominator G-1. Canonical nested-unit FE corrections
  can differ; do not substitute its already-validated cluster SE for this row.
  Ordinary/row-HC1 auxiliary references are working comparisons, not automatically
  valid canonical FE inference: demeaning induces dependence and estimates unit
  means. The clustered interpretation still assumes independent people and
  adequate cluster asymptotics; not all rows are valid under the same error law.
- The pooled-OLS label says not relevant and has no active fit. Despite a broad
  heading mentioning FD, the active transformations here are mean/quasi
  differences, not an annual-lag FD regression; do not invent missing fit blocks.
- Global `nreps=500` does not override the Between block's literal B200. That
  block has **no preceding explicit seed reset**. FE/GLS/ML bootstrap blocks each
  reset10001 and use B500. Our B200 workflow chooses explicit native seed10001
  for reproducibility; it is not a replay of unspecified source-session RNG.
- Lines302–303, labelled/stored as `remlehet`, actually fit **GLS-transformed**
  variables with HC1. The output log repeats this at863–879, and its final ML
  comparison at1018ff contains that GLS row. Do not silently call it ML-HC1 or
  substitute a corrected ML design while claiming literal historical equivalence.
  A future workflow must label source-as-written versus any corrected extension.
- The nonrobust auxiliary Hausman statistic is distinct from the native classical
  covariance-difference test. The source prints squared auxiliary t statistics;
  our [robust workflow](robust_hausman.td) separately labels finite-sample F versus
  asymptotic chi-square calibration and assumes independence across people.

## Existing evidence keys

- **BE:** [Native fit and stored comparison](native_between.md), [between.td](between.td), [R inference](between_reference.R), and
  [README evidence](README.md). Classical/HC1 mean-record inference is audited.
- **BASE-FE:** [within.td](within.td), [within R](within_reference.R), and the
  distinct [classical normalized-intercept increment](classical_intercept.md).
- **BASE-GLS/ML:** [GLS](random_effects.td)/[R](random_effects_reference.R),
  [ML](random_effects_ml.td); independent ML kernel/reference evidence is linked
  in README. Historical Stata8 ML-SE differences remain unresolved.
- **FE-AUX-BOOT:** [within_bootstrap.td](within_bootstrap.td)/[R](within_bootstrap_reference.R):
  source500 raw-copy bootstrap summaries/predictions audited, not a dedicated
  audit of all classical/HC1/cluster auxiliary-OLS inference rows.
- **FE-AUX-COV:** [manual FE covariance comparison](manual_fe_covariance.md)
  validates all three auxiliary matrices/slope intervals, exact owned samples/
  cluster labels and named reports on original/interleaved controls. Centered
  intercept t/p are artifacts, not interpreted inference; canonical FE context
  appears in the [combined comparison](manual_comparisons.md).
- **GLS-AUX-BOOT:** [fixed-theta script](random_effects_gls_bootstrap.td)/[R](random_effects_gls_bootstrap_reference.R):
  theta, quasi/population scaling,500 bootstrap summaries and original predictions
  audited; this is not ML-theta or a complete analytic covariance-row comparison.
- **GLS-AUX-COV:** [fixed-GLS covariance comparison](manual_gls_covariance.md)
  validates all three original-theta matrices/both coefficient intervals,
  population/quasi scaling, exact named samples and original/interior/theta0
  predictions. Signed raw unit variance is retained; no component refitting,
  native RE snapshots or full mixed saved comparison is claimed.
- **HM-CL:** [robust_hausman.td](robust_hausman.td)/[R](robust_hausman_reference.R)
  and [README interpretation](README.md). Do not replace it with
  [classical covariance-difference Hausman](classical_hausman.md).
- **BE-BOOT:** [manual B200](between_bootstrap.td)/[R](between_bootstrap_reference.R),
  retaining B200 defaults; [first-program B500](between_bootstrap_b500.md) is separate.

## Exact manual-program requirements

`Validated bounded` means the linked declared native target has independent
original-sample evidence, **not** complete Stata state/statistic/output parity.
`Partial` names usable evidence and what is still unaudited. `Missing` means no
complete source-specific workflow/reference has been established by this inventory;
generic parser/OLS capability alone does not close that requirement.

| ID / .do lines | Exact outcome / inference or artifact | Current status and evidence |
| --- | --- | --- |
| P2-DATA / 80–92 | Load exact MOM source, describe/sample counts, declare global500 | [Source, wide and prepared summaries](manual_comparisons.md) cover 43 rows on the exact keyed sample. Bootstrap sizes are specified separately. |
| P2-BASE-BE / 101–102 | Native Between baseline/store, balanced sample and panel metadata | Validated [native equal-unit fit](native_between.md) with source and mean positions, panel keys and retained comparison |
| P2-BASE-FE / 104–105 | Canonical absorbed FE baseline/store | [Canonical and centered columns](manual_comparisons.md) retain normalized FE, absorbed DF and the distinct centered intercept. |
| P2-BASE-GLS / 107–112 | Native RE-GLS baseline/store and original component-derived theta | [Named GLS baseline](manual_comparisons.md) and original fitted theta agree with R/plm. |
| P2-BASE-ML / 114–119 | Marginal ML baseline/store and separate ML-derived theta | [Marginal ML baseline](manual_comparisons.md) uses joint curvature and a separate fitted theta. Printed uncertainty details remain separately qualified. |
| P2-PREP / 125–144,159–235 | Ordered ten-year person means, FE deviations and both fixed quasi-transforms; long prepared-data artifact | [Ordered MOM2.csv](manual_comparisons.md) checks all 5,320 × 17 cells including the 14 source columns, original row number and both weights. Binary DTA identity stays outside scope. |
| P2-BE-IID / 146–147 | Equal-person mean OLS, classical covariance/DF530, stored fit | Validated bounded: BE; see separate comparison requirement |
| P2-BE-HC1 / 150–151 | Same mean-record design, independent-person HC1, stored fit | Validated bounded: BE |
| P2-BE-BOOT / 154–155 | B200 mean-record pairs, no prior seed reset, both coefficient SEs | Validated bounded native-stream: BE-BOOT; explicit native seed extension, not historical draw replay |
| P2-FE-IID / 240–241 | Centered auxiliary OLS with intercept, DF5318 | Validated bounded working comparison: FE-AUX-COV, not absorbed-FE covariance |
| P2-FE-CL / 244–245 | Same centered design, person-cluster OLS correction/DF531 | Validated bounded: FE-AUX-COV, explicit CR1/sample/DF; no centered-intercept t/p interpretation |
| P2-FE-BOOT / 249–251 | Fixed centered inputs, whole-person B500/reset10001, both coefficients | Validated bounded native-stream: FE-AUX-BOOT; centered intercept not level-intercept uncertainty |
| P2-FE-HC1 / 254–255 | Centered design, row-HC1 comparison (not panel robust) | Validated bounded working comparison: FE-AUX-COV; no claim of panel-robust validity |
| P2-GLS-IID / 264–265 | Original GLS-theta quasi OLS, transformed intercept/DF5318 | Validated bounded working comparison: GLS-AUX-COV, quasi/population covariance scaling and normal/t distinction explicit |
| P2-GLS-CL / 268–269 | Fixed GLS-theta quasi OLS, person-cluster covariance/DF531 | Validated bounded: GLS-AUX-COV, CR1/exact samples/both coefficient intervals |
| P2-GLS-BOOT / 273–275 | Fixed GLS-theta whole-person B500/reset10001 | Validated bounded native-stream: GLS-AUX-BOOT; not component-refitting GLS bootstrap |
| P2-GLS-HC1 / 278–279 | Fixed GLS quasi design, row-HC1 comparison | Validated bounded working comparison: GLS-AUX-COV, not arbitrary within-person robust inference |
| P2-ML-IID / 288–289 | Fixed original ML-theta quasi OLS, transformed intercept/DF5318 | Validated bounded working comparison: [ML-AUX-COV](manual_ml_covariance.md); marginal ML information is not this covariance |
| P2-ML-CL / 292–293 | Same fixed ML quasi design, person-cluster OLS | Validated bounded: ML-AUX-COV, CR1/exact samples/both intervals; not native joint ML score sandwich |
| P2-ML-BOOT / 297–299 | Fixed ML quasi design, whole-person B500/reset10001 | Validated bounded native-stream: [ML-AUX-BOOT](manual_ml_bootstrap.md); component-refitting marginal-ML bootstrap remains a different target |
| P2-ML-HC1-SOURCE / 302–303 | Source-as-written GLS HC1 stored under ML label | [Source-as-written comparison](manual_comparisons.md) keeps the original name and explicitly shows the GLS outcome, slope and HC1 covariance. This is a duplicate of the GLS HC1 design. |
| P2-HM-IID / 314–316 | GLS quasi response/design plus within wage, ordinary auxiliary coefficient t² | Validated bounded: [HM-IID](iid_hausman.md), working F versus asymptotic chi-square explicit; not covariance-difference Hausman |
| P2-HM-CL / 320–322 | Same augmented design, clustered auxiliary coefficient t² | Validated bounded: HM-CL, with calibration/assumptions explicitly labelled |
| P2-REPORT-BE / 331–332 | Stored native/OLS/HC1 comparison, named coefficients and N/ll/R²/sums/RMSE/DF | Validated [three-column comparison](native_between.md) against all 33 numbers and nine blanks, including 5,320 source rows and 532 means |
| P2-REPORT-FE / 333–334 | Canonical/auxiliary-iid/HC1/cluster comparison with correct intercepts/DF | [Four columns](manual_comparisons.md) validated with normalized and centered intercepts, overall and within TSS and three distinct DF conventions. |
| P2-REPORT-GLS / 335–336 | Native/quasi iid/HC1/cluster comparison and scale-aware coefficients | [Four columns](manual_comparisons.md) validated with separate population and transformed intercepts and no native GLS likelihood. |
| P2-REPORT-ML / 337–338 | Marginal-ML/quasi iid/source-labelled GLS-HC1/quasi cluster comparison | [Four columns](manual_comparisons.md) validated with the original GLS-HC1 anomaly. Marginal LL rounds to −266.911 in double precision and −266.912 on binary32 input. |
| P2-REPORT-BOOT / 341–346 | Four coefficient-SE matrices, named ordering, separate fixed-transform targets | [Combined matrices](manual_bootstrap_matrices.md) with 1,700 paired native-stream refits. The source draws remain unverified. |
| P2-REPORT-DIAG / 349–354 | Both original theta values and robust/nonrobust auxiliary H scalars together | [Combined diagnostics](manual_comparisons.md#interpret-the-extra-within-wage-term) cross-check both weights, auxiliary F tests and partial regressions. The binary32 sensitivity matches all four printed values. |

## Delivery and verification limits

The initial inventory changed no estimator. Source/code/log and relevant
workflows/references were inspected; all active baseline/auxiliary fits,
bootstraps, Hausman and reporting commands are assigned above. Hash/line coverage,
local links and diff are checked. The subsequent [FE-AUX-COV workflow](manual_fe_covariance.md)
adds independent68-field original/interleaved references/full matrices/intervals
and exact sample/source/prediction evidence, without changing shared primitives.
Do not confuse that bounded evidence with source/intercept/historical parity or
whole-program completion.

The subsequent [GLS-AUX-COV workflow](manual_gls_covariance.md) adds120 original
R/plm/QR quantities/full matrices/both intervals and population/quasi predictions,
including interior/theta0 controls. The [nonrobust auxiliary Hausman comparison](iid_hausman.md)
adds39 independent original fields and all5,320x18 cells alongside HM-CL, with
auxiliary t²/F versus asymptotic chi-square calibration explicit, not substituted
by native covariance-difference Hausman. The [fixed-ML auxiliary covariance comparison](manual_ml_covariance.md)
adds66 original likelihood/QR fields and all5,320x22 cells, including boundary
and interior controls. The [fixed-ML auxiliary bootstrap](manual_ml_bootstrap.md)
adds22 independent aggregate fields,500 QR refits and all5,320x22 cells; it does
not re-estimate components. The [combined comparison](manual_comparisons.md)
checks all four compact tables and the auxiliary contrast. The [four fixed-transform matrices](manual_bootstrap_matrices.md)
use ordered native draws. All 29 requirements now have bounded workflows.
Source RNG equivalence and historical ML uncertainty remain open.
