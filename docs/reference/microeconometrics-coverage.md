# Graduate microeconometrics coverage and replication ledger

## Authority and status

The product target is practical graduate-level econometrics, with at least the
empirical analyses in Cameron and Trivedi, *Microeconometrics: Methods and
Applications* (Cambridge University Press, **2005**) as the long-term analytical
acceptance target. This is not *Microeconometrics Using Stata*, and it does not
require exact Stata/Python command compatibility.

- [SPEC](../../SPEC.md) records **current executable capabilities**.
- [Roadmap](../TABDAT_RUST_PORT_ROADMAP.md) sets **delivery priorities**.
- This ledger records **analytical gaps and replication evidence**. Planned rows
  are not promises of installed commands, numerical validation or release readiness.
- The [development-status assessment](../artifacts/research/graduate-microeconometrics-gap-assessment.yaml)
  is a commit-specific research snapshot, not a live backlog.

## Required method coverage

All rows below are required target areas. Delivery may be incremental; advanced
methods are not optional merely because they follow the graduate-core milestone.
Detailed scope is determined by the empirical illustrations and their assumptions,
not by implementing every estimator mentioned in a chapter.

| Book chapters / area | Installed baseline | Required remaining outcomes |
| --- | --- | --- |
| 4: Linear, IV and quantile models | Bounded OLS with [two-way categorical and continuous interactions](../../examples/factor-interactions/README.md), [Tables 4.3 and 4.4](../../examples/mma04linear/README.md) with named WLS/diagonal GLS and 2SLS comparisons, HC1/one-way cluster inference; IID-location, robust and one-way cluster qreg, joint IID/whole-cluster pairs quantile bootstrap with retained cross-quantile tests, Figure 4.1 pointwise slope bands and [simultaneous finite-grid bands](../../examples/mma04p2qreg/bands.md) | Remaining IV diagnostics, quantile effects and continuous-process bands, cross-estimator factor designs, broader interactions and weight semantics |
| 5–6, 10: ML/NLS, GMM/systems, optimization | Least squares, bounded binary logit/probit MLE/QR, explicit-formula unweighted NLS, Gaussian mean and scale with joint inference, [one-step SUR](../../examples/mma13p2bayesgibbs/sureg/README.md), [iterated SUR](../../examples/mma13p2bayesgibbs/sureg/iterated.md), [one-step and iterated 3SLS](../../examples/klein-reg3/README.md) and the Chapter 10 six-round scoring illustration | Remaining nonlinear/system estimation, identification, optimization and valid covariance/convergence diagnostics |
| 7–8: Testing and specification | Linear restrictions, mean tests, VIF; binary LR/normal coefficient, robust/clustered omnibus Wald, retained-fit Wald restrictions, continuous product-rule delta AMEs and bounded 0/1 probability changes in additive and two-way interaction designs | Further model-specific LR/LM/specification tests, nonlinear restrictions, comparison and uncertainty |
| 9: Nonparametric/semiparametric | [Ten kernel shapes](../../examples/mma-curves/README.md#kernel-functions), original 177-row PSID Figure 9.1 histogram, bounded Figure 9.2 bandwidth and Figure 9.4 kernel comparisons, and native centred-rank LOWESS Figure9.3 source-data adaptation, [restricted cubic schooling profiles](../../examples/mma09p1np/spline.md), [local constant and linear fits](../../examples/mma09p1np/local.md); Figures 9.5–9.7 running means, kernel, LOWESS and differences on the original 100 synthetic rows | Further density estimates and remaining local or semiparametric regression; historical Figure 9.3 internal tie order unobserved; no general KDE command or uncertainty |
| 11–13: Bootstrap, simulation, Bayesian | Bounded seeded IID and whole-cluster OLS pairs, joint IID and whole-cluster quantile pairs, studentized exponential regression, selected Poisson/panel refits, midpoint and Monte Carlo normal integration, Chapter 12 inverse transformation and accept-reject diagrams, simulated likelihood and moments for a Gumbel-normal location model, the Figure 13.1 normal posterior, [RAND empirical Bayes ridge](../../examples/mma16p3selection/bayes.md) plus [Gaussian MCMC and predictive responses](../../examples/mma13p2bayesgibbs/separate.md) and [paired system posterior contrasts and prediction](../../examples/mma13p2bayesgibbs/joint/README.md) with [two-equation SUR Gibbs sensitivity](../../examples/mma13p2bayesgibbs/sensitivity.md) | Residual/parametric/general-estimator bootstrap and automatic FE/RE refits, broader simulation and Bayesian estimation and diagnostics |
| 14: Binary outcomes | [Probability-weighted logit, logistic and probit](../../examples/nhanes-survey/binary.md) with one-stage survey inference. [Exactly identified Gaussian IV probit](../../examples/mma04linear/iv_probit.md) with one continuous endogenous regressor, joint inference and two probability estimands, [fractional logit/probit on Vietnam cell shares](../../examples/mma24p2poiscluster/fractional.md) with a row or commune sandwich and mean predictions, [Bayesian logit and charter selection probabilities](../../examples/mma14p1binary/bayes.md), model-based/robust/one-way clustered logit and probit with [two-way categorical and continuous interactions](../../examples/factor-interactions/README.md), probabilities/xb and current-row probability delta SEs/link-scale intervals, continuous retained-X product-rule delta AMEs and numeric 0/1 retained-source discrete changes in additive and two-way interaction designs, factor-level average probability contrasts with delta uncertainty, retained-fit Wald restrictions, unweighted model-based grouped Hosmer–Lemeshow calibration and descriptive retained-sample cutoff classification; validated native §14.2 tables/figure under explicit conventions; [synthetic interaction discrete-change evidence](../../examples/binary-interaction-discrete-change/README.md) | Higher-order interactions, other binary specification tests, broader endogenous binary models, weighted fractional regression and remaining illustration outputs/graphics |
| 15: Multinomial outcomes | Bounded person-level MNL fit/probabilities/joint-delta AMEs and one-outcome IIA tests; balanced price/catch and combined fixed-utility conditional choice with keyed probabilities and own/cross delta effects; restricted nested choice; source audits of three principal Table15.2 coefficient columns and conditional MNL encoding; [ordered-logit fit, predictions and delta-method probability effects](../../examples/ordered-logit/README.md) on Copenhagen housing and [proportional-odds score test](../../examples/ordered-logit/doctor-visits/README.md) on Australian doctor visits | Broader choice-set and ordered-model semantics and remaining source illustrations |
| 16: Censoring, truncation, selection | [Figure 16.1 conditional means](../../examples/mma16p1tobit/figure.md), [four censored and selected comparisons](../../examples/mma16p1tobit/comparisons.md), [Table 16.1](../../examples/mma16p3selection/reports.md), [dollar expectations](../../examples/mma16p3selection/levels.md), [local censored median](../../examples/mma16p1tobit/clad.md), [corrected inverse Mills ratio](../../examples/mma-curves/README.md#inverse-mills-ratio), validated bounded Gaussian Tobit (lower-censored and two-limit), lower-truncated Gaussian ML, default joint IID Gaussian Heckman ML for the RAND illustration, and corrected explicit two-step author-program workflows, with declared covariance and current point predictions | Remaining censoring/truncation, general selection, two-part and multivariable CLAD workflows and illustrations; bounded Heckman fits are not causal or general Chapter16 coverage |
| 17–19: Survival, heterogeneity, multiple hazards | [Four Weibull curves](../../examples/mma-curves/README.md#weibull-curves), [survival declarations](../../examples/mma17p2kmextra/declared.md), [Exact conditional failure odds](../../examples/mma17p4duration/exactp.md), [Efron sensitivity analysis](../../examples/mma17p4duration/efron.md), [stratified Cox extension](../../examples/mma17p4duration/strata.md), [Cox time interaction checks](../../examples/mma17p4duration/ph.md), [conditional UI ratios and Wald restrictions](../../examples/mma17p4duration/ui_contrasts.md), [four PH hazard ratio tables](../../examples/mma17p4duration/hazard_ratios.md), [native exponential regression](../../examples/mma17p4duration/native_exponential.md), [log-rank and weighted tests](../../examples/mma17p4duration/tests.md), [terminal and SVG survival plots](../../examples/mma17p4duration/graphs.md), [grouped risk tables and scores](../../examples/mma17p2kmextra/sts.md), [survival quartiles and subject descriptions](../../examples/mma17p2kmextra/summary.md), [Cox risk intervals with time-varying covariates and cluster inference](../../examples/heart-cox/README.md), [566-strike baseline comparison](../../examples/mma17p1km/baseline.md), validated strike and artificial 80-spell KM/NA workflows plus original3343-spell exponential/Weibull/Gompertz/Cox-Breslow cause-specific regression, exponential and Weibull with unshared inverse-Gaussian and gamma frailty, robust inference, net-survival predictions and an owned Cox reference baseline and [competing incidence](../../examples/mma19p1comprisks/cif.md) | Time transformations, multiple strata keys, exact marginal ties, shared frailty and additional mixtures, richer parametric/Cox and multiple-event analyses and broader competing-risk designs |
| 20: Counts | [Survey Poisson](../../examples/nhanes-survey/poisson.md), [hurdle Poisson and NB2](../../examples/mma20p1count/hurdle.md), [Zero-inflated Poisson and NB2 on RAND](../../examples/mma20p1count/zero_inflated.md), model-based/independent-row robust unweighted Poisson and joint beta/lnalpha NB2, fixed offsets and bounded `exposure(var)`, means/xb, descriptive deviance/Pearson and retained-X continuous delta effects; retained-fit Wald restrictions and covariance-aware `lincom`; Poisson NB1- and NB2-direction score tests with model/row/cluster score variance; model-based unclustered and one-way cluster-robust score-adjusted NB2 grouped goodness-of-fit tests; validated Table20.5 coefficient/inference portions, audited original-person clustered extensions and descriptive retained observed/fitted probability-frequency bins; current-row PMF/CDF cutoffs0..100000 with a bounded expanded-work contract | Exposure integrations beyond unweighted Poisson/NB2, household/site/multiway/panel inference, broader survey count models, unresolved printed Table20.6 NB2 row, other formal NB specification tests and robust/clustered NB boundary-LR reference, broader mixtures, remaining illustrated outputs |
| 21: Linear panels | [Declared keys and per-variable within and between transforms](../../examples/mma21p1panel/declared.md), [integer-period lags, leads and changes](../../examples/mma21p1panel/calendar.md), native [keyed linear RE predictions and conditional residuals](../../examples/mma21p1panel/random_effects_residual_correlations.md), [equal-unit Between regression](../../examples/mma21p1panel/native_between.md), bounded legacy-convention Gaussian PA SQL composition with working/uncorrected unit-sandwich normal95 and independently validated source predictions, native SQL/OLS POLS, annual FD and Between classical/HC1 portions, native balanced/unbalanced Swamy–Arora model-based/unit-cluster RE-GLS and balanced/unbalanced Gaussian RE-ML with interior full joint unit-score inference, plus bounded explicit-key within FE slope/conditional-prediction workflow and normalized-level-intercept pairs bootstrap (raw-copy R QR evidence, full coefficient covariance/type7 intervals, retained original FE state), the conventional pooled-versus-within unit-effects F test for nonclustered fits (clustered fits withhold this classical reference) plus the cluster-robust Mundlak (1978) unit-effects Wald test, retained effects and independent original-source evidence | Date calendars and inline lag operators, remaining illustrated ML inference, individual FE intercept uncertainty, two-way effects, panel-specific diagnostics/comparisons, bootstrap and remaining table/figure illustrations |
| 22–23: Extended/nonlinear panels | [Exact conditional binary logit on MOM](../../examples/mma21p1panel/panel_logit.md) with model or unit sandwich covariance and conditional predictions, bounded clustered two-step linear IV GMM and source-specific first-difference panel workflow; Chapter 23 full-decade patents preparation with pre-restriction lags/summaries, log-patents pooled/FE/RE linear panels, pooled Poisson with a whole-firm bootstrap, native one-slope conditional-FE Poisson source replay and a separate SQL whole-firm bootstrap, exponential-mean NLS with auxiliary firm sandwich and a whole-firm bootstrap, bounded native balanced exchangeable Poisson GEE with owned marginal predictions and a separate SQL distinct-copy whole-firm bootstrap, a bounded shared-gamma random-effects Poisson composition with a distinct-copy whole-firm bootstrap, and a bounded normal random-intercept Poisson composition | General dynamic GMM, broader conditional-FE inference and broader native normal random-effects count panels, general GEE and other nonlinear panels with instrument controls and appropriate inference |
| 24: Stratified/clustered samples | Bounded household OLS/FE/RE/GEE and individual Poisson workflows with one-way cluster covariance and audited whole-cluster bootstrap compositions. [NHANES II](../../examples/nhanes-survey/README.md) independently checks one-stage probability-weighted summaries (with optional stratum finite-population corrections), [linear regression](../../examples/nhanes-survey/regression.md), [binary regression](../../examples/nhanes-survey/binary.md) and [Poisson](../../examples/nhanes-survey/poisson.md) | Additional design-based models, multistage designs and remaining Vietnam workflows |
| 25: Treatment evaluation | [NSW experimental benchmark](../../examples/mma25p3extra/README.md), [partial-linear adjustment](../../examples/mma25p3extra/dml.md), [CPS](../../examples/mma25p3extra/cps.md) and bounded NSW/PSID comparisons, [common-adoption two-way DID](../../examples/mma25p1treatment/did.md), [adjusted paired changes](../../examples/mma25p1treatment/drdid.md), assignment-logit overlap diagnostics, [adaptive score balance](../../examples/mma25p2matching/README.md), normalized IPW ATT, [nearest, radius, kernel and stratified comparisons](../../examples/mma25p2matching/matching.md), Abadie–Imbens analytical nearest-neighbor ATT variance (holding the score fixed) and [descriptive resampling](../../examples/mma25p2matching/bootstrap.md) with independent R checks | General treatment estimators, estimated-score matching uncertainty, sensitivity/overlap extensions and remaining illustrations |
| 26: Measurement error | Seeded logit attenuation simulation for the corrected Table 26.1 companion program, with paired Monte Carlo uncertainty and a [conditional ML correction](../../examples/mma26p1melogit/correction.md), plus [both Table 26.2 grids](../../examples/mma26p1melogit/power.md) | Historical Table 26.2 inputs, unknown measurement laws, other correction/IV methods and remaining source experiments |
| 27: Missing data | Missingness inspection/finite-case exclusions; bounded author-data complete-case versus single-mean-fill OLS comparison | Imputation models, multiple-imputation pooling and diagnostics; single-fill classical SE omit missing-value uncertainty |

Chapters 1–3 supply assumptions and data-structure context rather than a separate
estimator checklist. Reproducible random draws from Appendix B are an enabling
requirement for simulation methods. Existing linear reference tests establish
bounded numerical behavior, **not a validated textbook replication**.

## Empirical illustrations and open gaps

The [companion-program index](mma-program-inventory.md) maps all 59 unique
analysis programs in the authors' public list to the corresponding section,
inputs and nearest evidence. A single script can contain many unverified
outputs. The [figure and table register](mma-illustrations.md) indexes
all 43 figures and 102 tables against the publisher's 2005 lists. It
links bounded evidence and identifies work still needed. Unnumbered examples
and exercises still need separate review.

The [Chapter21 first-program block inventory](../../examples/mma21p1panel/inventory.md)
splits MMA-PANEL into 20 source-pinned requirements with data/preparation,
model/inference/post-estimation needs, executable workflows and independent
reference links or explicit missing evidence. The bounded [Gaussian
population-averaged GEE composition](../../examples/mma21p1panel/gaussian_pa.md)
now validates the legacy Pearson/RSS-N convention, full working and uncorrected
unit-sandwich covariance/normal95, all5,320 source predictions/532 unit scores
and12 printed author facts against R gee/dense matrices, including separate
positive/negative-correlation controls. Native retained state remains pooled OLS;
the composition retains pooled OLS rather than a GEE model; the separate native Gaussian exchangeable command uses different unbalanced moments. The original report omits p-values,
while the separate P4 report below supplies them. The separate [normalized
FE level-intercept pairs bootstrap](../../examples/mma21p1panel/fe_level_bootstrap.md)
now validates500 raw-copy R QR refits/266,000 exact draws, full coefficient
covariance/type7 intervals and original native FE predictions. Sample means and
normalization are refitted per draw; zero empirical variance is retained.
The distinct [classical normalized common-intercept workflow](../../examples/mma21p1panel/classical_intercept.md)
now validates full joint covariance/Student-t95 and `_cons` lincom/test with39
original full-dummy QR fields/all5,320 predictions,96 multi-slope control fields
and a160-row source-style control. It withholds unit-cluster common inference;
neither pairs bootstrap nor fixed-transform auxiliary OLS substitutes for it. The separate
[balanced RE-ML bootstrap composition](../../examples/mma21p1panel/random_effects_ml_bootstrap.md)
now validates500 per-draw component refits/266,000 exact draws, coefficient
covariance/type7 intervals and all5,320 original prediction rows against
independent R/Python. It retains boundary draws and original native state, not
historical Stata stream/duplicate-ID/all-interval parity or a general bootstrap
API. The distinct [component-refitting RE-GLS bootstrap](../../examples/mma21p1panel/random_effects_gls_refit_bootstrap.md)
now audits500 independent R/plm refits/266,000 exact draws, signed/truncated
components/theta, population-intercept/slope covariance/type7 intervals and
original predictions; existing fixed-theta resampling is unchanged. None of
these bootstrap slices or this inventory is whole-program/chapter/book closure.

The separate [Chapter21 manual-program inventory](../../examples/mma21p1panel/manual_inventory.md)
now maps29 analysis/preparation/reporting requirements and verifies the live
companion filenames against the publisher index. It distinguishes canonical
FE/ML from fixed transformed-OLS inference, B200/no preceding seed reset from
B500/reset10001, and the logged GLS-HC1 row stored under an ML label.
The [combined manual workflow](../../examples/mma21p1panel/manual_comparisons.md)
covers four comparison tables, the prepared data and both auxiliary tests.
[Four fixed-design matrices](../../examples/mma21p1panel/manual_bootstrap_matrices.md)
retain every paired draw.
[Residual](../../examples/mma21p1panel/residual_inventory.md) and [GLS](../../examples/mma21p1panel/gls_inventory.md)
program inventories now separately map source blocks and bounded validations;
complete comparisons and remaining blocks stay open.

These are starting points from the authors' [dataset index][data], not a complete
inventory or exact replication specifications. Page ranges are locators from that
index; inspect the book and accompanying program before naming a table, sample,
variable list or estimator variant. Source data must be checked for access,
provenance and redistribution terms before adding fixtures.

| ID | Book locator and data lead | Status | Next evidence / blocker |
| --- | --- | --- | --- |
| MMA-EXP-METHODS | §5.9.2–4 pp.159–163, Table5.7 and marginal effects; generated10000-row mma05data.asc / mma05p1mle.do–mma05p4margeffects.do | Partial — OLS, exponential MLE, unweighted and fixed-first-fit weighted NLS, the Gaussian likelihood companion and bounded exponential effects validated below; remaining table/method cases planned | Requires OLS/exponential MLE, unweighted NLS, WNLS/FGNLS, covariance/inference/diagnostics/prediction and marginal effects; generated illustration, not an empirical cohort. No whole-table/method-family claim from one column |
| MMA-TABLE57-COMBINED | §5.9/Table5.7 five model specifications on generated 10000-row mma05data.asc | Validated bounded combined composition | [Workflow](../../examples/mma05table57/README.md): ten working/robust named reports, fixed-first-fit WNLS/FGNLS, original-scale diagnostics and all source projections checked against independent R; explicit likelihood and transformed-response distinctions. No literal historical-output or whole-chapter claim |
| MMA-EXP-OLS-MLE | §5.9 pp.159–161/Table5.7 first two columns; mma05p1mle.do/.txt and generated mma05data.asc | Validated bounded source composition | [Workflow](../../examples/mma05p1mle/README.md): classical/HC1 OLS and model-based/score-sandwich exponential rate fits, separate density and offset-Poisson likelihoods, 10000 ordered source rows and 100000 exported numeric projections independently checked against R; exact printed four-decimal selected coefficients/SEs. No generic exponential estimator, clustered inference or whole table claim |
| MMA-EXP-EFFECTS | §5.9.4 pp.162–163; mma05p4margeffects.do and generated mma05data.asc | Validated bounded point-effect composition | [Workflow](../../examples/mma05p4margeffects/README.md): exponential density fit via event/exposure Poisson score/information, 10000 source rows, analytical and forward derivatives, one-unit difference and effect at mean x. Independent R profile likelihood validates sample, coefficients/covariance, four summaries and all 90000 exported numeric fields. Separate conditional-x model-based delta SE/normal95 intervals for the analytical derivative, one-unit difference and derivative at mean x match an independent R profile/central-gradient reference; historical numerical derivative differs and its cause remains unresolved. No robust/cluster uncertainty or general exponential estimator |
| MMA-NLS-GAUSSIAN | §5.9.2–3 pp.159–163, mma05p3nlsbyml.do/.txt and mma05data.asc | Validated Gaussian likelihood companion to the ordinary Table 5.7 NLS column | [Workflow and evidence](../../examples/mma05p2nls/gaussian.md) use all 10,000 generated pairs and the explicit exp(−a−b·x) mean. Profiled RSS/N variance, observed joint information or independent score sandwich with N/(N−1), mean z, symmetric scale interval, no zero-scale test. Independent R profile and analytic derivatives check both joint covariance matrices, likelihoods, named reports and 20,000 mean/residual values. 42 detailed and 22 compact author cells checked at display resolution. Six offline fits and four rejection controls. |
| MMA-NLS | §5.9.2–3 pp.159–163, Table5.7 unweighted NLS column; mma05p2nls.do/.txt and mma05data.asc | Validated — bounded unweighted NLS column, not whole table/method family | [Preimplementation contract](../../examples/mma05p2nls/README.md):µ=exp(-a-b*x),10000 original generated rows, explicit starts1/0, classical working and HC1 Gauss–Newton covariance/approximate t(N-P), current mean/residual prediction and original-source script/diagnostics/export installed; actual CLI passes120055 numerical/two stricter nonzero-tail gates,30000 exact exported source fields/20000 reference-source fields and9 author facts. JSON/text CSV byte-identical; ten original-artifact forgeries, injected prepare/audit write failures/no-clobber and four offline closed-form/preflight/IO cases pass. Independent R profile-amplitude/Brent root gives a1.887562297711205,b-.957468311298365; native pure API matches40044 source gates/9 compact author facts at fixed tolerances. Six frozen fitted controls/both covariances, four failures and522 analytic derivative/value rows precede kernel;244 distinct affected-stats passes/one pre-existing ignored via SHA-verified standard-harness fallback (broad nextest discovery stalled; NOT nextest success). Strict base-R nls stalled despite analytic derivatives; failed iterate is NOT oracle, no tolerance widening. Initial observed Hessian is indefinite, so existing concave optimizer cannot be reused unchanged. Compact author coefficient/SE gates selected; other method work remains required. High-risk independent plan review completed; accepted P2s preserve legacy nonlinear wire payload via additive owned tag and freeze stationary local-maximum rejection before kernel. Nine runtime/three reporting/nine Domain wire/one CLI discovery cases and scoped Clippy pass; kernel P1 curvature-erasure repair independently cleared. Independent kernel/P1 follow-up/integration-source reviews clear this bounded slice;1645 distinct current local unit/integration passes/two pre-existing ignored across282 Cargo-inventoried artifacts via SHA-identical fresh-copy standard-harness fallback plus targeted updated contracts (not full nextest success), workspace all-target Clippy/fmt/diff pass. CI disabled; doctests/other platforms/release unclaimed; remaining table/method cases required |
| MMA-NLS-MODELVAR | §5.9.2–3 auxiliary NLS model-variance calculation; mma05p2nls.do and generated mma05data.asc | Validated bounded source composition | [Workflow](../../examples/mma05p2nls/model_variance.md): plug-in Var(y|x)=fitted mean² sandwich, no HC correction, full B/M/covariance and SEs; independent R and all 10000 source/fit projections checked. Historical eight-decimal SEs differ; agreement at four decimals only. Not general robust/weighted/cluster covariance or whole-table evidence |
| MMA-NLS-WEIGHTED | §5.9.2–3 pp159–163, Table5.7 WNLS/FGNLS columns; same generated mma05data.asc / mma05p2nls.do/.txt | Validated — bounded fixed-first-fit source composition | [Workflow](../../examples/mma05p2nls/weighted.md): fixed weights 1/mu0 and 1/mu0², native transformed responses, working/HC1 covariance and approximate-t inference, separate scaled/original-level diagnostics. Original source passes 340111 numerical gates at unchanged tolerances, with exact source rows, text/JSON CSV equality, forgery and publication controls; closed-form and rescaling checks. No general weights API, iterative FGNLS, exponential ML, known-variance covariance or marginal effects; supplemental historical WNLS log-density precision parity not established |
| MMA-WLS | §4.5.3 pp.84–85, Table 4.3, `mma04p1wls.asc` | Validated for the saved 100-row sample | [Six named columns plus transformed regression](../../examples/mma04linear/README.md#table-43) with independent R working/HC1 covariance, t(98), fitted means and all 36 printed cells. Zero x fails. The saved signed-x mean differs from the generation command. The authors correct the GLS intercept HC1 SE to 0.008. |
| MMA-IV-PROBIT | §4.8.8 pp.102–103, `mma04p3iv.asc` thresholded at y > 0 | Validated exactly identified Gaussian IV probit extension | [Binary exercise](../../examples/mma04linear/iv_probit.md) retains all 10,000 observations and 7,437 events. Independent R structural optimization checks ordinary probit, two joint fits, covariance, Wald tests, 200,000 projections and 1,448 SVG coordinates. Separate synthetic checks cover clusters, negative instrument coefficients, no intercept and failed identification. This is an extension of the linear simulation with no printed binary result. Multiple instruments, discrete endogenous treatment and weak-instrument-robust inference remain open. |
| MMA-IV-SIM | §4.8.8 pp.102–103, Table 4.4, `mma04p3iv.asc` | Validated for the saved 10000-row sample | [Four named columns and auxiliary regressions](../../examples/mma04linear/README.md#table-44) with R moment inversion, full covariance, t(9998), structural and first-stage predictions, 24 printed cells, 15 moment pairs and ten SVG panels. Missing z fails. The manual xhat regression has different residuals. The [two-step GMM extension](../../examples/mma04linear/gmm.md) compares the named pilot and GMM estimates with z and z³ on the same sample. No RNG or original matrix-layout claim. |
| MMA-IV | pp. 110–112, schooling/weak instruments; `DATA66.dat` + dictionary | In progress — [Table 4.5 and author diagnostics](../../examples/mma04p4ivweak/table_4_5.md) and `grade76` weak-IV-robust scalar projection validated | Coefficients, classical/HC1 SEs, N, conventional first-stage F and Shea partial R² match the author output. The DATA66 `grade76` AR projection leaves `exp76` and `expsq76` unrestricted and matches independent R profiling on the retained sample; see the detailed evidence below. [First-stage extension](../../examples/mma04p4ivweak/first_stage.md) identifies singular disturbances and validates the two-equation reparameterization. [Homoskedastic subset AR](../../examples/mma04p4ivweak/ar_subset.md) adds selected joint tests and single-target inversion. Poskitt–Skeels, broader robust projection, robust subset tests and conditional critical values remain open. Separate scalar and joint robust AR method evidence is also recorded below |
| MMA-IV-NL2SLS | §6.5.4 pp.198–199, Table 6.4, `mma06p1nl2sls.lim/.asc/.out` and `mma06p2twostage.do/.txt` | Validated the through-origin squared-regressor illustration | The [workflow](../../examples/mma06p1nl2sls/README.md) preserves all 200 original rows and compares OLS, structurally evaluated IV and both generated-regressor calculations. The R and historical audits distinguish covariance, fitted values and R² conventions. |
| MMA-QREG | §4.6.4 pp. 88–90, Vietnam living standards; author `mma04p2qreg.do`, original `qreg0902.asc` and `qreg0902.dta` | Partial: native .1/.5/.9 conditional quantiles with IID-location inference and prediction, plus [seven-quantile HC0 and CR0 comparisons](../../examples/mma04p2qreg/sandwich.md) on the Chapter 24 file, [within-quantile restrictions and profile limits](../../examples/mma04p2qreg/inference.md), joint IID and whole-cluster pairs-bootstrap covariance/marginal percentile intervals and [retained cross-quantile slope and profile tests](../../examples/mma04p2qreg/joint.md), native Figure4.1 pointwise slope-band SVG and [finite-grid simultaneous extension](../../examples/mma04p2qreg/bands.md) | Original 5,999 rows / 5,006 finite cases; R quantreg validation, source identity and prediction audit in [workflow](../../examples/mma04p2qreg/README.md). Figure4.1 independently checks all19 slope estimates, B−1 SEs, fixed-1.96 endpoints, same-sample OLS slope, sample counts and SVG geometry. Figure4.2 SVG validates all observed/line coordinates and geometry. [Original DTA replay](../../examples/mma04p2qreg/original_dta.md) checks 7,600 paired coefficients and both figures. Three historical joint coefficients, SEs and the slope test differ. [Joint bootstrap method](../../examples/mma04p2qreg/bootstrap.md) documents the .25/.75 author slope comparison; synthetic clustered-method evidence is separate; the original plotted bands and marginal percentile intervals are pointwise |
| MMA-NONPARAM | pp. 295–297, 300, PSID; `psidf3050.dat` / `mma09p1np.do` | Partial — density and native LOWESS source adaptation validated separately | [Pointwise sensitivity](../../examples/lowess-ties/README.md) quantifies the Figure 9.3 tie ambiguity at three spans. The additional rank-window and kernel regressions have independent numerical evidence under the documented source-row convention. The synthetic Figures 9.5–9.7 workflow uses a separate source |
| MMA-PSID-LOCAL | Chapter 9 PSID, `mma09p1np.do` additional regression (6), `psidf3050.dat` | Validated [fixed Epanechnikov means and local linear extension](../../examples/mma09p1np/local.md) | The same 177 women support a bandwidth of three and 100 grid points. R weighted QR checks 377 local counts, 708 observed-row fields, 900 grid fields and 1,400 SVG coordinates. SQL independently checks 100 local means. A saturated line has no SE. No historical plug-in inference, smoothing-bias correction, automatic bandwidth or tie-order claim. |
| MMA-PSID-SPLINE | §9.4.3, p. 297, PSID schooling and wage cohort, `psidf3050.dat` | Validated [fixed-knot method extension](../../examples/mma09p1np/spline.md) | Same 177 women. Five fixed knots, HC1 and three joint restrictions, with and without an additive marital indicator. R natural splines check both fits, 61 covariance cells, tests, 2,124 projections and a 141-point grid. Exact powers check 1,272 basis entries. The script rejects unknown codes. No automatic knot selection, simultaneous coverage or historical LOWESS tie claim. |
| MMA-PSID-LINEAR | §9.4.3 PSID schooling and log-wage cohort, `psidf3050.dat` | Validated [linear reference and pointwise limits](../../examples/mma09p1np/linear.md), a method extension | All 177 rows. Classical, HC1, 170 interview clusters and an interacted HC1 regression. R checks 1,239 aligned inputs, 40 coefficient and inference fields, 28 covariance cells, interaction F and p, 3,540 projections, 182 profile fields and 168 SVG coordinates. This does not resolve the historical rank-window order. |
| MMA-NONPARAM-HISTOGRAM | §9.2.1, Figure 9.1, original `psidf3050.dat` / `mma09p1np.do` | Validated native 20-bin density histogram | The [workflow](../../examples/mma09p1np/histogram.md) uses all 177 selected log wages. R validates all bin edges, counts, densities and unit area. The audit checks the actual SVG bar geometry. |
| MMA-NONPARAM-KDE | §9.2.1 pp.295–297, Figure9.2; original psidf3050.dat / mma09p1np.do | Validated bounded native composition — conventional Epanechnikov bandwidth sensitivity | [Workflow/evidence](../../examples/mma09p1np/README.md):4856 raw records→177 positive-earner age36/nonmissing-education rows; h/2,h,2h from exact declared sample-SD/type7 plugin rule/common512-point full-support grid/CSV/SVG.4870 direct-R cells/all1536 ordinates and actual vertices/512 grid marks/48560 exact original source fields/103 author summary/plugin facts; JSON/text CSV/SVG byte-identical. Double h.5453854422894842 versus historical generated-float h.5453854164300618/printed.54538542 is independently audited, not tolerance widening. Four new actual-script/conversion controls plus24 adjacent SQL/scatter/workflow regressions pass; independent source/statistical review found no issues. No general KDE/line command, uncertainty/other kernels/LOWESS/histogram, whole-Chapter9 or platform claim |
| MMA-KERNEL-SHAPES | §9.3.3 p.300 supplement, `mma09p3kernels.do/.asc` | Validated bounded curve plots | [Three graphs](../../examples/mma-curves/README.md#kernel-functions) on 251 distances. All 3263 cells checked against base R and the single-precision output convention. Strict support, negative lobes and invalid spacing tested. Separate from PSID density estimation. |
| MMA-NONPARAM-KERNELS | §9.3.4, Figure 9.4, original `psidf3050.dat` / `mma09p1np.do` | Validated bounded four-kernel comparison | The [workflow](../../examples/mma09p1np/kernels.md) preserves the 177 selected log wages and four bandwidth rules. Independent R validates all 2,048 density values on the explicit common grid and the audit checks archived widths and SVG series. |
| MMA-NONPARAM-LOWESS | §9.4.3 p297, Figure9.3 source-data adaptation; psidf3050.dat / mma09p1np.do | Validated source-data adaptation and [pointwise order sensitivity](../../examples/lowess-ties/README.md). Across 81, 49 and 324 distinct WMF endpoints the stable fits miss 4, 14 and 145. All lie in the pointwise envelope. A simultaneous historical order is unverified. | [Bounded contract](../../examples/mma09p1np/lowess.md):177 source rows/spans.8/.4/.1, stable numeric-X/input-order rank windows, nonrobust tricube local linear fits and coincident-X local means, original-position atomic columns/NULLs/reporting/CSV/SVG implemented. Original177-row standalone source-script probe matches2832 exported R cells/all531 independent per-window QR fits (max6.67e-15), k70/35/8 and0/0/63 coincident windows,531 actual SVG vertices/177 raw marks and14 within-X diagnostic rows/70 cells; JSON/text CSV/SVG bytes identical.30 distinct focused tests; independent check_lowess.py validates all48560 exact original/R fields, three author spans, per-window normal equations versus native centred moments/R QR and actual SVG geometry in both modes. Numeric-only shared-wrong native/R fits/cohort/window/fallback and actual path/mark/domain forgeries are rejected; source guards/no-clobber/constant Y/X controls pass. Shared preparation leaves all original KDE CSV/SVG bytes/source audits unchanged. Final local scope1618 distinct passes/two pre-existing ignored across279 current artifacts, hash-verified fresh-copy standard harness after diagnosed _dyld_start discovery stall (not a nextest pass); all-target Clippy/format checks and two independent reviews, each P2 corrected (window-local response scale, complete SVG path connectivity). Reviewers inspected evidence, not fresh executions. Exact public admission-message expectation replays pass. Existing parser default2/3 retained; source spans explicit. Python/R nearest-neighbour/robust defaults differ (MIG-0023); historical Stata tied-curve ordering is not established and must not be counted as verified literal figure parity. No uncertainty/out-of-sample model or whole-Chapter9 claim |
| MMA-NONPARAM-REGRESSION | §§9.4.2–3 and 9.5.5, Figures 9.5–9.7, `mma09p2npmore.do/.asc/.txt` | Validated bounded generated-data workflow | The [TabDat script](../../examples/mma09p2npmore/README.md) uses the original 100 rows and reproduces both centered running means, the rectangular kernel, linear and cubic OLS, LOWESS and 99 backward slopes per curve. Independent R and archived summaries validate the curves under the archived data precision. |
| MMA-NONPARAM-PSID-NEIGHBORHOODS | Additional regressions (5) and (6), `psidf3050.dat` / `mma09p1np.do` | Validated deterministic source-data adaptation | The [workflow](../../examples/mma09p1np/neighborhoods.md) retains 177 observations with 125 full windows, two LOWESS spans and 100 Epanechnikov local predictions. R validates every numeric output. Historical centered and full-window summary means differ and exact historical tie mapping remains unresolved. |
| MMA-TEST-POISSON | §7.4 pp.241–243, Table 7.1, `mma07p1mltests.do/.asc/.txt` | Validated four bounded Poisson likelihood-test cases | The [workflow](../../examples/mma07p1mltests/README.md) preserves the 200 original observations and reports model-based Wald, LR, direct information score and auxiliary-regression score tests. R checks the four fits, covariance, restricted means and scores, and all test reports. All 32 historical test displays agree at their reported precision. |
| MMA-TEST-WALD-POWER | §7.6.3 pp.248–249, Figure 7.1 companion program, `mma07p2power.do/.txt` | Validated one-degree-of-freedom asymptotic Wald power curves | The [workflow](../../examples/mma07p2power/README.md) generates 201 values at each of three sizes and a native SVG. R independently evaluates the noncentral chi-square tails and the audit checks the historical checkpoints and chart coordinates. |
| MMA-TEST-PROBIT-MC | §7.7.1–7.7.5 pp.250–254, Table 7.2 and Figure 7.2, `mma07p3montecarlo.do/.txt` | Validated bounded size and power simulation | The [workflow](../../examples/mma07p3montecarlo/README.md) runs both 10,000-attempt principal stages and records the strict stage up to failure. It publishes the sample, fits, rejection denominators and null density. Estimable-fit rates and the historical Stata missing-as-rejection rule are reported explicitly. |
| MMA-TEST-PROBIT-BOOT | §7.8 pp.254–256, `mma07p4boot.do/.asc/.txt` | Validated bounded probit pairs bootstrap with BCa and studentization | The [workflow](../../examples/mma07p4boot/README.md) preserves the 40 original rows, reports 999 pairs refits and 40 delete-one fits, and computes the normal, percentile, BC and BCa intervals plus both bootstrap slope tests. R verifies all fits and inference. |
| MMA-TEST-POISSON-MOMENTS | §8.2.6 pp.269–271, Table 8.1, `mma08p1cmtests.do/.asc/.txt` | Validated five bounded conditional moment tests | The [workflow](../../examples/mma08p1cmtests/README.md) preserves the 200 original rows and reports each of the five auxiliary tests with and without estimated scores. R checks the likelihood, fitted moments, test statistics and grouped counts. The historical Pearson arithmetic is recorded separately. |
| MMA-TEST-POISSON-VUONG | §8.5.3 pp.283–284, Table 8.2, `mma08p2nonnested.do/.asc/.txt` | Validated bounded overlapping Poisson comparison | The [workflow](../../examples/mma08p2nonnested/README.md) fits both models to the same 100 rows, compares criteria and row likelihoods, and audits both Vuong and historical simulation weights. The normal second stage is gated by the variance test. |
| MMA-DIAG-POISSON | §8.7.3 pp.290–291, Table 8.3, `mma08p3diagnostics.do/.asc/.txt` | Validated both bounded Poisson diagnostics specifications | The [workflow](../../examples/mma08p3diagnostics/README.md) fits linear and quadratic log means to all 100 original observations. R checks six fit measures, all 200 fitted rows, three residuals and their summaries and correlations. The audit also checks the historical quadratic output and retains both regression-error conventions. |
| MMA-OPT-SCORING | §10.2.4 pp.338–339, Table 10.1 companion program, `mma10p1gradient.do/.txt` | Validated six-round scalar scoring illustration | The [TabDat script](../../examples/mma10p1gradient/README.md) reports the full numerical trace and final difference from the closed-form maximizer. An 80-digit reference and the printed source audit all six rounds. |
| MMA-BOOT-EXP | §11.3 pp.366–368, Table 11.1 and Figure 11.1 companion program, `mma11p1boot.do/.asc/.txt` | Validated bounded studentized exponential pairs bootstrap | [Workflow](../../examples/mma11p1boot/README.md) preserves all 50 published rows, refits 999 times with model-based errors, and reports the z distribution, inverted bootstrap-t and author plus-sign intervals, and pivot density. R checks the fit, replicates, and summaries. Historical Stata output uses a separate RNG. |
| MMA-SIM-INTEGRATION | §12.3.3 pp.391–392, Table 12.1 companion program, `mma12p1integration.do` | Validated midpoint and seeded Monte Carlo integration | [Workflow](../../examples/mma12p1integration/README.md) computes both standard-normal expectations at three midpoint resolutions and nine draw counts. R checks the truncated and full-line integrals and summaries from independently regenerated draws, including the repeated 1,000-draw checkpoint. Historical Monte Carlo values use a separate stream. |
| MMA-SIM-LOCATION | §12.4.5 pp.397–398 and §12.5.5 pp.402–404, Tables 12.2–12.3 companion program, `mma12p2mslmsm.do/.asc/.txt` | Validated bounded simulated likelihood and moments | [Workflow](../../examples/mma12p2mslmsm/README.md) preserves all 100 published rows and reports fixed-draw likelihood, observed information and row diagnostics, plus both MSM standard-error conventions. R checks the native draws and fits at the default and an unequal simulation count. The historical Stata stream is recorded separately. |
| MMA-SIM-HALTON | §12.7.4 pp. 409–411, Figure 12.1, no figure file in the companion index | Validated [two-dimensional normal draws](../../examples/mma12p3draws/halton.md) | Digit reversal at indices 20–119 matches all 100 candidate centers on the printed Halton panel. Index 21 tests the alternative skip. The other panels use a specified Park–Miller stream. SciPy checks all 1,600 pairs across four configurations, centered discrepancy, moments and SVG coordinates. The historical pseudorandom stream remains unknown. |
| MMA-SIM-DRAWS | §12.8.2 pp.412–415, Figures 12.2 and 12.3 companion program, `mma12p3draws.do/.txt` | Validated inverse-transform and accept-reject diagrams | The [TabDat script](../../examples/mma12p3draws/README.md) exports the source grids, exact exponential quantile for the supplied uniform value, normal target and displayed envelope, and two SVGs. Independent R checks the tabulated functions and plotted vertices. |
| MMA-BAYES-NORMAL | §13.2.2 p.424, Figure 13.1, `mma13p1bayesthm.do`; generated evaluation grid | Validated bounded normal conjugate update | [Workflow](../../examples/mma13p1bayesthm/README.md) computes the known-variance normal likelihood with a normal prior. It checks posterior mean 8 and variance 1.2, all 450 density values and the three SVG curves. |
| SUPPLEMENT-3SLS | Chapters 5–6 systems methods, [Stata reg3 examples 1 and 3](https://www.stata.com/manuals/rreg3.pdf) | External [Klein comparison](../../examples/klein-reg3/README.md) | Two equations on 22 years, three on 21, with common instruments. `reg3` matches 144 printed fields for the two one-step systems. Independent R projections and dense GLS check 738 estimation and inference fields plus 880 scores including `ireg3`. The latter takes 49 updates under a tighter criterion than the manual. Duplicate instruments fail. Conventional F diagnostics reveal limited relevance for profits in the investment equation. Serial correlation, robust system and weak-IV-robust inference remain open. No MMA table comparison is claimed. |
| MMA-SUR-GLS | §13.6 pp.452–454, first generated Table 13.3 design, with [Stata example 2](https://www.stata.com/manuals/rsureg.pdf#page=6) as an external check | Validated [frequentist method extension](../../examples/mma13p2bayesgibbs/sureg/README.md) | `sureg` fits two equations on 1,000 common pairs or 74 cars. Initial OLS residual covariance divided by N, one-step GLS, full joint normal covariance, independent-row inference, slope contrasts, Wald and residual independence tests. Independent R stacked GLS checks 10,917 fields including 10,740 current-row predictions. All 53 Stata printed values agree at displayed precision. A third equation checks shared regressors and missingness. Proportional residuals fail and clear stale fits. [Iterated SUR](../../examples/mma13p2bayesgibbs/sureg/iterated.md) on the same two samples takes 4 and 19 updates. R equation-block score calculations check the joint information, final covariance, profile and 10,740 predictions, with maximum scaled error below 1.1×10⁻¹¹. A seven-row example fails the 100-update convergence limit. The companion table itself is Bayesian. For endogenous regressors see SUPPLEMENT-3SLS. |
| MMA-BAYES-SUR | §13.6 pp.452–454, first Table 13.3 companion column, `mma13p2bayesgibbs.sas` | Validated bounded SUR Gibbs workflow | [Workflow](../../examples/mma13p2bayesgibbs/README.md) generates 1,000 complete pairs and reports 50,000 draws after 5,000 burn-in sweeps, posterior summaries and autocorrelations. The independent R replay checks the native streams and Gibbs conditionals. The [12-setting sensitivity comparison](../../examples/mma13p2bayesgibbs/sensitivity.md) crosses both sample sizes, three prior variances and both chain lengths. All 6,300,000 parameter fields, 168 summaries and 1,680 autocorrelations match independent raw-row replay. Historical SAS output uses separate streams. Exact printed seeds, other specifications and broader Bayesian models remain open. |
| MMA-BAYES-JOINT | §13.6 pp.452–454, Table 13.3 first generated design and a four-chain extension | Validated [`bayes: sureg` in the CLI](../../examples/mma13p2bayesgibbs/joint/README.md) | 1,000 complete pairs, original-unit normals with coefficient variance 10 and independent Wishart(5,I) precision. The 50,000-draw replay compares two slopes and simulates 1,000,000 responses on ten specified rows. Four chains give 56,000 plotted trace values and 6,000 fitted mean and limit fields. Independent raw-row R, NumPy covariance factors and 72 ArviZ diagnostics. Central folded ranks shift covariance R-hat by 0.000002 between implementations. Invalid priors clear inference. Prediction and plot failures preserve it. Historical SAS and printed seeds differ. Broader systems and priors remain open. |
| MMA-BAYES-SEPARATE | §13.6 pp.452–454, both equations on the same 1,000 generated rows | Validated [single-equation method extension](../../examples/mma13p2bayesgibbs/separate.md) | `bayes: regress` uses independent Gaussian fits, centered coefficient priors and a half-t noise scale. Quadrature checks six parameter means, SDs, credible limits, two first-row predictive intervals and 2,000 response means and SDs. A separate synthetic audit covers custom and bounded priors, full covariance, chain diagnostics and seeded replay. A [graphical replay](../../examples/mma13p2bayesgibbs/diagnostics.md) checks trace coordinates for 24,000 retained values, 90 pooled density bars and 372 autocorrelations for the first equation. Perfect fits, conflicting output names and occupied figure destinations fail. The two fits do not estimate cross-equation dependence. |
| MMA-BINARY-BAYES | §14.2, pp. 464–466, Table 14.2 design and Figure 14.1 sample | Validated [Bayesian logit extension](../../examples/mma14p1binary/bayes.md) | On 630 ordered charter or pier choices, `bayes: logit` and `estat bayes` give coordinate-slice posterior estimates and diagnostics. Independent R integration checks both coefficients, 630 fitted probabilities, 1,260 pointwise endpoints and simulated choice frequencies. All four SVG series and 2,520 coordinates checked. Exact nonbinary outcomes fail on complete rows. This is an extension of the published classical comparison. |
| MMA-BINARY | §14.2, pp. 464–466, Tables 14.1–14.2/Figure 14.1; `mma14p1binary.do` / `Nldata.asc` | Validated native published-analysis contract — composed source/cohort/fitted summaries, native tables and SVG; separate binary AME extension | [Generated log price ratios](../../examples/mma14p1binary/README.md#individual-binary-fit-and-ame-recipes) retain all 630 rows and the previous prediction CSV. Exact output conventions below. Stata storage, RNG, formatting, fit restoration and broader binary methods remain separate. |
| MMA-ME-LOGIT | §26.5 p.919, Table 26.1, January 2007 `mma26p1melogit.do`; generated data | Validated corrected companion experiment | [Logit attenuation workflow](../../examples/mma26p1melogit/README.md) fits 6,000 models over six noise-to-signal ratios, compares each fit against an independent Xoshiro replay and R GLM, and reports paired Monte Carlo uncertainty. The author log uses a separate Stata stream. The likelihood correction uses the same first replication. Further nonlinear illustrations remain open. |
| MMA-ME-POWER | §26.5 pp. 919–920, Table 26.2, no linked companion program | Validated [power-model simulation](../../examples/mma26p1melogit/power.md) with explicitly chosen response noise, signal scaling and stream | Run all six heading ratios and ten text ratios, change the source of variation and check paired MCSEs. R checks 100,000 keyed rows, 5,400 measured and paired log regressions, first-fit inference and 48 chart vertices. Nonpositive measurements stop the whole sample. The six printed estimates and the original input assumptions remain unresolved. |
| MMA-ME-CORRECTION | §26.5 p. 919, `mma26p1melogit.do` design, first native replication with known uniform and Gaussian laws | Validated conditional likelihood extension | [Comparison and independent replay](../../examples/mma26p1melogit/correction.md) check all six noise levels, robust inference at ratio one, 147 fit fields, both infinite-slope directions, 28,000 probability/SE/interval entries and 8,000 SVG coordinates. Failure cases include a steepening threshold without a usable finite solution. No historical corrected fit or unknown-error estimation is claimed. |
| MMA-MISSING-EFFICIENCY | Table 27.1 and equation 27.19, p. 935 | Validated [efficiency grid and 95% threshold](../../examples/mma27p1milinear/efficiency.md) | Exact integer arithmetic explains all nine displayed values by truncation. Three differ under rounding. A 6,464-case test checks the calculation, rendering and threshold. The supplied percentages are illustrative. Actual pooling estimates parameter-specific missing information. |
| MMA-MISSING-REPLAY | Tables 27.2–27.6, pp. 936–939, the two Stata generators | Validated [companion complete, listwise and mean-filled regressions](../../examples/mma27p1milinear/replay.md) | The two seeds restore all 24,000 public tokens and missing indicators. Python checks 72,000 design fields. R checks 24 models, every sample and 21,522 predictions. A separate historical calculation matches 432 coefficient and inference fields and 54 iteration likelihoods. The book used different seeds. The [Table 27.4 correction](https://cameron.econ.ucdavis.edu/mmabook/mmacorrections.html) specifies 25% missing as in the executable. |
| MMA-MISSING-SPACING | Tables 27.2–27.6 columns 4–7, pp. 936–939, `mma27p2milinear.sas` and `mma27p4milogit.sas` | Validated [four native spacings](../../examples/mma27p1milinear/spacing.md) for all eight companion cases | R checks 320,000 completed rows and 320 OLS or logit fits with covariance and D1. The four schedules share 8 saves per case. All 42 case-1 listing summaries admit the printed rounding bounds. The public programs and book use different simulation seeds. SAS uses a different chain initialization and stream. |
| MMA-MISSING-LINEAR | §27.8.1 pp.936–937, `mma27p1milinear.do` and `mma27linear1.asc`–`4.asc`; generated data | Partial — all four complete-case/single-fill baselines and native joint-normal MI workflows validated | [Baseline](../../examples/mma27p1milinear/README.md): 812/564/812/564 complete cases. [Four source cases](../../examples/mma27p1milinear/imputation_cases.md): 40,000 completed rows, 40 OLS fits, scalar pooling, [full covariance and two-slope D1](../../examples/mma27p1milinear/joint_inference.md). [Gaussian-chain diagnostics](../../examples/mma27p1milinear/chain_diagnostics.md) report split R-hat and ESS. [Full companion predictors](../../examples/mma27p1milinear/replay.md) recovered. [Spacings from 10 to 10,000](../../examples/mma27p1milinear/spacing.md) checked. Original book streams and general joint inference remain open. |
| MMA-MISSING-LOGIT | §27.8.2 pp.937–939, Tables 27.5–27.6 columns 1–7, `mma27logit1.asc`–`4.asc`, `mma27p3milogit.do` and `mma27p4milogit.sas` | Partial — all four complete-case/mean-fill baselines and joint-normal MI/logit workflows validated | [Baselines](../../examples/mma27p3milogit/baseline.md) check 813/572/813/572 complete rows, all 4,000 source keys and eight fits against R and the author log. [Four MI source cases](../../examples/mma27p1milinear/imputation_cases.md) check 40,000 keyed completed rows, 40 logit fits and pooling. [Gaussian-chain diagnostics](../../examples/mma27p1milinear/chain_diagnostics.md) cover means, scales and correlations. [Full companion predictors](../../examples/mma27p1milinear/replay.md) recovered. [Spacings from 10 to 10,000](../../examples/mma27p1milinear/spacing.md) checked. Broader joint tests and published SAS output parity remain open. |
| MMA-MAXSCORE | §14.7.5, p. 486; `mma14p2maxscore.lim` / `mma14p1binary.asc` | Validated bounded native one-predictor point/classification workflow | [Source-pinned workflow and independent Base R audit](../../examples/mma14p1binary/README.md): exact 630-row pier/charter cohort, both slope directions and constant candidates, every tied optimum, unit-norm representative, 536 correct classifications and all 630 current-row classes; no covariance or formal inference. General multivariable maximum score, defensible inference and remaining Chapter 14 analyses stay open |
| MMA-CHOICE-LIMDEP | §15.2.2 pp. 491–495, mma15p3mnl.lim/.out and Nldata.asc | Validated unrestricted-share LR, at-means derivatives and classification. Eight historical effect SE discrepancies retained | [Script and audit](../../examples/mma15p1mnl/limdep.md) check 1,182 people, beach base 0, income/1000, two intercept encodings, all 36 covariance cells per fit, numerical gradients, 4,728 probabilities and all 25 classification cells. The auxiliary explicit-constant LR has a different null. Binary OLS starts and four Newton updates reproduce the printed point estimates. Reversing one product-rule term reproduces the historical SEs and violates derivative adding up. The native result agrees with R/nnet and central differences. Invalid selected prices, coding, sample loss and existing files fail offline checks. |
| MMA-CHOICE-LIMITS | §15.2.1–3, Table 15.2, `Nldata.asc` | Validated method extension for conditional-on-design probability and MNL index inference | [Script, source and audit](../../examples/mma15p1mnl/probability_limits.md) verify all 1,182 decisions, 4,728 alternative rows, three principal fits, an equivalent encoding and a charter price scenario. R survival exact conditional likelihood and complex-step gradients agree on 113,650 numbers. Incomplete sets and target collisions fail atomically. Uncertainty for average changes and simultaneous regions remains open. |
| MMA-CHOICE-SUBSTITUTION | Table 15.3, p. 493, `Nldata.asc` | Validated [price and catch units, local effects and finite changes](../../examples/mma15p1mnl/substitution.md) | 1,182 decisions, 192 derivative and inference fields, 80,376 probabilities, both covariance axes and all 32 forward rates and full changes checked against R and odds updates. The printed private-boat response to beach price is 0.080. The common slope implies 0.085 in both directions. The other 31 derivatives match at three decimals. |
| MMA-CHOICE | §15.2.1–3 pp. 491–495, fishing modes; `Nldata.asc` / `mma15p1mnl.do`; later `mma15p4gev.asc` | Partial — Table 15.1 summaries, principal Table 15.2 MNL/CL/combined fits, analytic MNL AMEs and at-means effects, and conditional price/catch derivatives with delta inference | [Table 15.1 source audit](../../examples/mma15p1mnl/data_summary.md) verifies 325 statistics. [Observed and modal bar charts](../../examples/mma15p1mnl/bar.md) check 1,182 classifications against printed LIMDEP coefficients, plus six ordered bars, counts, shares and widths. Only charter and private boat win any predictions. Existing output paths fail safely. [Original choice workflows](../../examples/mma15p1mnl/README.md) verify 107/61/218 baseline R quantities, exact design and predictions, 32 own/cross conditional derivatives, and four at-means effects. The [income perturbation](../../examples/mma15p1mnl/income_forward.md) verifies 4,728 binary32 differences and the 312-row beach/pier refit, with two printed pier-summary discrepancies. The [IIA audit](../../examples/mma15p1mnl/iia.md) verifies two defined Hausman–McFadden tests and two indefinite covariance differences against R. Remaining illustrations are required. |
| MMA-NESTED | §15.6.3 p511; `Nldata.asc` / `mma15p2gev.do` sections2A–C | Partial — earlier non-normalized two-nest likelihood, joint observed inference, identified λ=1 restriction and current point contrasts | [Source-bound native workflow/audit](../../examples/mma15p1mnl/README.md#non-normalized-nested-choice):149 R quantities including52 covariance entries/23,640 probabilities; preferred RUM normalization remains required; historical stationary-point discrepancy explicit |
| MMA-MILLS | §16.3.4 p.540, equation 16.22, corrected Figure 16.2, `mma16p2mills.do/.txt` | Validated corrected curve | [Inverse Mills ratio](../../examples/mma-curves/README.md#inverse-mills-ratio) uses φ(c)/Φ(c). All 100 descending cutoffs, three curves and 16 printed summary cells checked. A zero lower-tail denominator fails. The program overview and figure block disagree on numbering. |
| MMA-CONDITIONAL-MEANS | §16.2.1 pp. 530–531, Figure 16.1 | Validated [seeded native simulation and SVG](../../examples/mma16p1tobit/figure.md) | All 200 latent outcomes, 600 curve vertices, 1,200 ASCII fields and 95 summary entries checked. Source render styling remains distinct |
| MMA-TOBIT | §16.2.1 pp.530–531, author `mma16p1tobit.do` §2A/`mma16p1tobit.asc` | Partial — validated native classic lower-censored Gaussian MLE on the author's exported200-row generated data | Exact70 censored/130 uncensored; native source script/full observed inference/600 predictions/continuous effects validated against48 R gates, with current workspace regression evidence and independent source/evidence review. Estimation is the author's program extension, not a published coefficient table; Figure 16.1, CLAD, truncation and selection have separate evidence |
| MMA-CENSORED-REPORTS | §16.2.1, author `mma16p1tobit.do` §§2A–2B | Validated [four original comparison tables](../../examples/mma16p1tobit/comparisons.md) and 200-row predictions on the simulated data. All 81 compact numbers and four blanks agree. Detailed historical inference differs |
| MMA-CLAD | §16.9.3 p. 565, author `mma16p1tobit.do` §3 | Validated [local one-predictor fits](../../examples/mma16p1tobit/clad.md) under two boundary rules, original simulation, 100 paired resamples each and a lower-loss witness. Only the strict sensitivity reproduces the historical final N, pseudo R² and stored points. All 16 historical resampling fields differ |
| MMA-TRUNC | §16.2.1 pp.530–531, author `mma16p1tobit.do` §2A commented intended truncated MLE | Validated native extension — lower-truncated Gaussian likelihood on original130 positive observations | Author did NOT execute a correct truncated MLE and explicitly warned that censoring Tobit on ytrunc gives truncated OLS. No historical coefficient/table parity claim. Independent truncreg/base-R reference, native inference/effects/current prediction, state/failure controls, source reviews and local workspace gates pass; fixed lower IID scope only |
| MMA-SELECT | §16.2.1 pp.530–531, author `mma16p1tobit.do` §2A Heckman comparison | Validated bounded corrected two-step native workflow/source audit on original200/130 selection/outcome rows |58 original R gates/1000 native predictions plus98 synthetic quantities/3600 predictions and49 closed-form actual-script gates/120 predictions; separate covariance blocks/no exclusion restriction; owned state/atomic five-mode prediction, failure controls, reverse checks and independent source reviews; distinct from RAND below |
| MMA-RAND-RESIDUALS | §16.6, `mma16p3selection.do` preparation and §1 | [Year-2 summaries, variance and normality tests](../../examples/mma16p3selection/residuals.md). Matched all 157 selected numbers. Two historical joint statistics are unavailable. Six variance and six marginal checks against R |
| MMA-RAND-DESIGN | §16.6, `mma16p3selection.do` §§2C and 2D | [Condition indices, auxiliary regressions and manual second stages](../../examples/mma16p3selection/diagnostics.md) on the full and positive-spender designs. All four printed indices and 398 other direct fields agree. Nine R interval endpoints differ |
| MMA-RAND-LEVELS | §16.6, `mma16p3selection.do` §§2A, 2B and 4 | Validated [joint ML and two-step lognormal moments](../../examples/mma16p3selection/levels.md) on 5,574 year-2 records. Independent R integration checks 22,296 predictions. Historical approximation agrees on 269 of 276 printed values. Seven differences involve four ML extrema |
| MMA-RAND-RIDGE | §16.6 pp. 553–556, positive-spending design from `mma16p3selection.do` §1 | Validated [empirical Bayes method extension](../../examples/mma16p3selection/bayes.md). Independent R checks of conditional slope posteriors and precision updates across three specifications. No printed target for ridge |
| MMA-RAND-PENALTY | §16.6 pp. 553–556, 17 predictors of positive log spending in the original year-two DTA | Validated [fixed-penalty method extension](../../examples/mma16p3selection/regularized.md). Two age units change the Lasso selection from ten to eleven predictors. The HC1 refits condition on the selected columns. No historical regularization target |
| MMA-RAND-CV | §16.6 pp. 553–556, year-two RAND design with site 6 held out | Validated [penalty tuning and test scores](../../examples/mma16p3selection/cv.md) on 3,586 training and 695 test log outcomes. The within-training folds shuffle individuals. No printed CV target |
| MMA-RAND-TWO-PART | §16.6 pp. 553–556, `mma16p3selection.do` §1 | Validated [two-part dollar comparisons](../../examples/mma16p3selection/twopart.md) on the original `randdata.dta`. Independent R extraction, 5,574 ordered records, both fits, 4,281 positive outcomes, 48 matrix cells, 60 printed fields. Separate ASCII replay identifies five input precision differences. No household adjustment |
| MMA-RAND-REPORTS | §16.6 Table 16.1 p. 554, `mma16p3selection.do` §3 | Validated [four named analyses and two report panels](../../examples/mma16p3selection/reports.md) with separate 5,574 and 4,281 row samples, 111 coefficient rows, 239 printed fields, nine unavailable cells, joint ML covariance, independence LR and coefficient-count AIC and BIC. No cluster correction |
| MMA-SELECTION | pp. 553–556, 565, RAND; `randdata.dta` / `mma16p3selection.asc` | Partial — independently validated source-pinned two-part probit/selected OLS, default joint IID Gaussian Heckman ML, explicit corrected two-step and current point projections | [Reproduction and limits](../../examples/mma16p3selection/README.md): year-2 ordered 5,574×20 ASCII export, 4,281 selected/1,293 unselected; base-R full joint likelihood/score/observed information, exact source membership, every 38×38 ML covariance entry, two-part and two-step covariance, likelihood/scale/correlation/LR values, and all 55,740 prediction cells checked. Printed author ML points agree to displayed precision; no exclusion restriction, IID rather than household-cluster covariance, and zero-filled log expenditure interpretation remain explicit. General two-part estimation, other selection illustrations, prediction uncertainty and Chapter16 remain required |
| MMA-DURATION | §§17.2, 17.5.1 pp. 574–575, 581–583, strikes, `mma17p1km.do` and `strkdur.asc` | Validated 566 uncensored spells, KM and Nelson–Aalen tables, [Cox baseline comparison and pointwise limits](../../examples/mma17p1km/baseline.md) | 141 times, 24,691 days. Original 1,269 R cells, 1,128 author facts and 1,130 SVG vertices plus 30 printed summary entries, three correlations, 10,188 spell checks and 1,698 graph coordinates. Table 17.2/17.3 numbering remains ambiguous. The [`stset dur` replay](../../examples/mma17p2kmextra/declared.md) checks 5,094 spell fields and 13 further Weibull fields on the original data. The [native `sts` replay](../../examples/mma17p2kmextra/sts.md) checks 282 table rows, 5,660 generated fields and 1,128 printed fields. Historical graphics parity remains open. |
| MMA-WEIBULL-CURVES | §17.6.1 p.585, Figure 17.2, `mma17p3weib.do` | Validated four separate panels | [Weibull curves](../../examples/mma-curves/README.md#weibull-curves) at 800 positive durations, shape 1.5 and rate 0.01. R distribution functions and SVG coordinates checked. Invalid rates or underflow fail before publication. No combined WMF layout. |
| MMA-DURATION-INTERVALS | Table 17.2, p. 582, `mma17p2kmextra.do` | Validated [grouped failure intervals](../../examples/mma17p2kmextra/intervals.md) | All 80 spells give the three printed rows with risk sets of 80, 70 and 62. The program continues to two later failure times. Exact rational increments, sums and products agree with the interval export, and R verifies all nine exit times. Censors at an event time leave after that risk set. |
| MMA-DURATION-CENSOR | §17.5.1 pp.581–582, Table17.2-associated artificial illustration; `mma17p2kmextra.do` explicit input | Validated bounded author-program workflow — original80 spells/40 failures/40 right-censored exits, KM/Greenwood/log-log95 and NA/SE/log-Wald95 tables/native step plots | Exact input overrides inconsistent prose labels.108 R cells/144 printed facts/six manual gates/112 SVG vertices and actual-script failure controls pass; [`stset duration, fail(failed=1)`](../../examples/mma17p2kmextra/declared.md) also matches all 720 prediction fields. [Native `sts`](../../examples/mma17p2kmextra/sts.md) checks both nine-row tables, 144 printed fields and 800 generated values. Artificial illustration only |
| MMA-DURATION-SUMMARY | §§17.5.1 and 17.11, pp. 581–582 and 603–605, `mma17p2kmextra.do` and `mma17p4duration.do` | Validated [`stsum` and `stdes`](../../examples/mma17p2kmextra/summary.md) on the 80 spells and `stdes` on the 3,343 displaced workers | 58 printed cells. 100 R checks including the UI comparison and the separate Stanford split-record extension. First-crossing quartiles. Recurrent-event counts only in the description. |
| MMA-DURATION-TESTS | §17.11, extension of Figures 17.4 and 17.6, `ema1996.dta` | Validated [unadjusted and stratified UI group tests](../../examples/mma17p4duration/tests.md) on 3,343 spells, four weights, 24 pooled and 45 within-stratum failure times | R survival and direct indicator covariance, 72 numeric checks and eight upper tails. An independent delayed-entry control enumerates tied allocations for three groups. Additional analysis with no printed test target. |
| MMA-DURATION-PLOTS | §§17.2 and 17.11, Figure 17.1 p. 575, Figures 17.3–17.6 pp. 604–606 and the companion strike hazard graph, `mma17p1km.do` and `mma17p4duration.do` | Validated [six native plots](../../examples/mma17p4duration/graphs.md) on 566 strikes and 3,343 workers, including pooled pointwise limits and fixed UI comparisons | R and direct counts check 446 rows, 42 risk cells and 3,616 SVG vertices including confidence polygons. Last-strike Greenwood limits end before the jump to zero. Separate competing incidence and historical layout. |
| MMA-DURATION-TABLES | §17.11 pp. 603–605, Tables 17.6 and 17.7, `mma17p4duration.do` and `ema1996.dta` | Validated [ten summaries and two unadjusted tables](../../examples/mma17p4duration/tables.md) on 3,343 spells, 1,073 full-time events, 20,887 two-week units | All 498 printed fields, R and direct risk counts across 164 pooled and UI curve rows, 26,744 generated cells. Net cause-specific survival. Separate competing incidence and adjusted regressions. |
| MMA-DURATION-EXACTP | §17.11 pp. 603–608, discrete-time extension to the Table 17.8 design | [Conditional failure odds](../../examples/mma17p4duration/exactp.md) on all 3,343 spells, 40 slopes and 1,073 full-time exits at 24 times | 29,221 comparisons with independent Fourier extraction, including all 1,600 covariance entries, 164 time-interaction tests and Peto–Breslow predictions. R survival checks two controls, with exhaustive subsets on 72 intervals. Model-based inference only. The printed analysis uses Breslow. |
| MMA-DURATION-EFRON | §17.11 pp. 603–608, alternative tie convention on the 40-slope design | [Efron fits](../../examples/mma17p4duration/efron.md) on all 3,343 spells and all 24 tied failure times | 31,251 checks with R survival and explicit fractional risks including adjusted martingale residuals, two covariance matrices, the profile comparison and PH diagnostics. [Time-dependent strata](../../examples/heart-cox/README.md#efron-ties-with-changing-strata) add 1,685 external checks. The author uses Breslow. |
| MMA-DURATION-STRATA | §17.11 pp. 603–608, extension after the proportional hazards check | [UI-specific baseline hazards](../../examples/mma17p4duration/strata.md), 3,343 spells, 39 slopes, 45 stratum-time knots | Two covariance matrices, joint and termwise checks, rate contrasts and 20,058 predictions checked against R survival and direct risk enumeration. Time variation remains. [Changing strata](../../examples/heart-cox/README.md#strata-that-change-within-a-subject) adds 172 intervals from 103 patients with clustered inference. Separate from printed MMA results. |
| MMA-DURATION-PH | §17.11 pp. 603–608, extra diagnostics on the Table 17.8 Cox design | [Score tests](../../examples/mma17p4duration/ph.md) on all 3,343 spells with model-based covariance, 1,073 failures at 24 times and 40 slopes | Four global and 160 termwise χ² and tail comparisons with R survival and direct risk moments. The global test rejects constant coefficients on all four scales. Separate from the printed robust estimates. [Delayed entry](../../examples/heart-cox/README.md#check-proportional-hazards) adds 20 external tests. |
| MMA-DURATION-CONTRAST | §17.11 p. 608, additional interpretation using the full Table 17.9 design | Validated [comparisons at replacement 0.5 and disregard 0.1](../../examples/mma17p4duration/ui_contrasts.md) on all 3,343 spells for four PH models | 56 independent R checks including 95% ratio intervals and eight joint tests. Estimation uses all rows. Observational comparisons, separate from the four printed coefficient tables. |
| MMA-DURATION-HR | §17.11 p. 608, Table 17.9 author-program results, `mma17p4duration.do` | Validated [four hazard ratio tables](../../examples/mma17p4duration/hazard_ratios.md) on 3,343 spells with 1,073 full-time exits and 40 slopes | All 960 numeric fields agree with independent R fits and the four May 2005 log tables. The authors note differences from the printed test statistics. UI ratios hold both product columns fixed. |
| MMA-DURATION-STREG-EXP | §17.11 pp. 603–608, Table 17.8 exponential coefficient column, `mma17p4duration.do` | Validated [`streg` and four prediction modes](../../examples/mma17p4duration/native_exponential.md) with 3,343 spells, 1,073 full-time events, 40 slopes and an intercept | 1,936 fit comparisons against R survival and the event-offset fit including all 1,681 covariance entries, 197,237 export cells and exact restoration of every original value. Additional 72-spell checks for model-based, robust and clustered covariance. Entry at zero, one unweighted spell per row. |
| MMA-DURATION-EXP | §17.11 pp.603–608, Table17.8 exponential coefficient column; `mma17p4duration.do` / `ema1996.dta` | Validated bounded native composition — original3343 spells/1073 full-time events,40 covariates+intercept, full N/(N-1) robust/normal inference, exact likelihood mapping and conditional point projections |1936 R gates/all1681 covariance entries/207266 native cells/147092 exact source cells/262 printed quantities pass. ASCII omits stateur;102 all-zero statuses retained. Net cause-specific survival is not all-cause survival/incidence or causal UI effect; no full Table17.9/HR uncertainty claim |
| MMA-DURATION-WEIBULL | §17.11 pp.603–608, Table17.8 Weibull coefficient column; same original `ema1996.dta` | Validated bounded native Table17.8 Weibull column | [Workflow/evidence](../../examples/mma17p4duration/weibull.md):original3343/1073,40 covariates+intercept,2031 R gates/all1764 covariance entries,197237 native cells/147092 exact source cells/276 author quantities; JSON/text byte-identical. Seven kernel/five runtime/four actual-script controls and independent source review; original DECIMAL event codes are checked after joint eligibility, not after f64 rounding. Entry-zero/unweighted independent spells; Cox separately validated; no Weibull clustering, general survival/other censoring/prediction uncertainty/full Table17.9 or chapter completion |
| MMA-DURATION-GOMPERTZ | §17.11 pp.603–608, Table17.8 Gompertz coefficient column; original `ema1996.dta` | Validated bounded native Table17.8 Gompertz column | [Workflow/evidence](../../examples/mma17p4duration/gompertz.md):3343/1073/full40+intercept, unrestricted natural gamma/full joint observed or independent-spell robust inference, owned current xb/h/H/S.2029 R gates/all1764 covariance entries,197237 native cells/147092 exact source cells/268 author quantities including14 compact cells; original JSON/text exports byte-identical, coupled UI/source restoration. Eleven kernel/seven runtime/two parser/three CLI/three actual-script controls, two independent source reviews and1231 local regression passes/two pre-existing ignored with documented host harness workaround. Gamma0 nests exponential; negative gamma has positive net-survival tail, not causal cure. No Gompertz clustering or weights, other entry/censoring, frailty, point uncertainty/formal adequacy/full Table17.9/chapter/platform completion; net survival/UI points are not all-cause incidence/causal effects |
| SUPPLEMENT-COX-INTERVALS | Chapters 17–19 methods, [Stanford heart data](https://stat.ethz.ch/R-manual/R-devel/library/survival/html/heart.html) | External [time-varying Cox comparison](../../examples/heart-cox/README.md) | 103 patients, 172 intervals, 75 events, 62 distinct failure times. Check each patient history. `stcox` uses `enter(start)` with model-based or patient-clustered covariance. Independent R survival and direct counting-process score calculations check membership, 1,376 source cells, 597 inference and baseline values and 1,032 predictions including martingale residuals. Entry at failure time is excluded. A zero-length interval fails. No causal interpretation, strata, Efron ties or MMA table claim. |
| MMA-DURATION-COX | §17.11 pp.603–608, Table17.8 Cox/Breslow coefficient column; original `ema1996.dta` | Validated bounded native Table17.8 Cox/Breslow coefficient column | [Workflow/evidence](../../examples/mma17p4duration/cox.md):3343/1073/full40 without intercept/24 knots;2084 R gates/all1600 covariance entries/187208 native cells/147092 exact source cells/254 author quantities, original JSON/text CSV bytes identical. Owned all-X-means baseline/current xb/H/S and full efficient martingale-score N/(N-1) inference. Eight kernel/six runtime/two parser/three actual-script controls; independent statistical source review found/fixed original DECIMAL event rounding after joint eligibility. Local regression1562 passing/two pre-existing ignored with documented loader fallback/scoped discovery fixes. This coefficient audit uses single spells. See the separate interval and ratio workflows. No instantaneous hazard from jumps, adjusted prediction uncertainty or PH adequacy check in this analysis |
| MMA-HAZARDS | pp.603–608,632–636,658–662, displaced workers; `ema1996` | Partial — original duration regressions, four residual diagnostics and Chapter 19 cause-specific fits validated | [Chapter 18 Cox–Snell diagnostics](../../examples/mma18p1heterogeneity/README.md) reproduce the ordinary exponential, Weibull without frailty and Weibull with inverse-Gaussian frailty in Figures 18.2, 18.4 and 18.5. The [exponential-gamma workflow](../../examples/mma18p1heterogeneity/exponential_gamma.md) covers its Table 18.1 column and Figure 18.3. The [four full-design fits](../../examples/mma18p1heterogeneity/duration_models.md) include the exponential inverse-Gaussian run omitted from the author log. Independent R likelihoods and derivative checks cover all 7,141 joint covariance entries and 23,401 predictions. All 48 compact log entries agree at display precision. Ten of 70 printed Table 18.1–2 entries differ, including the DR ratio sign and ordinary Weibull RR × UI estimate. [Exponential cause-specific hazards](../../examples/mma19p1comprisks/exponential.md) reproduce the three successful Table 19.2 columns. [Six native exponential fits](../../examples/mma19p1comprisks/exponential_risks.md) reconstruct the inactive inverse-Gaussian specifications, applying mixing to all three causes per the printed headings. Both joint likelihoods, six event counts and 42 displayed SEs agree. Eight coefficients differ after accounting separately for rounding and truncation. R checks 10,335 robust covariance entries and 93,604 predictions. [Cox competing risks](../../examples/mma19p1comprisks/README.md) reproduces the author program’s three Table 19.3 Cox columns, Figure 19.1 survivors and Figure 19.2 cumulative hazards. The three [ordinary Weibull](../../examples/mma19p1comprisks/weibull.md) and three [inverse-Gaussian frailty](../../examples/mma19p1comprisks/weibull_frailty.md) Table 19.3 columns use the same 3,343 spells and separate event definitions. [Aalen–Johansen incidence](../../examples/mma19p1comprisks/cif.md) validates estimate and infinitesimal-jackknife standard error for every cause and overall survival at all 28 exact risk sets against R survival, with all three event counts and censor counts from the original 3,343 spells. |
| MMA-RAND-VISITS | Tables 20.3 and 20.4, p. 672, `randdata.dta` | Validated [contact distribution and sample summaries](../../examples/mma20p1count/visits.md) against R and the authors' log | Four missing education values excluded. All 423,906 cells of 20,186 person-years agree with R. All 59 frequencies, 36 moments and six corrected cells agree with the program or errata. The printed upper-tail percentage includes 21 despite a strict label. CHILD rounds to 0.401 in the source and 0.402 in print. ASCII precision affects the rounded chronic disease mean. |
| MMA-COUNT | §20.3 pp. 671–674, Table20.5 p. 673; later p. 692, RAND; `mma20p1count.asc` / `randdata.dta` | Partial — [person-clustered mean confidence limits](../../examples/mma20p1count/mean_intervals.md), [hurdle Poisson/NB2](../../examples/mma20p1count/hurdle.md) and [ZIP/ZINB2 method extension](../../examples/mma20p1count/zero_inflated.md) on the original person-years, Poisson/NB2 coefficients and model-based/independent-row robust statistic columns, plus model-based Poisson-boundary NB2 LR and unclustered/one-way clustered NB2 grouped GOF tests, validated | 20,186 all-year prepared person-years; [native workflows/source audit/R references](../../examples/mma20p1count/README.md), Poisson1,095/NB2 1,191 quantities/all source/design/mean/index records; native person-Poisson551/NB2 599-quantity extensions/5,908 original people; native/November2006 author-program frequency analysis95 quantities/444092 individual probabilities validated; unclustered NB2 grouped GOF exact-sample reference checks47 quantities (max abs error9.61e-12; author statistic difference unresolved); one-way clustered GOF checked against synthetic Base R and an original-person reference matching149 quantities across all20,186 rows/5,908 people; current-row PMF/CDF above99 additionally checked against20 base-R values, printed Table20.6 NB2 row unresolved after testing the 5,574-row year-2-only model (MASS p0/p1/p2=33.528317/19.016655/12.441741%; the official 2005 program uses all years and predates Table20.6 probability calculations; evidence and source hashes in the linked README); remaining tables and richer counts remain required |
| MMA-PANEL | §21.3 pp.709–714, Table21.2 p.710, PSID; `MOM.dat` / `mma21p1panfeandre.do` | Partial — [eleven named fits across three comparisons](../../examples/mma21p1panel/comparisons.md), bounded first-program data inspection (year counts, 18 summaries, balanced structure/patterns via reusable `xtdes`, and six `xtsum` rows) plus normalized FE level-intercept bootstrap and bounded Gaussian PA coefficient/covariance/normal95 compositions, POLS/FD, Between/RE-GLS, unbalanced RE-GLS sensitivity, interior ML coefficient/likelihood, positive-interior variance-component uncertainty, the one-sided zero-unit-variance LR test and Within slope/conditional-prediction portions validated | [Guarded keys/annual pairs, native explicit-key FE, inference/effects/prediction and R evidence](../../examples/mma21p1panel/README.md); [source-data summary workflow](../../examples/mma21p1panel/data_summary.md) matches all 18 summaries and balanced structure/patterns from reusable `xtdes`, plus six overall/between/within rows from reusable `xtsum`, against Base R and the author log, with float32 display semantics explicit; [Pooled](../../examples/mma21p1panel/pooled_bootstrap.md) and [annual first-difference](../../examples/mma21p1panel/fd_bootstrap.md) whole-person bootstrap workflows validate 500 native-stream replications and original predictions against R; RNG differs from the Stata author run. Individual unit-intercept uncertainty, remaining illustrated ML inference, cluster-robust unit-effects testing, broader Hausman comparisons and other panel diagnostics/bootstrap, exact historical tie order and remaining table outputs remain open. [Tie sensitivity](../../examples/lowess-ties/README.md) covers every fitted rank and checks all 1,001 distinct WMF stroke endpoints in Figures 21.1–4 against the stable fits. [Figure21.3 within source-data adaptation](../../examples/mma21p1panel/within_figure.md) independently checks5,320 exact-source-scale transformed rows, distinct native-FE/auxiliary-OLS cluster inference and SVG geometry. [Figure21.4 first-difference source-data adaptation](../../examples/mma21p1panel/fd_figure.md) checks4,788 annual pairs/LOWESS fits and actual SVG geometry using raw lags before finite filtering; author axis labels are corrected to changes. [Figure21.1 pooled source-data adaptation](../../examples/mma21p1panel/pooled_figure.md) independently checks all5,320 source rows, LOWESS/clustered-OLS fits and actual SVG geometry; [Figure21.2 between-person source-data adaptation](../../examples/mma21p1panel/between_figure.md) independently checks all5,320 source rows and532 exact-source-scale person means, LOWESS/OLS fits and SVG geometry under explicit tie semantics; bounded p719 robust auxiliary comparison and synthetic R/plm unit-effects F references are validated below |
| MMA-PANEL-GMM | §22.3 pp. 754–756, Table 22.2, PSID; `MOMprecise.dat` | Validated for [five hours columns](../../examples/mma22p1panel/hours.md) | The [common design](../../examples/mma22p1panel/README.md) has 4,256 person-years and 532 people. No-intercept 2SLS instruments all five regressors with nine base or 72 year-stacked instruments. The combined OLS/IV/GMM workflow verifies all 325 covariance entries, including both 2SLS HC1 fits, and both GMM objectives against R. Of 37 printed values, 35 match, along with all 13 blanks. The log supports OLS RMSE 0.295 and nine-instrument GMM panel SE 0.328. The book gives 0.283 and 0.327. Direct 60-digit arithmetic checks the two stacked GMM covariances and objectives and all five clustered auxiliary tests. Joint Wald tests average small numerical asymmetry in standardized restriction covariance. Separate author-program wage first stages include an intercept and report joint nine- and 72-instrument classical/person-clustered F tests; R validates designs, fits, covariances and inference. The other four author-program stacked first-stage equations report clustered joint tests with full R and high-precision conditioned-Wald checks. Clustered stacked F values differ from the historical log for unresolved reasons; float32 storage alone does not explain the wage discrepancy. Base GMM uses nine instruments, uncorrected independent-person cluster moments and normal/chi-square inference; R independently validates exact source design, predictions, coefficients, both full covariance matrices and fixed-weight/author-updated objectives; selected author-log facts are close but not exact float parity. [Fixed-weight postestimation](../../examples/mma22p1panel/gmm.md#fixed-weight-inference) adds Hansen J, linear combinations, joint Wald tests and pointwise predictions. An independent SVD of the 532 cluster scores verifies both designs and 34,068 values. Named reports keep the fixed sandwich and separate 9 and 72 instrument lists. The separate [author-program wage Shea workflow](../../examples/mma22p1panel/shea.md) validates all seven intercept-including auxiliary regressions and rho²=0.0036474100 against R and the author log; it differs from the no-intercept 2SLS diagnostic and does not establish joint strength or validity. The separate [72-instrument GMM workflow](../../examples/mma22p1panel/stacked_gmm.md) independently validates every design/prediction row, coefficients, both covariance matrices and both objectives against R, with conditioning and historical-log discrepancies documented. Weak instruments and assumptions remain explicit. The five columns do not cover dynamic-panel estimators |
| MMA-PANEL-DYNAMIC | §22.5 pp.763–768, dynamic panel methods; external EmplUK reference | Validated native explicit-key one- and two-step difference and system GMM | The [worked specification](../../examples/arellano-bond/README.md) uses 751 retained annual equations from 1,031 source rows and 140 firms. R/plm and direct dense calibration validate coefficients, four covariance choices, Sargan/Hansen tests, all instrument and fitted rows and eight residual serial statistics on 611 AR(1) and 471 AR(2) pairs. The [timing comparisons](../../examples/arellano-bond/covariate_timing.md) validate predetermined and endogenous regressors in three further designs with 22,530 exact instrument values. The [period effects](../../examples/arellano-bond/period_effects.md) validate the transformed two-way basis, seven period terms and all 751 retained predictions. [System GMM](../../examples/arellano-bond/system_gmm.md) validates 751 difference and 891 level equations, 11,494 instrument entries across the stacked blocks, three covariance choices, two serial orders, Hansen J and a common eight-period basis. These use EmplUK as an external reference for the methods. |
| MMA-PANEL-HT | §22.4 pp. 756–763, random and fixed effects panel GMM; external Cornwell–Rupert wage panel | Validated native balanced Hausman–Taylor estimator | [Wage model](../../examples/hausman-taylor/README.md) uses 4,165 rows, 595 units and 16 instruments. R/plm and direct QR validate both pilot variance components, theta, all 13 coefficients, 169 covariance entries and all matched structural and quasi-demeaned fitted values and residuals. Direct QR also validates the Sargan statistic. Runtime tests exercise equal-count but unequal-period panels and too few time-varying uncorrelated instruments. |
| MMA-POOLED-REPORTS | §23.3 p. 794 and §24.7 pp. 848–853, pooled tables in mma23p1pannonlin.txt and mma24p2poiscluster.txt | Validated named Poisson comparisons in both companion logs | [Patents](../../examples/mma23p1pannonlin/pooled_poisson.md#named-comparison) and [pharmacy visits](../../examples/mma24p2poiscluster/README.md#named-pooled-comparison) preserve fitted model/row-score/cluster-score covariances, provenance and normal inference. 57/516 stored R values, 1,730/27,765 group assignments and 24/69 compact log cells checked. ASCII and DTA checked separately for Vietnam. Detailed clustered ACTDAYS SE remains outside its last-digit interval. Invalid source and export controls passed. |
| MMA-PANEL-POISSON-REPORTS | §23.3 lines 323–324 and §24.7 lines 131–132 of the companion programs | Validated named conditional FE, gamma RE, normal RE and exchangeable GEE comparisons | [Patents and pharmacy visits](../../examples/mma23p1pannonlin/mixed_poisson.md) check membership, normalization, joint covariance and prediction exports against R. Patents pass 80 checks and 31 populated plus 89 blank log positions. Ten historical normal-RE cells conflict or omit valid inference. Vietnam passes 339 checks, 46 printed and six blank positions on each of ASCII and DTA. The [Table 24.6 comparison](../../examples/mma24p2poiscluster/visit_models.md) also checks the printed results. See [Table 23.1](../../examples/mma23p1pannonlin/patent_table.md) for the separate five-model comparison. |
| MMA-PANEL-GLS | §21.5.5 p. 725 Table 21.7, PSID MOM | Validated [four-column export](../../examples/mma21p1panel/pooled_gls.md) on 532 ten-year panels. Independent, exchangeable, AR(1) and pooled-pivot unstructured working correlations with G/(G−1) person sandwiches. Dense R checks cover eight reports, 1,500 paired fits and 500 separate unstructured point attempts. All 69 iteration failures and 431 selections agree. A missing year or unidentified original design stops the diagnostic. | 15 of 19 printed values match. The exchangeable intercept and three historical bootstrap SEs differ. No fourth bootstrap SE. Original algorithm, draw stream and historical failures remain unverified. |
| MMA-PANEL-COMPACT | §21.3 p. 710 Table 21.2, PSID MOM | Validated [six-design export](../../examples/mma21p1panel/compact.md) with immutable coefficient rows, sample and SS bases, normalized FE levels, Swamy–Arora GLS, marginal Gaussian ML, fixed-transform sandwich and paired whole-worker bootstrap. R QR, plm, sandwich and likelihood checks on 5,320 records agree on 72 numeric entries and six empty cells, maximum error 1.42×10⁻¹¹. Three thousand refits use distinct IDs per copy. Incomplete or duplicate keys stop before fitting. | 63 of 72 printed values match. The estimator log separates Between RSS from explained SS and gives FD R² of 0.005. Three more full-sample entries and four resampling SEs differ from print. Historical draws remain unknown. |
| MMA-PANEL-CLUSTER-REPORTS | §21.3, Table 21.2 mean design, PSID MOM | [Four named reports](../../examples/mma21p1panel/clustered_reports.md) | Classical FE and person-clustered FE, RE GLS and RE ML on 5,320 person-years. R/plm and nlme checks cover slopes, covariance, variance components, predictions and all 532 groups. This extension keeps the normalized clustered FE point outside the covariance. No clustered common-intercept SE or boundary RE ML sandwich. |
| MMA-GEE-INFERENCE | §21.5.5 MOM and §23.3 patents | [Profile contrasts, two-restriction tests and group-sensitive mean intervals](../../examples/mma21p1panel/gee_intervals.md) | Seven marginal models on 5,320 person-years or 1,730 firm-years. R and direct two-parameter calculations check 60,120 assignments and 268,384 numbers across two covariance choices. The profile hypotheses extend the illustrations. Historical correlation algorithms, few-group laws and future outcomes remain outside this evidence. |
| MMA-LOG-GEE | §23.3, lines 263–276 and 325–326 of mma23p1pannonlin.do | Validated named exchangeable Poisson and independent Gaussian log-link GEE | [Four columns](../../examples/mma23p1pannonlin/gee_comparison.md) on 1,730 firm-years. R profiles, gee and firm scores verify 74 quantities, 6,920 assignments, both prediction series and three diagnostics. The 28 populated and 28 blank summary positions agree. Of 68 detailed fields, six Poisson differences reconcile in a separate nine-step float32 probe. One Gaussian interval endpoint remains unresolved. |
| MMA-PATENT-TABLE | §23.3 Table 23.1, pp. 794–795 | Validated [five estimators](../../examples/mma23p1pannonlin/patent_table.md) on the same histories. Eight named reports and three slope SE rows use 346 firms or 324 for FE. | All 33 values, two blanks, 34 simple covariance entries, 854,000 ordered firm selections and 2,500 refits verified independently. Of 33 numeric cells, 24 match print. The log supports the NLS slope and all five historical bootstrap SEs, including only 338 usable GEE estimates. The printed lag sums remain unexplained. |
| MMA-PATENT-LAGS | §23.3 pp. 794–795, Table 23.1, penultimate row | Validated [four six-term fits](../../examples/mma23p1pannonlin/distributed_lags.md) using complete pre-1975 histories, cluster or model information and separate lag tests | R verifies 247 covariance cells and 6,920 prediction cells. Pooled, GEE, gamma and conditional sums 0.7040, 0.6421, 0.6303 and −0.0540 differ from print 0.486, 0.460, 0.546 and 0.313. The supplied program defines lags but leaves `xextra` empty. No source reconciliation claimed. |
| MMA-PATENT-BOOT-MATRICES | §23.3, mma23p1pannonlin.do lines 310–313 | Validated pooled, conditional FE, gamma RE and exchangeable PA bootstrap lists | [Four matrices](../../examples/mma23p1pannonlin/bootstrap_matrices.md), seven ordered SEs, 681,000 independent draw checks and 2,000 R refits. Native workflows require 500 successful draws each. A separate merged-ID pair-weighted probe yields 337 converged fits at the default cap and 338 at an extended cap. The historical 338, RNG, ID handling and SE differences remain separate. |
| MMA-NLPANEL | §23.3 pp.792–795/Table23.1, patents/R&D; `patr7079.asc` / `mma23p1pannonlin.do`; [37-block companion inventory](../../examples/mma23p1pannonlin/inventory.md) | Partial — full-decade preparation, log-patents linear panels, pooled count, conditional-FE, exponential NLS, bounded exchangeable Poisson GEE and gamma/normal RE portions validated under explicit conventions | [Full-decade preparation](../../examples/mma23p1pannonlin/decade_preparation.md): all3460 1970–79/1730 selected records from346 firms,21 derived fields including five pre-restriction lags, native labels and42 variable-wise summaries; independent raw-token R plus Python source/derived/empirical and forged-artifact checks, no-clobber/error controls and unchanged default1975–79 converter. The reusable explicit-ID `xtsum` command handles variable-specific unbalanced samples; its full-decade source audit validates all21 N/n/T and overall/between/within rows against raw-token R and the author float32 display. The [source-scale archive](../../examples/mma23p1pannonlin/patent_archive.md) reproduces the 346-row wide layout and four summary stages. The release 118 file matches all 72,660 independently computed cells, their missing positions, 11 labels and original types. [Log-patents linear panel workflow](../../examples/mma23p1pannonlin/linear_panel.md): 1,730 firm-years/346 firms including337 zero counts mapped to ln(0.5); clustered pooled OLS, classical FE and balanced RE-GLS validate106 R/plm/full-dummy fit/test quantities and all source/prediction rows, now including original normalized-intercept SE/t/nonzero p/95CI/full2x2 covariance with classical df1383. All24 selected printed facts pass; raw-design inverse-covariance/Student-t identities,30 independent R tail controls and26 forged-artifact cases cover shared wrong native/R inference. The stale point-only checker assertion is repaired without production changes; [the named linear comparison](../../examples/mma23p1pannonlin/linear_panel.md#named-comparison) separately checks all 34 populated and eight blank positions, plus the R/plm overall and within decompositions and report provenance. [Figure23.1 source-data adaptation](../../examples/mma23p1pannonlin/figure.md) independently checks1,730 observations, centred-rank LOWESS/pooled linear fits and actual SVG geometry; the [tie sensitivity check](../../examples/lowess-ties/README.md) agrees at all 593 distinct WMF stroke endpoints. Historical internal order remains unverified. [Pooled workflow](../../examples/mma23p1pannonlin/pooled_poisson.md): 1,730 firm-years/346 firms, 103 R quantities/19,030 cells, three covariance conventions. [Pooled whole-firm bootstrap](../../examples/mma23p1pannonlin/pooled_poisson_bootstrap.md): 500 independent R two-parameter refits and173,000 exact ordered non-Stata-stream draws; all firms remain. [Conditional-FE composition](../../examples/mma23p1pannonlin/conditional_fe.md): 1,620 rows/324 positive-total firms, 22 all-zero firms excluded; 14 independent R dummy-GLM/conditional quantities and48,440 exported cells, model-based inference with bounded normal tail. [Conditional-FE whole-firm bootstrap](../../examples/mma23p1pannonlin/conditional_fe_bootstrap.md): 500 R refits and 162,000 exact ordered draws, with a per-replicate xoshiro stream rather than Stata parity. [Exponential-mean NLS composition](../../examples/mma23p1pannonlin/exponential_nls.md): native `nl` plus SQL working/firm-cluster Gauss–Newton covariance; independent R checks 1,730 source/design/prediction rows, 346 firm scores and full covariances. Its [whole-firm bootstrap](../../examples/mma23p1pannonlin/exponential_nls_bootstrap.md) validates 500 R refits, full B−1 covariance and173,000 independent ordered draws; nonmonotone profiled score and deterministic bounded local-root semantics are explicit. [Exchangeable Poisson GEE composition](../../examples/mma23p1pannonlin/exchangeable_gee.md): legacy Pearson moment/fixed scale1 and working/firm-sandwich full covariances; R `gee` and independent base-R scores check 27 report values, all1,730 prediction rows and346 firm scores. The historical seven-decimal slope differs from the converged float64 result; nine-step float32 input supports stopping/storage as contributors without claiming exact optimizer parity. Its [distinct-copy whole-firm bootstrap](../../examples/mma23p1pannonlin/exchangeable_gee_bootstrap.md) validates 500 legacy R/base-R GEE refits and173,000 ordered independent-oracle draws; the historical bootstrap SE and repeated-ID convention remain unresolved. [Gamma random-effects Poisson composition](../../examples/mma23p1pannonlin/gamma_re_poisson.md): shared firm gamma likelihood, full joint observed covariance, normal inference and boundary LR, all1,730 source/prediction rows and37 report fields independently audited against R. Float64 ln(alpha) differs from the historical seven-decimal output; a float32 input probe supports precision as a contributor without claiming exact parity. Its [distinct-copy whole-firm bootstrap](../../examples/mma23p1pannonlin/gamma_re_bootstrap.md) validates 500 R three-parameter refits, full B−1 covariance and173,000 ordered independent-oracle draws; historical repeated-ID treatment and bootstrap parity remain unresolved. [Normal random-intercept Poisson composition](../../examples/mma23p1pannonlin/normal_re_poisson.md): guarded 96/80-node adaptive quadrature and full joint observed inference, all1,730 source/prediction rows and42 report quantities against independent direct R integration. Historical normal-RE output lacks SEs and materially differs from the converged integrated likelihood; its cause remains unresolved. The separate [native patents gamma-RE workflow](../../examples/mma23p1pannonlin/native_gamma_re.md) now validates all1730 source/prediction rows/346 firms including22 zero-total firms,37 unchanged independent R quantities/full joint covariance and six selected printed author facts. Unlike the SQL composition's retained pooled start, current state is actual owned gamma RE for later population predictions. All-missing/nonmodel metadata, permutation, JSON/text, labels/registry, failed-fit stale-model invalidation and export/prediction failures are tested;27 source/model/inference forgeries are rejected, including shared wrong native/R covariance. No kernel/API change and no historical lnalpha parity claim. The separate [native Poisson GEE workflow](../../examples/mma23p1pannonlin/native_poisson_gee.md) validates27 unchanged independent R quantities/full working and G/(G-1) sandwich matrices, all1730 source/prediction records and346 scores, retaining actual Poisson/log GEE and all22 zero-total firms for later marginal n/xb/residuals. Legacy balanced normalized-Pearson correlation uses RSS/N only as a normalizer, with fixed working variance scale1; normal95 and chi-square Wald inference supplies no likelihood/LR or nuisance SE. Dense-R three-parameter/rescaling controls add66 fields/full3x3 matrices, negative-rho and selected-sample/balance/convergence/resource tests, typed/legacy-wire and data/labels/registry/file failures, JSON/text byte-identical exports and33 rejected forgeries including shared native/R covariance/mean/rho corruptions. Existing Gaussian GEE and SQL bootstrap remain distinct and unchanged; native unbalanced/general moments and automatic GEE bootstrap remain required. Historical slope/stopping/bootstrap parity is not claimed. The [native conditional-FE patents replay](../../examples/mma23p1pannonlin/native_conditional_fe.md) now validates14 unchanged R quantities/full scalar variance and all1730 original source/prediction records:1620 rows/324 positive firms,22 zero-total firms/110 NULL mean/residual exclusions, finite slope-only indices and actual owned conditional normalization rather than SQL-only reported coefficients. Raw score/information-inverse/conditional-null likelihood/LR/normal/Wald and group-total identities, retained-subset predictions without current y, unknown/no IDs, labels,27 invalid/singular cases, file/column owners, JSON/text identical exports and31 rejected source/inference forgeries cover this source bridge; no kernel/API change. Four selected printed author facts pass, not whole-output/bootstrap parity. The [native conditional-FE bootstrap](../../examples/mma23p1pannonlin/native_conditional_fe_bootstrap.md) now admits all324 original positive firms under a conditional-specific512 cap, preserving row/work/RNG/fail-abort bounds. All500 unchanged R conditional refits/three dummy-GLM checks,162000 independent draws,11 summary fields/full scalar B−1 covariance/type7 intervals and1730 original prediction records pass. New CLI cases cover257 firms, frozen control refits, permutation/missing metadata, JSON/text/export ownership;26 forgeries reject shared native/R wrong variance or refits through raw empirical/score identities. The separate [native gamma bootstrap](../../examples/mma23p1pannonlin/native_gamma_re_bootstrap.md) admits346 firms/22 zero totals under cap512:500 independent joint R refits/31 fields/full3x3 covariance,173000 regenerated draws and unchanged original predictions pass. Small-source frozen500-vector controls,257-firm CLI replay, zero-total/singleton boundary eligibility, JSON/text/file/state guarantees and30 forgeries cover the bounded workflow; raw three-component scores/empirical covariance identities reject shared wrong native/R coefficients, nuisance or covariance. Pooled remains256; native/SQL/historical streams remain distinct. No historical SE/interval parity or normal-RE bootstrap completion is claimed. The source-pinned37-block inventory now records validated P-XTSUM through21 raw-token R rows and author-log checks with variable-specific missing counts; the named linear, pooled, mixed and log-link GEE comparisons are validated, and MMA-PATENT-BOOT-MATRICES checks the four native lists, and P-READ/P-SAVE verify analytical values and labels independently of historical file bytes. The inventory records PA bootstrap500 nominal/338 usable and missing normal-RE primary SEs despite table zeros, not successful historical inference. The [native normal-RE slice](../../examples/mma23p1pannonlin/native_normal_re.md) now delivers the bounded source workflow with actual retained normal state: bounded Rust statistics/sample/RMS/full-inference API validates all42 direct-R control fields and39 original-source observable fields/full covariance/population predictions, plus57 independent two-slope/unbalanced/singleton R fields/full4x4 covariance/all120 prediction records with exact sample mapping and rescaling/order controls; typed normal selector/owned normal state/population prediction and failure controls now pass, preserving default gamma and legacy FE/gamma wires; native script now validates all1730 source/prediction rows/42 direct-R fields/full covariance/JSON-text identical exports, plus raw Simpson score/information/pooled-null identities and31 forged artifacts (coherent covariance/null forgeries pass with guards mocked then fail actual equations). Help/discovery and error/ownership contracts are covered. [Table 23.1](../../examples/mma23p1pannonlin/patent_table.md) now includes all five bootstrap SEs under native streams. No clustered `nl`, analytic cluster-robust conditional FE, general GEE or historical Figure 23.1 tied-curve parity |
| MMA-NLPANEL-NORMAL-BOOTSTRAP | Native extension of §23.3 patents normal RE, not a publisher bootstrap block | Validated bounded workflow; cross-crate regressions verified and final author review complete | [Native normal-RE bootstrap](../../examples/mma23p1pannonlin/native_normal_re_bootstrap.md): source1730/346/22 zero-total firms and control200/40, B500/seed10001, all500 independent direct-R joint refits/31 fields/full3x3 empirical covariance/type7 intervals and173000/20000 regenerated ordered draws. Every copied-fit complete-data score is independently integrated with adaptive Simpson; original42-field inference/raw information/null equations and owned predictions remain unchanged. Fixed copied176/208 rules, original-joint raw initializer, no redraw/retry or relaxed numerical gates; multivariate/unbalanced/singleton/distinct-effect negative controls, typed read-only state/file/script/JSON/text contracts and20 forgeries including coherent native/R corruption. Historical normal-RE fit, RNG/SE/interval parity and chapter/book completion remain unresolved. |
| MMA-HOUSEHOLD-REPORTS | §24.7 p. 851 Table 24.4, mma24p1olscluster.do lines 135–140 | Validated two compact comparisons and a seven-column report | [Combined script and audit](../../examples/mma24p1olscluster/household_comparisons.md) retain model-specific covariance, FE within statistics, ML SD-scale uncertainty and separate prediction ownership. Both sources pass 585 R checks and all source/prediction rows. Precise DTA agrees on 113 printed and 71 blank cells. Five coefficient SEs and two component-SD SEs differ in the more precise ML output. The [household profile extension](../../examples/mma24p1olscluster/profiles.md) checks 576 fitted and hypothesis values and 191,968 current-row values against R on eight panel fits, including commune-sandwich GLS and ML. Clustered FE rejects missing normalized intercept uncertainty. Historical ML differences remain open. [Table 24.4](../../examples/mma24p1olscluster/household_models.md) verifies all 49 companion ratios and 35 printed OLS, FE and RE statistics, three tests and squared RE correlations. The FE intercept differs. With correlation fixed at 0.12, none of the 22 single-commune omissions matching the printed N recovers the FGLS expenditure ratio. |
| MMA-HOUSEHOLD-BOOT-RATIOS | §24.7 supplementary household displays, mma24p1olscluster.do lines 142–171 | Validated pooled OLS, normalized FE and equal-group Between RE GLS ratios | [Three lists and checks](../../examples/mma24p1olscluster/household_bootstrap_ratios.md). ASCII and precise DTA each have 5,006 retained rows, 194 communes, 1,500 independent R refits, 21 ratios and nine identical text/JSON exports. All 21 historical B=500 ratios agree with their rounded inputs. Historical draws and duplicate-ID handling remain unverified. |
| MMA-VIETNAM-SOURCES | §24.7 pp. 848–853, `mma24p1olscluster.do` lines 55–77, `mma24p2poiscluster.do` lines 60–86 | Validated bounded [DTA preparation and exported fields](../../examples/mma24p1olscluster/native_sources.md) | Compare all 20 original descriptors, 41 summary rows and 381,184 text positions on the two pinned sources. The saved versions retain the original cells and missingness. QR and Poisson IRLS with commune sandwiches check 5,006 households and 27,765 people after reopening. The scripts emit CSV with headers, preserve numeric codes in DTA and generate double HHEXP. The [distribution](../../examples/mma24p2poiscluster/individual_distributions.md) and [histogram](../../examples/mma24p2poiscluster/individual_histogram.md) use separate workflows. Historical file bytes and broader survey design remain outside this comparison. |
| MMA-VIETNAM-FRACTIONAL | §24.7 pp. 848–853, `vietnam_ex2.dta` grouped by commune, sex code and insurance | Validated fractional logit/probit extension on the share reporting any pharmacy visits | [Cell comparison](../../examples/mma24p2poiscluster/fractional.md) uses 27,765 people, 761 equal-weighted cells, 87 zeros, 6 ones and 194 communes. Four fits checked against independent R aggregation, GLM scoring and differentiated score sandwiches. Verified 6,088 inputs, 244 fit fields, 15,220 projection fields, 4,566 insurance scenarios and differences and 24 summaries. Out-of-range, rounded endpoint and separated samples fail. Descriptive extension only. The source estimates count models. No printed fractional regression, survey inference or causal interpretation. |
| MMA-VIETNAM-DISTRIBUTIONS | §24.7 pp. 848–853, mma24p2poiscluster.do lines 75–79 | Validated detailed log measure and observed visit frequencies in the companion output | [Distribution report](../../examples/mma24p2poiscluster/individual_distributions.md) retains 27,766 rows with 27,765 available per variable. 186 independent R cells per source mode, 24 precise DTA detail and 90 frequency log facts. Distinct synthetic samples, percentile conventions, constant/singleton outcomes, bad data, collisions and corrupt reports tested. Ties leave the exact historical rule unresolved. [Table 24.5](../../examples/mma24p2poiscluster/visits.md) matches all 11 counts on the 27,733 rows before the empty record. The 32 later records account for every log difference, including 29 zeros. Three fractions differ from rounding. Historical selection remains unknown. |
| MMA-VIETNAM-HISTOGRAM | §24.7 pp. 848–853, mma24p2poiscluster.do lines 81–82 | Validated discrete visit histogram and native density overlay | [Source, script and checks](../../examples/mma24p2poiscluster/individual_histogram.md) use all 27,765 observed counts. The two source modes agree on 31 bins, nine empty, and 993 Epanechnikov vertices. Independent expanded R beta kernels and SVG geometry verified. Fractional values, degenerate samples, state and file failures tested. Only start and width are given in the historical log. Historical smoothing and pixels are unverified. |
| MMA-VIETNAM-BOOT-RATIOS | §24.7 supplementary whole-commune bootstraps, mma24p2poiscluster.do lines 134–160 | Validated paired displays for pooled, conditional FE and shared-gamma Poisson | [Three ratio lists](../../examples/mma24p2poiscluster/individual_bootstrap_ratios.md). Each source has 290,500 independently replayed draws, 1,500 R refits and 33 descriptive ratios checked in both output modes. All 33 log ratios pass separate B=50 rounding checks. Native B=500 uses its own draws. Historical draw and repeated-group behavior remain unverified. |
| SUPPLEMENT-SURVEY-POISSON | Chapters 20 and 24 methods, [NHANES II](https://www.stata-press.com/data/r19/svy.html), `nhanes2d.dta` | Validated [respondent-level conditional counts and mean intervals](../../examples/nhanes-survey/poisson.md) | 10,351 people and a 3,803-member rural domain in 52 of 62 PSUs. R survey checks full-design t(31), adjusted F tests, 41 covariance entries, four descriptive residual summaries and 165,616 current-row prediction fields. Synthetic cases include exact count rejection, zero-only groups, constant outcomes, empty PSUs and atomic prediction failure. No new printed RAND or Vietnam claim. |
| SUPPLEMENT-SURVEY-BINARY | Chapters 14 and 24 methods, [Stata SVY estimation example 2](https://www.stata.com/manuals/svysvyestimation.pdf#page=8), `nhanes2d.dta` | Validated [survey logit, odds ratios and probit](../../examples/nhanes-survey/binary.md) | 10,351 people, 5,436 domain members, 31 strata and 62 PSUs. Both logistic tables agree on 58 printed fields. R survey checks four fits with expected information, 82 covariance entries and 331,232 prediction fields. Synthetic cases include four empty domain PSUs, exact decimals, separation and failed-fit state. This supplements the Vietnam evidence without assuming new survey roles there. |
| SUPPLEMENT-SURVEY-REGRESS | Chapter 24 methods, [Stata survey regression](https://www.stata.com/manuals/svysvyestimation.pdf), `nhanes2f.dta` | Validated [survey regression, age derivative, adjusted Wald and predictions](../../examples/nhanes-survey/regression.md) | 9,189 complete observations and a separate 4,820-member domain in a 9,729-row design. R survey checks both fits, 113 covariance entries, design t(31) and adjusted F(2,30) inference. All 82,696 prediction fields match the independent matrix calculation. A separate unbalanced design tests a zero-member PSU and failure cases. This adds method evidence only. |
| SUPPLEMENT-SURVEY | Chapter 24 methods, [Stata subpopulation example 1](https://www.stata.com/manuals/svysubpopulationestimation.pdf), `nhanes2d.dta` | Validated [stratified means and totals](../../examples/nhanes-survey/README.md) | 10,351 records, 31 strata, 62 nested PSUs. R survey and readstata13 check 51,751 weights across five samples, 44 inference fields, 31 covariance cells and four printed values. Singleton strata fail explicitly. This independent method check leaves the Vietnam design and its unresolved outputs open. |
| MMA-SURVEY | §24.7 pp. 848–853, Vietnam; `vietnam_ex1` / `vietnam_ex2`; [34-block companion inventory](../../examples/mma24p1olscluster/inventory.md) | Partial — [both native source files](../../examples/mma24p1olscluster/native_sources.md), household/individual Table24.3 companion source summaries and household Table24.4 OLS/FE/RE-GLS/RE-ML/Gaussian GEE, pooled-OLS/FE/RE commune bootstraps and individual Table24.6 pooled/native conditional-FE/shared-gamma-RE Poisson inference plus pooled-, conditional-FE and shared-gamma-RE Poisson commune bootstraps independently validated; no complex-survey inference or whole-table/whole-author-RE parity | [Household](../../examples/mma24p1olscluster/README.md): 5,999 source rows/5,006 complete cases/194 communes, IID/HC1/CR1 OLS, 240 R fit and eight post-estimation fields, all source/prediction rows; 42 DTA/author facts. Separate [household FE](../../examples/mma24p1olscluster/household_fe.md) validates all source/prediction rows and 114 full-dummy R quantities, including normalized common-intercept covariance and one singleton; cross-sectional source-row key is not time. Separate [native household RE GLS](../../examples/mma24p1olscluster/household_re_gls.md) checks the same cohort/source/prediction rows and 108 R/plm fit/full-covariance, normal/chi-square and unbalanced Swamy–Arora component/theta quantities; two 179-case singleton fixtures cover positive and truncated-zero unit variance. It is not the author's different RE component convention. The separate [opt-in equal-group-between workflow](../../examples/mma24p1olscluster/household_equal_group_re.md) validates 108 direct R quantities and every source/prediction row on both ASCII and DTA, plus all 14 native DTA coefficient/SE printed author facts; formula/method labels, singleton interior/truncated-zero cases, balanced equivalence and retained-state/failure contracts are tested. Default trace-corrected workflows are unchanged; no general Stata mode is claimed. Separate [household Gaussian RE-ML](../../examples/mma24p1olscluster/household_re_ml.md) validates210 R/nlme joint-information/likelihood quantities and all source/prediction rows on ASCII and precise DTA; interior and full/null boundary controls cover withholding/state. Seven author coefficient points and two SEs match half a printed digit; five coefficient and both component-SD printed SE discrepancies remain unexplained. [Individual](../../examples/mma24p2poiscluster/README.md): 27,766 source rows/27,765 cases/194 communes, model-based/row/commune Poisson, 778 R fit/full-covariance/normal/effect quantities and all source/prediction rows; 65 of 66 DTA/author printed facts match, one historical final-digit discrepancy unresolved. Separate [native individual conditional Poisson FE](../../examples/mma24p2poiscluster/individual_conditional_fe.md): ten slopes, joint-finite selection then exclusion of commune64's 94 all-zero observations, 27,671 people/193 positive-total communes, model-based conditional information/normal95 and LR/Wald chi-square; 179 independent R dummy-GLM/direct-conditional quantities, every source/prediction/exclusion row, and 20 native DTA author coefficient/SE facts. Retained group normalization, singleton/scaling controls, identification/convergence, atomic predictions and export-state failures are tested; no survey or robust/cluster FE covariance. Separate [native individual shared-gamma RE](../../examples/mma24p2poiscluster/individual_gamma_re.md): all27,765 people/194 communes, including the all-zero commune; intercept/ten slopes/ln(alpha), full joint observed covariance/normal95, alpha delta SE/log-Wald CI, slope Wald and alpha=0 pooled-Poisson boundary LR; 236 independent direct-R quantities and all source/marginal-prediction rows on ASCII and DTA, plus 29 native DTA author facts. Singleton/zero-group, row-NB identity/counterexample, scaling/order, bounded boundary/identification/convergence, owned population predictions and atomic source/owner/export-state failures are tested. Separate [individual pooled-Poisson commune bootstrap](../../examples/mma24p2poiscluster/individual_pooled_bootstrap.md): all500 eleven-parameter R QR refits, full covariance/type7 intervals,97,000 Python-oracle draw indices and all27,766 source/27,765 prediction rows checked on ASCII and precise DTA;11 DTA original point facts match the pinned B50 author log. Unbalanced/zero-group, exact count/cluster keys, singular and zero-count replicate failure, retained-state and no-clobber tests are included. Separate [individual conditional-FE commune bootstrap](../../examples/mma24p2poiscluster/individual_conditional_fe_bootstrap.md): sample193 original positive-total groups; all500 ten-slope R conditional-score refits, full covariance/type7 intervals,96,500 Python-oracle draw indices and all27,766 source/27,765 prediction rows checked on ASCII and precise DTA; three synthetic raw-copy dummy-GLM checks include repeated IDs and a singleton. Nine of ten author bootstrap original points match half a digit; the MARRIED final-digit discrepancy versus the author bootstrap, and the author's differing direct-FE rounded value, are documented without widening tolerance. Separate [individual shared-gamma-RE commune bootstrap](../../examples/mma24p2poiscluster/individual_gamma_re_bootstrap.md): retain all194 groups, jointly refit12 parameters for each distinct copy, and independently check all500 R likelihood refits, full covariance/type7 intervals,97,000 Python-oracle draws and all source/prediction rows on ASCII and precise DTA. Three synthetic expanded raw-copy R fits include repeated IDs, zero groups and singletons; merged-ID sensitivity differs materially but is not historical replay. Ten of twelve printed author bootstrap original points match half a digit; two final-digit discrepancies and historic repeated-ID ambiguity remain explicit. Separate [native household Gaussian exchangeable GEE](../../examples/mma24p1olscluster/household_gee.md): RSS/N and pair-weighted Pearson moments, working/uncorrected commune-sandwich normal and chi-square inference, owned marginal predictions;198 dense-R/geeM quantities and all5,999 source/prediction rows on ASCII and DTA, plus16 native DTA author facts. Synthetic positive/negative working correlations, singleton, identification/convergence, atomic predictions, failure-state and export ownership are tested. Separate [household pooled-OLS whole-commune bootstrap](../../examples/mma24p1olscluster/household_ols_bootstrap.md): 500 native-stream refits,94 independent R quantities/full B−1 covariance and type7 intervals, all500 variable replicate sizes, all5,999 source/5,006 prediction rows on ASCII and DTA; seven DTA author original-coefficient facts. The separate [household FE commune bootstrap](../../examples/mma24p1olscluster/household_fe_bootstrap.md) independently verifies500 distinct-copy R QR refits, observation-weighted per-draw intercept normalization, full covariance and97,000 ordered draws, plus all5,999 source/5,006 prediction rows and seven printed original DTA FE coefficients. It uses scaled normal equations with a conservative pivot gate, and the precise DTA CSV round-trips binary64 values; prior household DTA audits used15-digit CSVs. The separate [household RE commune bootstrap](../../examples/mma24p1olscluster/household_re_bootstrap.md) recomputes within/Between variance components and quasi-GLS for every distinct-copy draw; all500 R QR refits/components, full covariance,97,000 exact ordered draws and all source/prediction rows are independently checked on ASCII and precise DTA. Synthetic balanced/unbalanced, zero-truncation and numerical failure/state controls are tested; the bounded SQL uses conservative conditioning and cancellation gates and about1.28 GB peak RSS locally. Historical Stata bootstrap draw/SE/interval parity is not claimed. The separate [household BP LM composition](../../examples/mma24p1olscluster/household_bp_lm.md) validates69 R QR/plm quantities and all source/prediction rows on ASCII/precise DTA, plus balanced/unbalanced-singleton/negative-score controls; its legacy squared-score chi-square1 reference is not one-sided variance inference or the ML boundary LR, and it retains pooled OLS. DTA LM432.7480997699 matches logged432.75. The separate [joint household Hausman workflow](../../examples/mma24p1olscluster/household_hausman.md) validates139 independent R within/full-dummy/quasi-QR quantities and all source/prediction rows on ASCII/precise DTA, including full FE/RE/difference matrices, plus20 printed DTA author facts. DTA chi-square6=17.8864248463,p=.00652238245; separate native covariance scales, parent-scaled SPD-only difference, retained-design/complete-fit verification and balanced/unbalanced-singleton/permutation/rejection controls. Existing scalar Swamy–Arora behavior is unchanged; default multivariate/unbalanced Swamy–Arora, ML/cluster-robust and generalized/rank-reduced comparisons remain unsupported. The separate [native mixed household comparison](../../examples/mma24p1olscluster/household_mixed_report.md) stores PA/FE/equal-group GLS/ML in requested order, validating327 independent R reporting quantities/full covariance matrices and all5999 source/5006 ML prediction rows on ASCII/precise DTA. Explicit GEE working/sandwich selection, normalized FE t versus RE/GEE normal inference, unavailable common R² and actual marginal ML likelihood prevent fabricated comparability; three controls cover negative/positive GEE correlation, singleton and zero/interior ML variance, with no-refit/state/export/forgery/legacy-wire tests. This does not resolve historical ML SE discrepancies or establish whole-Table24.4 parity. The [household variable-wise source summaries](../../examples/mma24p1olscluster/household_descriptives.md) separately validate45 independent R fields/all5999 source and prepared records with per-variable membership, plus45 printed DTA companion-log facts. Outcome N5006 and other source-variable N5999 are not replaced by one joint cohort; HHEXP uses declared DOUBLE EXP rather than historical default float storage. All-missing/singleton/permutation, JSON/text, read-only labels/OLS and export/failure/forgery controls are included. [Compare Table 24.3 across three DTA files](../../examples/mma24p1olscluster/summary.md). Chapter 4 supplies urban residence and schooling years. Six shared fields match uniquely at all 5,999 positions. Four samples, 46 summary rows and all positions checked against R. Household size and total spending still differ. The [individual variable-wise source summaries](../../examples/mma24p2poiscluster/individual_descriptives.md) independently validate60 R fields/all27766 source and prepared records plus333180 available variable/key pairs on ASCII/precise DTA;60 printed DTA log facts also match. Wholly missing27734 remains in the source, per-variable N27765 is not a joint/model filter, and partial/whole missingness, N0/N1, permutation, JSON/text, cached-Poisson/labels and export/failure/forgery controls are tested. The individual age and injury comparisons disagree with the book on both samples. Three medical expenditure measures are unavailable. The author's LNHHEXP alias for lnhhinc supplies none of them. [Table 24.6](../../examples/mma24p2poiscluster/visit_models.md) checks both samples, five covariance matrices per sample, every fitted row and 54 logged z statistics. All 11 pooled coefficients agree by truncation on the first segment. The full sample reproduces the three Ns and integer parts of the negative log likelihoods. Neither sample recovers the printed cluster, FE or RE ratios. MMA-VIETNAM-DISTRIBUTIONS, MMA-VIETNAM-HISTOGRAM and MMA-POOLED-REPORTS cover the companion detail, visits plot and pooled comparison. MMA-PANEL-POISSON-REPORTS checks the joint FE/RE report on both sources. Author inference discrepancies, other GEE workflows, genuine Vietnam design evidence and remaining tables remain required. Neither both companion programs nor the chapter/book are complete. |
| MMA-TRAINING-COMPARISONS | Table 25.4, pp. 891–893, NSW/PSID, `mma25p1treatment.do` | Validated [row HC1 and person clusters, both score codings and both within-bin regressions](../../examples/mma25p1treatment/training.md) | All four printed SEs match. The DID rounds to 2,327 versus 2,326 printed. Original flags plus covariates give 994.98347. The corrected log uses 166 supported trainees and unadjusted differences for 1,562.7274. R checks 19,432 values including direct regressions on 19 bins. No overall stratified SE. The exact original code remains unknown. |
| MMA-TREATMENT-DRDID | Table 25.4 extension on the same earnings pairs | [Paired outcome regression, IPW and doubly robust adjustment](../../examples/mma25p1treatment/drdid.md) with `estat drdid` | 2,675 people, six baseline controls, original NSW/PSID outcomes. Independent R joint moments, perturbed case weights and 600 paired refits. A second 144-person fixture checks all 432 unit influences and 147 ordered draws. ATT estimates are 1,675.06, 3,328.25 and 3,270.26. | New analyses. No printed targets for these specifications. Only 73.17 effective controls. Parallel trends, overlap, causal identification and behavior at the trimming discontinuity remain unverified. No repeated cross-sections or staggered adoption. |
| MMA-TREATMENT-TWFE | Table 25.4, §25.8, 1975 and 1978 NSW/PSID earnings | Validated [common-adoption panel DID](../../examples/mma25p1treatment/did.md) with unit and time effects | 5,350 person-years from the original 2,675 people. Independent R change regression and person scores verify 60 cells including three covariance choices, 16 diagnostics, test, interval and 5,350 slope predictions. A separate 169-row unbalanced fixture checks controls, four dates and all covariance entries against an explicit dummy design. | Same difference in changes of 2,326.505 as the earlier stacked fit. Unit CR1 SE 644.632 differs from stacked CR1 SE 644.752 due to the nested-effect correction. This does not verify parallel trends or reproduce the author SE. Staggered adoption and assignment-level clusters above the individual remain open. |
| MMA-NSW-EARNINGS | Table 25.3 and Figure 25.3, pp. 890–893, `nswpsid` | Validated [two unemployment codings and four overlap panels](../../examples/mma25p1treatment/earnings.md) | 2,675 people, all 26 printed cells and 24 corrected means. Base R verifies both 14-parameter logits, model-based covariance, score ranges and IDs, then local linear fits on 1,244 and 1,325 observations. The SVGs retain 2,569 vertices and 2,052 dots under the strict earnings cutoff. Tied scores use file order. Historical ordering and graphics remain unverified. |
| MMA-TREATMENT | pp. 889–895, NSW/PSID; `nswpsid` | Partial — bounded Table 25.4 comparisons plus selected overlap, weighting, kernel and descriptive matching compositions | [Workflow](../../examples/mma25p1treatment/README.md): 2,675 source people, unadjusted and linear-adjusted HC1 comparisons, before/after and difference-in-differences with person-clustered inference, group means and predictions independently checked against R; observational assumptions and differing historical SEs explicit. Author assignment-logit common-range/20-cell overlap diagnostics and an untrimmed normalized IPW ATT and a distinct overlap-population contrast with estimated-score sandwiches checked against R; the different targets, weight concentration and observational assumptions explicit. The historical unadjusted propensity-stratified point is reproduced with no overall SE and 13 unsupported treated people; source/log discrepancy and sparse cells explicit. A bounded fixed-bandwidth Gaussian kernel comparison and estimated-score/reused-control sandwich are checked against R for a smoothed observed-data target, not claimed as the author output or unbiased ATT. A descriptive nearest-score comparison adds empirical-range selection, exact ties, reuse and matched means, but no SE or author matching reproduction. Valid stratified and nearest-neighbor uncertainty, other matching and remaining analyses remain required |
| MMA-PSBALANCE | §25.8.5, p. 894, Table 25.5 and DW99 companion, `nswpsid` | Validated for DW02 and DW99 score distributions, occupied block rows and balance flags | [Script and reference](../../examples/mma25p2matching/README.md) cover 2,675 ordered rows, two logits and four score partitions. [Eight controlled variants](../../examples/mma25p2matching/distribution.md) recover Table 25.5 under corrected DW02, separate both overlap definitions and explain the DW99 endpoints on p. 894. R verifies model-based information, z inference, 5,350 predictions and all 4,087 comparisons including unavailable tests. The log agrees on 92 score values and 291 rows. DW99 has only six testable score blocks. A malformed source fails before export. Historical logit displays differ in 22 of 186 entries. Matching and causal uncertainty require separate evidence. |
| MMA-PSMATCH | §25.8.5, pp. 893–896, Table 25.6, `nswpsid` | Validated for the 17 source variants' observed comparisons and descriptive fixed-weight arithmetic | [Corrected footnote b](https://cameron.econ.ucdavis.edu/mmabook/mmacorrections.html) excludes the cross-year product. [Program and audit](../../examples/mma25p2matching/matching.md) check 2,675 source rows, three logit designs, two radius weight rules, 26 contrasts and 45,475 unit records against R. Split exact nearest ties equally. The comparison fails with no matches. Of 77 historical numeric entries, 73 agree directly. A separate binary32 probe reproduces three radius differences. DW99 stratification uses 778 controls where the log labels 1,233. Kernel and sparse stratum SEs are absent. [The printed comparison](../../examples/mma25p2matching/printed.md) selects support before learning the stratification cuts. All 24 counts and 12 percentages match. Eleven estimates round to the book. DW99 kernel and four radius SEs differ at nearest-dollar precision. See MMA-PSBOOT for resampling. Valid matching uncertainty and causal identification remain open. |
| MMA-PSSTUDY | §25.8.5, Table 25.7, p. 896 and Dehejia and Wahba (2002) Table 3, `nswpsid` | Validated [observed with-replacement comparisons](../../examples/mma25p2matching/study.md) on the full pool | Supplying the original flags and both earnings squares without a constant, retaining all in-radius links and taking one nearest control otherwise recovers all five differences and counts and 55 weighted means. R checks all four fits, 10,700 probabilities, 19,191 links, 53 contrasts, empty neighborhoods and exact tie choices. The first-row rule is order-sensitive. The historical tie convention and bootstrap draws remain unknown. The authors warn against inference from the printed SEs. |
| MMA-NSW-DML | §25.8 supplement, additional comparison of the 445 NSW experiment participants | [Partial-linear adjustment and split sensitivity](../../examples/mma25p3extra/dml.md) with two cross-fitted Lasso regressions | Eight baseline controls. Five folds, two penalties, two seeds. Independent scikit-learn and statsmodels compare 90 numbers, fold counts and diagnostic tables. The synthetic 137-row exercise verifies every held-out prediction, both intercept conventions, HC1, classical t tests and leakage protection. | No published DML target. Results depend on the scale, penalty and split. Constant additive treatment effects, nuisance accuracy and design assumptions remain substantive requirements. No clustered splits, repeated splits or heterogeneous-effect estimates. |
| MMA-NSW-EXPERIMENT | §25.8 supplement, program header pp. 889–893, `nswre74_treated` and `nswre74_control` | Validated for the 445-person experimental benchmark | [Workflow and audit](../../examples/mma25p3extra/README.md) preserve arm and source row, check the alternate ASCII multiset, compare three sets of summaries, OLS and additional HC1 inference on 443 residual df, the F test, named estimates and fitted means against independent R. All 209 historical entries agree at printed precision. Wrong arms or incomplete data stop before fitting. See MMA-CPS for the observational supplement. |
| MMA-CPS | §25.8 supplement, program header pp. 889–893, `propensity_cps` | Validated for three assignment designs, six score checks and twelve matched comparisons | [Program and audit](../../examples/mma25p3extra/cps.md) check 16,177 DTA rows, opposite indicator definitions in the ASCII file, 255 summaries, 48,531 scores, 619 covariance cells and 194,124 match records against R. Missing income or wrong arm order fails before logit. BI02 fails the Black by zero-earnings comparison in blocks 3 and 7. All 52 matching numbers and 8 blanks agree. A separate iteration diagnostic reconciles 72 logit and 4 probability display differences. See MMA-CPS-BOOT for resampling. Exact historical software behavior remains unverified. |
| MMA-CPS-BOOT | §25.8 supplement, `propensity_cps`, 200 IID draws per design | Validated for seeded descriptive spread and equivalence under DW predictor reordering | [Workflow and audit](../../examples/mma25p3extra/cps_bootstrap.md) check 9,706,200 ordered indices, 603 logits, 2,412 match records, 3,015 differences and 15 distributions. Use the full-sample grid for strata and refitted scores otherwise. A failed draw aborts. The 12 logged point comparisons and printed ratio and normal-reference arithmetic check separately. Historical draws, empirical endpoints and valid matching inference remain unverified. |
| MMA-PSBOOT | §25.8.5, pp. 893–896, Table 25.6, `nswpsid` | Validated for descriptive IID resampling of all 17 variants under the native stream | [The authors flag invalid bootstrap SEs in Tables 25.6–25.7](https://cameron.econ.ucdavis.edu/mmabook/mmacorrections.html). [Program and audit](../../examples/mma25p2matching/bootstrap.md) start with 2,675 rows, refit assignment logits except for carried scores and blocks in strata, and reselect support. Python checks all ordered draws. R checks 603 fits, 3,417 match records, 5,226 differences and 26 summaries. An unidentified refit aborts at its draw. The historical log gives 3,398 usable of 3,400 requested comparisons. Three bootstrap point displays and the DW99 strata count differ. Historical draws and exact empirical intervals are unavailable. No validity claim for nearest-neighbor inference. |

### MMA-DURATION bounded uncensored strike-survival contract and evidence

**Exact source.** March2005 `mma17p1km.do`, §17.2 pp.574–575 and
§17.5.1 pp.581–583; author `strkdur.asc`,566 original rows, positive complete
strike durations1..235 days,141 distinct times,24,691 days at risk. Every spell
is a failure, entry zero, no censoring. GDP is preserved, not conditioned on.
The program calls the printed `sts list` both Table17.2 and Table17.3; the index
uses17.3. That numbering ambiguity remains explicit, not silent book-table parity.

**Native outcome.** [Workflow/reference/audits](../../examples/mma17p1km/README.md)
load/guard the original source, compose grouped risk/event windows, report all
post-event KM ordinates, Greenwood SE/normal-log-log pointwise95% bounds and
Nelson–Aalen cumulative hazard/SE, export original/141-time/283-step CSVs and
render native survival-with-bands and cumulative-hazard step SVGs. Under all
failures KM equals the empirical survivor, NA=sum(d/n) and variance=sum(d/n²),
not -log(KM), instantaneous hazard or regression. Ties are simultaneous with
pre-failure risk sets. At S=0, SE/CI are NULL under the author's convention;
no invented endpoint certainty or simultaneous-band interpretation. No new
production syntax/state/dependencies. Script state ends at the step table;
ordered no-overwrite file effects are not a multi-file transaction.

**Independent evidence.** R4.6.1/survival3.8.6 `survfit` explicit stype1/ctype1,
log-log95%; every1,269 time/risk/event/survival/uncertainty/hazard cell agrees to
1e-11 absolute+1e-10 relative. Pinned original raw/program/log SHA256 checks,
all1,698 source cells/ordinals,1,128 author-log printed facts (exact integers,
half a four-decimal unit for rounded values), all283 step records/1,130 finite
line vertices and actual pixel geometry pass. JSON/text original exports are
byte-identical. First survival556/566; final KM0 and NA6.87144577672354.
Development R/Python are reference tools, not runtime requirements.

**Permanent acceptance.** `tests/mma17_strike_survival_workflow.rs` executes the
actual script on an unsorted8-spell/5-time R control (45 table cells/42 SVG
vertices) plus a3-spell all-tied closed-form endpoint. Four tests include both
CLI modes, source/step/graphic/table corruption and shared-wrong-native/R guards,
invalid/missing/nonfinite durations/keys, every output-collision stopping boundary,
CRLF conversion and failed-conversion/no-overwrite controls. Original data are
not redistributed or replaced by these synthetic controls. Root affected-package
validation passes368 tests across86 current binaries; Clippy/format/diff checks
apply to this script/test-only slice, not full workspace/platform certification.

**Baseline check.** [Parts 2 and 4](../../examples/mma17p1km/baseline.md)
use `stcox dur, failure(failed) kp` with no regressors. The author reports
zero slope degrees of freedom. `kpsurvival` reproduces the product-limit mean
0.493014, while exp(−H) averages 0.496553. Spell-weighted cumulative H and
failure jumps average 1.000000 and 0.034519. All three pairs reproduce the
printed correlations and 30 summary cells. R `survfit` and `coxph` confirm
the partial likelihood, 1,128 knot fields, 10,188 spell fields, 35 summaries,
1,415 step cells and 1,698 SVG coordinates. Before a failure, the right-continuous
curve holds its preceding value. Terminal KM uncertainty stays undefined.

**Remaining.** The two step graphs do not establish historical WMF layout
or confidence-band defaults. General declarations, delayed entry, other
truncation and censoring and remaining Chapters 17–19 illustrations stay open.
The separate artificial right-censoring example is validated below.

### MMA-DURATION-CENSOR bounded artificial right-censoring evidence

**Exact source/sample.** March2005 `mma17p2kmextra.do`, §17.5.1 pp.581–582,
Table17.2-associated author-program KM/NA portions. Explicit `input duration
failed`:80 original spells,40 failures/40 censored exits,3170 days at risk,
entry zero,9 distinct exit times10..50. Program prose calls32 exits at45 failures
and26 at50 censored; executable flags and printed output unambiguously specify
32 censored then26 failures. Follow that executed sample, not the prose. Source
is artificial, not an empirical-regression substitute or replacement RNG.

**Delivered workflow.** [Source/commands/reference notes](../../examples/mma17p2kmextra/README.md)
extract/validate the original input, guard positive complete times/exact0/1 flags/
keys/nonzero failure count, compute simultaneous tied failure risk sets including
same-time censored exits, and carry estimates across censor-only times. Native
CSV/table/step-SVG outputs include KM product(1-d/n), Greenwood SE/log-log95%
pointwise bounds, NA sum(d/n)/SE from sum(d/n²) and positive log-Wald95% bounds.
Initial S1/bounds1 and H0/bounds0 follow computational conventions; final S0 has
undefined KM SE/CI per author table while NA stays finite. Independent,
noninformative right-censoring and independent spells are interpretation
assumptions, not causal guarantees. A last censored observation does not force
S0 or identify a follow-up tail. No production code/dependency/new syntax/state.
Native step graphs are added reporting: author's graph calls were commented out.

**Independent evidence.** R4.6.1/survival3.8.6 explicit stype1/ctype1/log-log95
and all-time summary supplies KM/NA/SE; base-R qnorm and package NA/SE independently
supply log-Wald NA intervals. All108 numerical table cells,240 source cells/ordinals,
144 printed facts across both author tables, six manual first-three-time gates,
19 step records and112 finite actual SVG line vertices/pixel coordinates pass.
Pinned raw program/log SHA256 ensures exact original asset identity. JSON/text
original artifacts are byte-identical. R tolerance1e-11 absolute+1e-10 relative;
printed values use only half a four-decimal unit; integers/NULLs exact. At45:
S=.817132703272671;26 failures at50 yield S0 and H1.195635788487073.

**Permanent acceptance/checks.** Four `mma17_censored_survival_workflow` tests run
the actual script against a separate6-spell/5-time R control with an initial
censor, an event/censor tie and nonzero censored tail (60 cells/66 vertices),
plus terminal all-fail closed-form inference. They cover invalid/empty/missing/
nonbinary/no-failure/oversized inputs, every output collision, atomic strict
CRLF/repeated-block extraction, source/steps/table/actual-geometry corruption
and shared wrong native/R survival. Reused SVG audit extraction is protected by
all four original strike tests and the original566-row source audit.8 focused
tests pass; current root coverage372 tests/87 artifacts is reconciled from85
unchanged passing hashes and two current focused targets. Root all-target Clippy,
changed Rust formatting and diff checks pass; no unaffected non-root workspace/
doctest rerun, hosted Actions or cross-platform/release certification is claimed.

**Direct risk tables.** [Native `sts list` and `sts gen`](../../examples/mma17p2kmextra/sts.md)
check the same 80 rows against the printed tables and R. The four
censor-only times have zero jumps. In separate synthetic evidence, the
grouped and pooled 90% references cover 18 exit rows and 162 fields
with staggered entry. Grouping is fixed per subject. A nonterminal
failure prevents new first-event output and preserves retained fits.

**Declaration replay.** [Native roles and checks](../../examples/mma17p2kmextra/declared.md)
use the source's `stset` expression and `stcox, kp`. The 80 rows contribute
five distinct failure times. Predictions including limits and martingale
residuals agree with R and direct arithmetic at all nine exit times.

**Original SQL workflow limits.** At most4999 distinct times to fit existing SVG bounds; zero observed
failures rejected rather than silently accepted as an identified hazard analysis.
Ordered no-overwrite script effects are not a multi-file transaction. The SQL
script excludes retained fits, delayed entry/left/interval censoring/
truncation, weights/groups/regression/Cox/parametric models or simultaneous bands.
This validates the exact artificial author-program workflow, not separate printed
book-page transcription or complete survival-family/empirical coverage.

### MMA-DURATION-EXP bounded empirical exponential regression evidence

**Exact source/design.** March2005 `mma17p4duration.do`, §17.11 pp.603–608,
Table17.8 exponential column, original `ema1996.dta`:3343 complete single-record
spells,1073 full-time events,20887 two-week intervals at risk, recorded times1..28
modeled as exact continuous times. All40 author regressors plus intercept,
including UI×replacement/disregard interactions and stateur. The author's42-field
ASCII export omits stateur and rounds values: do NOT silently fit that reduced
model. DTA developmental conversion preserves43 raw numeric fields/ordinals;
all102 rows whose four status flags are zero remain censor1=0, not dropped or
assigned an invented status. Original source/log/DTA/ASCII SHA256 pinned.

**Native workflow.** [Commands/reference/source caveats](../../examples/mma17p4duration/README.md)
load guarded numeric CSV, fit existing `poisson censor1 xvars,
offset(log_spell) robust`, project observed integrated hazard/log H plus coupled
UI0/UI1 points, restore all original fields, export62 columns and report grouped
score balances. Exponential cause-specific density is sum[d Xbeta - t exp(Xbeta)];
adding the fixed sum[d log t] yields native Poisson/Stata-normalized LL for binary
d. This is exact likelihood algebra, NOT an assumed Poisson count DGP. Full
observed-information independent-spell sandwich uses N/(N-1), normal95 and40-df
robust slope Wald. R exponential AFT beta maps by global negation, covariance
unchanged; no nuisance scale fit. Robust LR reference p-values remain withheld.
Native Pearson/deviance/count-probability/margins labels are not survival adequacy
or interaction-effect methods. No new production dependency, syntax or estimator
state family; source DTA IO is a development bridge, not native application IO.

**Interpretation.** censor1=1 full-time re-employment; other exits, including
part-time/unknown-status jobs and all-zero statuses, are non-events for this cause.
Net exp(-hazard*t)/mean1/hazard are not observed all-cause joblessness survival,
full-time cumulative incidence or mean return time under competing exits. No
latent-competing-risk independence is asserted; independent external censoring,
independent spells and constant-hazard assumptions still matter. UI filing
associations/conditional projections are not causal; UI and both interactions
must change together. Horizon10 is20 calendar weeks. Source labels/types are
not advertised as native DTA metadata.

**Independent evidence.** R4.6.1/survival3.8.6 exponential robust `survreg`,
foreign0.8.91 original DTA read, explicit covariance correction/sign and
likelihood conventions:1936 gates including all1681 full covariance entries,
207266 source/design/projection cells,147092 EXACT original hex-valued cells/
ordinals, all140406 rounded ASCII fields and262 author printed quantities
including14 compact Table17.8 coefficient/z cells pass. Ordinary numerical
checks1e-9 absolute+1e-8 relative; positive tails1e-300+1e-8 relative; exact source
hex has no tolerance, printed values only half a last unit. Standard-library
self-check reconstructs information/inverse/sandwich, normal CIs/tails, full-rank
Wald/even-df gamma tail, full/null density/normalized LL and every point. Source
score bound1e-9/inverse identity1e-8; no comparison-only covariance or zero-tail
acceptance. Native normalized LL−2700.6902704985096 vs density LL−3946.5806305218698;
Wald565.2369454886683(df40,p≈6.0003899929e-94). JSON/text exports byte-identical.

**Failure and regression evidence.** Four actual-script tests in
`mma17_exponential_duration_workflow` use a separate400-row/full-design R control
(1936 gates/24800 cells), both CLI modes, all-zero statuses/source restoration,
duration-unit rescaling, invalid/missing/absent-stateur/overlap/zero-event/rank
failures and file collision. Shared wrong native/R covariance, normal/Wald zero
tails and projections are rejected by independent algebra. Four original-DTA
conversion failure cases preserve file hashes and publish no partial output.
Initial guard incorrectly demanded exhaustive status membership; source inspection
resolved this, and all-zero acceptance is now permanent. R decimal parsing can
shift1ULP; exact17-digit output/source-hex audits resolve that IO artifact without
weakening numerical tolerances. Full current root scope376 tests/88 artifacts
reconciles86 unchanged passing hashes plus two current focused targets. Root
all-target Clippy, changed Rust format/diff pass; unaffected non-root/doctests
not rerun, no hosted Actions/platform/release certification claimed.

**Scope.** This evidence covers the offset composition of the
author-program exponential column. Separate workflows cover
[declared survival data](../../examples/mma17p2kmextra/declared.md),
[native exponential](../../examples/mma17p4duration/native_exponential.md),
[Weibull](../../examples/mma17p4duration/weibull.md),
[Gompertz](../../examples/mma17p4duration/gompertz.md) and
[Cox](../../examples/mma17p4duration/cox.md) regression. Interpreting UI
effects causally requires additional assumptions. The empirical score
balances do not test the exponential specification. The offset workflow
does not validate printed-book transcription, prediction uncertainty,
survey weighting or Table 17.9.

### MMA-CHOICE bounded MNL contract and evidence

The March2005 author `mma15p1mnl.do` executable section identifies Table15.2,
p.493 (the overview's Table15.1 is a typo). Its `mlogit mode ydiv1000,
basecategory(1)` uses all1,182 original `Nldata.asc` people, income/1000 and an
intercept, beach1 as reference; pier2/private3/charter4 counts are178/418/452,
with134 beach observations. Reuse the [16-field token-stream converter](../../examples/mma14p1binary/nldata_to_csv.awk),
preserve source IDs/order, and make no stochastic preparation or sample filter.
The [development R/nnet reference](../../examples/mma15p1mnl/reference_mlogit.R)
covers the full joint model-based Fisher covariance, normal95 coefficient
inference, scalar category probabilities/indices and conditional-X continuous
AME/delta inference. The author p494 finite-difference averages and at-means
`mfx` must not be silently equated with analytic AMEs or their uncertainty.

The [native workflow and audit](../../examples/mma15p1mnl/README.md) verify107
independent-R scalar quantities, all21,276 source/design cells,4,728 category
probabilities and4,728 indices; additional synthetic references cover376
quantities, two predictors, no-intercept and nonlowest-base covariance/effect
invariants. Retained-state/current-row and exact-DECIMAL/failure contracts have
focused executable tests. Native historical coefficients/SEs agree within1e-6,
not every printed SE digit; author finite-difference versus analytic AME
differences remain explicitly separated. Their individual float-storage versus
optimizer contributions have not been isolated. That MNL-only evidence makes no
conditional/nested, alternative-specific, robust/cluster, factor/discrete-change,
IIA-test, whole-table/program or completed Chapter15 claim; the separately
validated conditional price/catch analysis follows below.

### MMA-CL bounded conditional-choice contract and evidence

The [native script/audit](../../examples/mma15p1mnl/README.md#conditional-logit-table152-cl-column-and-section2b-point-contrasts)
targets the same author's section2/Table15.2 CL column: all1,182 people × four
explicitly keyed alternatives =4,728 long rows, exactly one chosen row per person,
alternative-specific price/catch and no common intercept or alternative constants.
Original IDs/order, original choice flags versus mode and every price/catch input
are bound directly to the hashed source tokens in both native/R exports.

- **Sample/identity:** exact numeric/text/boolean groups; unique group/alternative
  pairs and the same2..16 exact integer alternative codes are validated before
  missingness. One missing/nonfinite outcome/predictor excludes the whole set;
  finite exact0/1/chosen-count errors are enforced on retained complete sets.
  DECIMAL keys/codes/outcomes are not rounded through f64 for identity/domain.
- **Inference:** independent unit is the decision, not the alternative row.
  Unweighted conditional MLE has full joint inverse conditional Fisher covariance,
  correction1, asymptotic normal95, equal-probability null, LR chi-square(K) and
  McFadden R². Explicit rank/separation/nonconvergence failure, no ridge or
  pseudoinverse. Bounds and covariance/sample metadata are in `help clogit`.
- **Usable interpretation/report:** SQL long preparation and `isid` guard, fit,
  baseline and eight current-set predictions, restored baseline inputs, grouped
  mean substitution contrasts, terminal/CLI-v1 and CSV. Current outcomes are
  unused; new group IDs are allowed but the complete retained alternative universe
  is required. Missing current predictors NULL the entire set. Failed fits clear
  inference without data mutation; failed predictions preserve data/cache.
- **Independent evidence:** R4.6.1/survival3.8.6 exact single-event conditional
  likelihood supplies coefficients/full2×2 covariance; Cox expected counts also
  match normalized original-set probabilities. All61 quantities agree at1e-9
  absolute and42,552 probabilities at1e-10. Observed maxima: coefficient1.45e-15,
  covariance3.30e-17, likelihood6.83e-13, price/catch contrasts1.09e-15/7.47e-15,
  probabilities1.45e-15. Altering both exported preparations identically is
  rejected by original-token binding, not accepted as mutual agreement.
- **Independent small cases/failures:** closed-form2/3/4-alternative MLE and full
  covariance, binary reduction, within-set common shifts, row/group permutations,
  independent-decision replication covariance halving, exact DECIMAL identity,
  whole-set exclusion precedence, stale-inference clearing and atomic prediction/
  export regression tests. These are bounded evidence, not platform certification.

Section2B price+1 uses100*deltaP; catch+.001 uses1000*deltaP. These are model point
contrasts, **not** analytic AMEs, causal effects or delta-method intervals. Both
inputs are restored before export, unlike the author's final extra catch+.001
restore after computing its last prediction. Native float64 contrasts are not
claimed identical to Stata8 float-storage digits; those differences remain
unisolated. Historical coefficient/SE comparison separately agrees within1e-6
and likelihood within four-decimal rounding, not every printed digit.

Ragged availability, multiple-success matched sets, weights/robust/cluster/survey,
automatic factors, IIA tests, effects uncertainty, named reports/general restrictions
and remaining nested/other illustrated analyses remain required work; the combined
fixed-coefficient analysis is separately validated below.
No whole-table/program or completed Chapter15 coverage is claimed.

### MMA-COMBINED bounded fixed-utility contract and evidence

The [native script/audit](../../examples/mma15p1mnl/README.md#combined-fixed-coefficient-utility-table152-final-column)
targets `mma15p1mnl.do` section4's eight-column Table15.2 p.493 combined fit,
not the preceding five-column exploratory specification. All1,182 original people/
four alternatives remain: `p q dummy2 dummy3 dummy4 d2y d3y d4y`, income/1000,
beach alternative-constant/income normalization and no common intercept. This is
fixed-coefficient utility, **not random-coefficients mixed logit**. Existing
numeric-design/kernel capabilities execute it; no new estimator/parser/factor
framework is introduced.

- **Inference:** full joint8×8 inverse conditional Fisher sum over independent
  decisions, correction1, asymptotic normal95; uniform zero-all-eight null,
  LR chi-square(8), McFadden R². Same balanced-set, whole-set exclusion,
  rank/convergence and current-prediction contracts as the conditional core.
- **Encoding:** author section3's six numeric dummy/income columns reproduce
  ordinary MNL's full coefficients/covariance/likelihood/probabilities after
  parameter permutation, but **nulls/LR DF differ**: conditional zero-all-six
  uniform null/df6 versus ordinary MNL estimated shares/three zero income slopes.
  Their omnibus tests/pseudo R² must not be equated as model comparisons.
- **Native interpretation/report:** source ID and mode-versus-four-flag guards
  before any fit, explicit long preparation/pair guard, three model fits,
  probabilities, design-aware +$1,000 income and charter-price+1/catch+.001 point
  scenarios, restored scalar/interaction/price/catch inputs, four-row terminal
  summaries and CSV/CLI-v1. All three income interactions change together;
  changing only raw income is not prediction design maintenance. These extra
  scenarios are not published effects, analytic AMEs, causal estimates or CIs.
- **Independent evidence:** R4.6.1/survival3.8.6 validates218 quantities, all100
  covariance entries across six/eight-column fits and28,368 probabilities, with
  exact source IDs/order/flags/price/catch/income/interaction/baseline binding.
  Absolute scalar tolerance1e-9, probability1e-10, positive p-value relative1e-9.
  Combined observed maxima: coefficient3.85e-14, covariance3.34e-15,
  likelihood9.10e-13; income/price/catch contrasts5.87e-16/1.12e-15/1.03e-14.
  Probability max1.65e-14. Native/R tolerances were not widened: R write.csv's
  computed-income rounding was fixed by explicit17-digit export strings.
  Historical combined coefficients/SEs separately agree within1e-6 and likelihood
  four-decimal rounding; storage/optimizer contributions remain unisolated.
- **Inspectability/failure:**138-decision, three-income-cell, four-alternative
  full-rank fixture has exact log-odds coefficients and scenario probabilities;
  CLI tests check full MNL covariance permutation, distinct nulls, all joint
  interaction changes/restores and native mean contrasts. Duplicate source IDs
  and inconsistent flags fail before any fit/export, original input bytes remain
  unchanged, and export collisions preserve previously written files.

All three principal Table15.2 coefficient columns now have explicit source-audited
workflows. This is not one formatted whole-table report, every exploratory fit
in the author program, historical float-digit parity or completed Chapter15.
Nested/other choice illustrations, IIA diagnostics, broader availability, effects
uncertainty, weights/robust/cluster/survey and automatic design/reporting remain.

### MMA-NESTED bounded non-normalized contract and evidence

[PR324](https://github.com/SaehwanPark/tabdat-explore-rs/pull/324) implements
§15.6.3 p.511, author `mma15p2gev.do` sections2A–C, not a new coefficient column
of Table15.2. Same1,182 people/4,728 long rows; shore={beach1,pier2},
boat={private3,charter4}; lower utility `p q`, upper shore constant/income/1000.
The authors explicitly identify Stata8's **earlier non-normalized** variant,
not the preferred normalization. Native support requires explicit
`nonnormalized` opt-in; a preferred RUM-normalized estimator remains separate
required work, not silently substituted or excluded.

For nest m, conditional probabilities normalize `exp(xβ)` within the nest;
upper utility is `zγ + λ_m*logsumexp(xβ)`, with positive free λ. Unlike preferred
common-utility normalization, case-common shifts of lower utility do NOT cancel
when λ differs. Full fitting must retain those levels rather than reusing the
conditional core's within-case baseline differences. Upper predictors must be
constant within each retained case/nest. First native scope is exactly two nests,
at least two alternatives each, balanced exact structural keys/maps, whole-set
finite exclusion and atomic current-set prediction. No automatic intercept.

The [development reference](../../examples/mma15p1mnl/reference_nested.R) executes
R4.6.1/mlogit2.0.0's `unscaled=TRUE` model and a separately automatically
first/second-differentiated scalar likelihood. It verifies package likelihood,
fresh score and probabilities at identical parameters, then tightly refines the
stationary point using exact observed information. Default package OPG covariance
and loose function-value convergence are not substituted. The R utility-level
shore coefficients require multiplying by λ_shore to obtain the top-level
parameterization. The [native script](../../examples/mma15p1mnl/nested.td) and
[source-bound checker](../../examples/mma15p1mnl/check_nested.py) now compare all149
quantities,52 covariance entries across restricted/full fits and23,640
probabilities, including exact original design/restores and native displayed means.

Reference log likelihood is−1180.0125384828, positive IVs32.1725778578 /
15.0747565917 (observed SEs29.9971412397 /14.0098795481). The λ=1 conditional
restriction has LL−1252.71104268689, LR145.397008408188, chi-square2 p≈2.676e-32.
Fitted IVs violate the RUM bounds; higher likelihood is not a consistency claim.
Planned covariance is full joint observed-Hessian inverse/correction1; normal
slope tests use zero, IV diagnostics explicitly use **one**, not the excluded
zero-scale boundary. No regular uniform-null omnibus χ² with unidentified IVs.

Historical Stata8 reports LL−1180.0156 and IVs29.98591/14.06438, not the tightly
stationary result. Explicit float32 input/generated-income replay still yields
stationary IVs≈32.172579/15.074757 and LL−1180.0125377643: float storage alone
is not the whole explanation. No tolerance or historical-digit claim is widened
to erase this difference. LIMDEP reports LL−1180.013 with yet another top/utility
coefficient parameterization. Preferred normalized fitting on these restricted
covariates instead showed a divergent shore scale/singular information; that
failed probe is not a validated alternative fit.

The pure Rust kernel now fits positive scales from two deterministic starts,
retains raw lower-utility levels, uses full observed information (expected Fisher
only as an optimization fallback), and requires local scale identification at
the λ=1 restriction before assigning a regular LR reference. A704-decision
exact-count fixture identifies all six parameters in closed form;116 independent
R scalar/covariance/restriction checks plus analytic-derivative finite differences,
permutations, replication, prediction/constancy/map and failure checks pass.
A direct kernel probe on the R-prepared original design also matches149 source
quantities/23,640 probabilities: coefficient max1.54e-10, covariance3.99e-8
(on large weak-IV variances), source LL5.01e-12 and probability1.20e-11.
New nested scalar checks use1e-9 absolute +1e-8 relative and positive-tail
relative1e-8; covariance scaling matters for these weakly identified natural
IVs. Existing standalone MNL/CL gates are unchanged. The new nested-workflow
positive-tail1e-8 contract includes its four-slope restriction: native~1e-11
slope stopping differences amplify to1.82e-9 relative at p=4.42e-56, with tails
matching independent `math.erfc` at native z. The independent derivative check
confirms the restricted package point is already stationary (zero refinement
shift), not an optimizer-cache substitution.

Native wiring includes explicit `nonnormalized` syntax, raw structural-key/map
validation before whole-set exclusion, owned retained state, atomic current-set
prediction, terminal/CLI-v1 inference metadata and help/discovery.89 scoped tests
cover parser/runtime, conditional-reader regressions, reporting, synthetic native
script/text/JSON, the actual book script, closed-form704-person joint scenarios/
restores/displays, source guards before fitting, input/export preservation and
boundary/discovery contracts. Original-data native comparison maxima are
coefficient1.53e-10, covariance3.98e-8, LL3.41e-12, probability1.20e-11;
income/price/catch contrasts1.40e-15/1.12e-13/1.08e-13. A fresh original native
text run produces byte-identical CSVs without changing input. Shared native/R
design corruption and a fake zero LR p-value are rejected. This bounded evidence
does not complete preferred normalization, historical Stata8 parity, effects
uncertainty or the remaining Chapter15 inventory.

### MMA-NESTED-NORMALIZED-COMMON bounded contract and evidence

This slice implements a **separately labelled normalized common-scale
extension** of §15.6.3's source design, not reproduction of the author's earlier
Stata8 fit or implementation of unrestricted preferred nest-specific scales.
Same original1,182 people/4,728 rows, shore={beach1,pier2}, boat={private3,charter4},
lower `p q`, upper `dshore dshorey` with income/1000. A single positive λ is shared
by both nests: conditional probabilities normalize `exp(xβ/λ)` and upper utility
is `zγ + λ*logsumexp(xβ/λ)`. Unlike the earlier variant, case-common lower shifts
cancel. Explicit syntax is `nlogit ... normalized common`; existing
`nonnormalized` behavior must remain unchanged.

Inference: inverse full joint observed information/correction1, G decision
units and normal95; shared-scale normal diagnostic tests1, not zero. Re-estimated
λ=1 conditional restriction has LR chi-square1 only after local identification.
No unidentified uniform-null omnibus or composite RUM-consistency test. Positive
scale estimation is unconstrained above1; descriptive `(0,1]` violations must be
reported, not called RUM-consistent or silently clipped. Existing structural/
whole-set missingness/current-prediction atomicity contracts remain required.

The [development reference](../../examples/mma15p1mnl/reference_normalized_common.R)
checks R4.6.1/mlogit2.0.0 `unscaled=FALSE, un.nest.el=TRUE` fresh likelihood, score
and probabilities against independent base-R `deriv3`, Newton stationarity and
observed information; survival3.8.6 supplies the λ=1 restriction. It emits131
quantities including41 covariance entries across four/five-parameter fits and
23,640 probabilities. Stationary LL−1211.53537250817, common λ25.009343096962,
observed SE50.033049627836, independence LR82.351340357452 and chi-square1
p1.1392419190882e-19. This real-data fit **violates RUM bounds**, even under the
preferred utility normalization; the model must disclose that distinction.
Package default OPG/scale-zero tests are not adopted. New-family scalar tolerance is1e-9
absolute +1e-8 relative, positive tails relative1e-8 and probabilities absolute
1e-10; standalone MNL/CL/non-normalized gates remain unchanged.

Acceptance contract:

1. A900-decision exact-count fixture identifies β=(ln2,ln3), upper γ=(ln2,ln3)
   and shared λ=.5, including full observed covariance/inference against R.
   Three covariate cells use shore weights9/16 and boat weights multiplied by
   k² for k=2,3,1; shore nest odds multiply2*3^income, income0/1. The true shared
   scale is inside RUM bounds; it is not validated only on the violating source.
2. λ=1 reduces to the conditional model; common lower shifts cancel; permutations,
   independent-decision replication, retained provenance and rank/iteration/
   restriction-identification failures preserve statistical contracts.
3. The actual source script guards IDs/flags before fit, audits all131 quantities/
   41 covariances/23,640 keyed probabilities, jointly updates income, restores
   design, displays means and preserves inputs/existing exports.
4. Native exact structural keys/maps before exclusion, whole-set NULL prediction,
   upper constancy, failed-fit clearing and prediction rollback are exercised;
   old non-normalized/parser/CLI contracts stay covered. No weights, robust/
   cluster/survey, richer trees, general tests/reports or effects uncertainty.

The [exact-count R fixture](../../crates/tabdat-stats/tests/fixtures/normalized_common_choice_reference.R)
now independently checks all six empirical cell distributions, zero score and
positive observed information at the five known natural parameters, plus99
coefficient/covariance/restriction quantities (41 covariance entries). Chosen
counts are216/384/108/192. Native kernel and actual-script tests independently consume those99 quantities.

The implementation reuses the existing earlier-variant case
likelihood with **equal** logged nest scales and internal lower coefficients
b_tilde=β/λ. Project its two scale score/Hessian coordinates onto one common
coordinate, checking identification of that projected system at λ=1 (not the
unrestricted two-scale system). Return natural β=λ*b_tilde, unchanged upper γ,
and λ=exp(eta). Full covariance must use the complete Jacobian, including lower
coefficient derivatives with respect to eta; multiplying only standard errors
would lose coefficient/scale cross terms. Case-common centering is safe in this
common-scale normalized fit, not in the existing free-scale earlier variant.
This equivalence avoids a second independently maintained derivative engine.

The native pure kernel and complete-set prediction are now implemented in
`tabdat-stats`, retaining the old non-normalized input name as a compatibility
alias for the shared design. Eight new numerical/shape/provenance/failure tests,
five existing earlier-variant tests and the existing away-from-MLE analytic
derivative test pass. A source **pure-kernel probe, not the CLI**, passes all131
quantities/41 covariance entries/23,640 keyed probabilities. Maximum original
coefficient error1.73e-11, covariance error4.43e-7 (weak natural-scale variance,
within the predeclared relative gate), LL5.01e-12 and probability1.20e-11;
income/price/catch contrast errors4.17e-17/7.44e-15/6.65e-15. Both starts converge,
source score bound1.17e-15 and step7.63e-14. Native λ25.0093430969551 and observed
SE50.0330496234127 diagnose the same RUM-bound violation.

The explicit native mode now owns raw retained state, predicts current complete
sets atomically, and reports a separate CLI-v1 `NormalizedCommonNestedLogitResult`/
terminal result with the RUM-bound warning. Three parser and nine runtime cases
cover both modes and failure-state boundaries. One initial test incorrectly
assumed named-model storage supported this family; it was corrected to verify the
existing explicit rejection/preservation boundary, not to expand that subsystem.

The actual source CLI run passes131 quantities/41 covariance entries/23,640
probabilities with source-input preservation. Two actual-script tests fit900
known decisions, consume99 R quantities and check current scenarios, restores,
displays, source guards and input/export collisions. Fresh explicit `--text`
execution yields byte-identical exports and the expected warning/LR df1. Shared
native/R design corruption and mutually zeroed native/R LR p-values are rejected
by the source-hash and independent-tail checks. Initial text validation omitted
`--text` and incorrectly expected batch-default output; explicit text and the
public terminal formatter both pass without changing quiet batch behavior.

Current workspace/all-target evidence verifies1,469 passed and2 pre-existing
ignored across253 executables, with every current executable SHA256 checked.
The original broad run failed one obsolete schema expectation that required the
old mode individually; the corrected two-test schema/legacy JSON/text/help target
passes, combined explicitly with252 successful broad artifacts, not misreported
as a clean original run. Full-workspace all-target Clippy and current root Clippy
pass with warnings denied; format/diff checks pass and workspace doctests succeed
with zero cases. No CI checks are available. These bounded local checks do not
complete unrestricted preferred scales, Chapter15 or platform certification.
Independent nest scales and remaining work stay required.

### MMA-NESTED-SOURCE-AUDIT bounded reference audit and evidence

Before offering unrestricted preferred nest-specific inference on the fishing
source, audit the exact same1,182 decisions/4,728 rows and lower `p q`, upper
`dshore dshorey` design. This does not add native estimator syntax or replace the
published earlier variant/common-scale extension. Existing numerical gates stay
unchanged; no unresolved entry is counted complete or excluded.

Acceptance/failure cases:

1. Bind the original source/data hashes and both author Stata8/LIMDEP programs;
   distinguish raw lower features from upper utilities and their normalization.
2. Check a stable preferred likelihood/score against fresh R/mlogit evaluations
   at finite positive nest scales, with independent symbolic derivatives where
   applicable. Audit the reciprocal-scale limit rather than treating a nearly
   singular, large-scale optimizer printout as a finite regular MLE.
3. Profile the source shore scale with multiple deterministic starts and validate
   interior stationarity/full observed information before any covariance claim.
   Boundary/failed/unresolved profiles do not supply ordinary unrestricted Wald
   or LR inference, global-maximum proofs, or an approved exclusion.
4. Audit the earlier published Stata8 point and author LIMDEP parameterization
   against explicit likelihood/score/curvature, including source preparation
   precision. Keep published output, a stationary reference and an inferred
   historical-software mechanism distinct; do not invent a cause or widen gates.

The [source/boundary audit](../../examples/mma15p1mnl/README.md#nested-choice-source-and-boundary-audit)
now emits/checks1068 diagnostics. Fresh mlogit2.0.0 controls at four finite positive
scale points agree with the centered reciprocal-scale likelihood/full score and
probabilities. Eleven deterministic starts reach the diagnostic closure
`ks=0,kb≈.0538106827551`, LL−1211.43655668914; the derivative into positive shore
reciprocal scale is−2.09714424048. Independent base-R `deriv3` validates value/full
score and positive five-free-direction observed curvature in the declared
numerical coordinates. Twelve profiles/three starts each retain possible active
boat bounds. Raw L-BFGS code52 remains visible; separate observed-Newton polishing,
positive free curvature, score/step and active-bound KKT checks certify the
reported candidates. Three Hessian step sizes provide derivative sensitivity.
This is a local boundary/profile diagnosis, **not a global proof or finite
positive-scale unrestricted MLE**. No ordinary boundary covariance/LR is emitted;
regular native unrestricted preferred fitting remains required.

The original Stata printed point reproduces its printed likelihood but has mean
scaled score≈1.31e-4 and scaled Newton step≈.658, versus the double stationary
control≈3.50e-14/5.92e-12. The64 rounding vertices under each of float64/explicit
float32 preparation remain nonstationary; this is sensitivity evidence, not a
certificate over every interior rounding-box point. Float32 holds the double
parameters fixed against changed inputs, not a re-fit. Source logs show236
iterations/33 BFGS resets; the exact proprietary stopping mechanism is not claimed.
LIMDEP's raw lower `dshorey=1-(d3y+d4y)` maps through
`gamma0=lambda_s*delta_shore+(lambda_s-lambda_b)*delta_y` and
`gammay=lambda_b*delta_y`; its printed point reproduces the stationary likelihood
and nearby parameters, not preferred-normalized or printed-SE parity.

The checker binds all five original source/data hashes and prepared tokens,
parses original printed points and independently recomputes boundary/historical
likelihoods/scores and128 rounding vertices. Corruption testing exposed a missing
stationary-control acceptance gate: coherent nonstationary control metadata could
pass agreement checks. Both layers now require the double control's score/step
below1e-10 and positive information; the float32 sensitivity control is not
mislabelled stationary. Fresh R/reference/checker and all eight permanent
corruption regressions, including standalone R rejection with no partial output,
pass while preserving nine original inputs. One independent read-only review
confirmed that finding; its targeted follow-up confirms resolution, with execution
performed by the parent rather than the reviewer. Python syntax/diff checks pass.
No Rust/native behavior changed or full-workspace rerun was needed; this is not
CI/platform certification, new native capability or an approved exclusion.

### Figure 16.1

**MMA-CONDITIONAL-MEANS, §16.2.1.** The [native workflow](../../examples/mma16p1tobit/figure.md)
evaluates the true latent, truncated and censored means at each of 200
simulated log wages in `mma16p1tobit.do`. The latent slope is 1000, intercept
−2500 and Gaussian scale 1000. No parameters are estimated. Reproduce the
two sequential uniform blocks from seed 10101 and store simulated values
through binary32. Base R verifies 400 normal draws and 2,600 cells including
70 missing truncated values. The original export agrees on all 1,200 fields
to displayed precision. Both logged summaries agree on all 95 values. The
independent coordinate check covers 200 source-order points and 600 ordered
curve vertices. A bad seed stops before artifact publication. ASCII-based
estimation evidence below still uses the published text directly.

### MMA-CENSORED-REPORTS

The [original program comparison](../../examples/mma16p1tobit/comparisons.md)
fits the 200-row simulation sorted by log wage. The selected outcome sample
has 130 rows. Latent, censored and truncated OLS slopes are 1,010.39,
611.81 and 442.63. The manual second stage treats an estimated Mills
ratio as fixed. Its classical and HC1 slope SEs are 418.24 and 379.17.
The corrected two-step SE is 425.00. No variable is excluded, and the
log wage to Mills correlation is −0.9745. The scale ratio in the Tobit
table is descriptive.

Independent R checks cover all eight named reports, ordered membership,
joint Tobit and separate two-step covariance, 2,600 new prediction and
generated values and 17 diagnostics. All compact entries agree at printed
precision. Detailed checks agree on 104 of 144. A separate previous-iteration
information probe with one additional probit coefficient step recovers
the corrected selection display. Two OLS interval endpoints still differ.
The historical Tobit t intervals admit 199 df at their printed precision.
Native inference uses a normal reference and two historical SEs differ.

### MMA-CLAD

**§16.9.3, p. 565.** The [comparison and independent checks](../../examples/mma16p1tobit/clad.md)
start with the 200 original simulated observations sorted by log wage.
Seventy are left-censored. The Gaussian benchmark slope is 956.488.
R quantreg certifies both sequences of seven median regressions, their
final membership, all 200 bootstrap fits, joint covariance and intervals.
The default retains boundary ties (N = 162, slope 791.124). Dropping ties
gives N = 159 and slope 838.237. Sixty strict-rule draws have earlier
removals above the final limit. The default has none.

**Limits.** Neither fit minimizes the full censored objective globally.
The line through source rows 135 and 40 has lower loss than both.
The strict rule reconciles the printed stored points and pseudo R² only.
The author's precise tie handling and original draws remain unverified.
The historical SEs, bias and endpoints differ. A non-isolated or invalid
median refit aborts the run. There is no selective redrawing.

### MMA-TOBIT bounded classic lower-censoring contract and evidence

Use the original author `mma16p1tobit.asc`200-row export, not a replacement RNG
sample: `ycens` on `lnwage` plus an intercept, lower limit0,70 left-censored and
130 uncensored. The March2005 program identifies §16.2.1 pp.530–531/Figure16.1;
its §2A Tobit estimation is explicitly **not a coefficient table in the book**.
Raw ASCII SHA256 is `8ec7ba9cf3da6854217f873441e47fd5492e777904057c8d9ca8f8ee00244ba6`.
Preserve every source cell/order and the supplied generated outcomes; no attempt
to reproduce Stata8's uniform stream or float-generation sequence is required.

Intended first native scope is unweighted IID homoskedastic Gaussian
`tobit y xvars, ll(number) [noconstant]`: joint finite sample; responses≤limit
contribute a left-censor probability, greater responses an ordinary Gaussian
density. Original responses remain unchanged. Use full joint observed covariance
for beta/lnsigma, correction1/asymptotic normal95, positive log-Wald sigma intervals
and a same-sample/bound re-fitted slope-null LR. Old Stata8 t intervals are not
silently labelled normal or used to widen native tolerances. Upper censoring,
robust/cluster/weights, factors and general tests remain excluded.
MMA-CENSORED-REPORTS adds named Tobit comparisons separately.

Acceptance/failure cases before implementation:
1. Original200-row source fit/inference/full covariance agrees with independent
   R4.6.1/survival3.8.6 Gaussian `survreg`, checked/refined with independent base-R
   likelihood/derivatives; report retained censor counts/scale/likelihood/LR.
2. Current-row latent `xb`, probability of being uncensored (`pr`) and observed
   censored mean (`mean`) predictions; retained-X continuous observed-mean AMEs
   with full-joint delta uncertainty, not latent slopes/truncated means/causal effects.
3. All-uncensored Gaussian/OLS equivalence, shifted nonzero censor limits and
   no-intercept/multiple-predictor references; covariance/response-scale invariants.
4. Joint missingness/current-row NULL predictions, input preservation and atomic
   prediction/model failure; reject rank failure, all-censored/degenerate-scale
   fits, unsupported covariance/upper-censor options and occupied output paths.

The pure Rust kernel now optimizes the concave beta/sigma,positive inverse-scale
parameterization with strict score/step and positive joint information; full
Jacobian inference returns beta/lnsigma covariance. Five independent
R/survival/base-R fixtures contain1396 entries (540 input cells,540 predictions,
316 inference/gradient/covariance/metadata values): censoring, nonzero-limit/no
intercept, all-uncensored Gaussian, bound shift and response scaling. One private
derivative test/six kernel tests pass, including replication/order/sample and
explicit rank/scale/iteration/unsupported-inference failures. An initial saturated
mean-probability accumulation rounded above1 and failed an AME test; sum-then-divide
fixes it without widening a gate. Independent read-only review additionally
found that unused censor bounds/extreme below-limit recordings could distort
response scaling and spuriously fail positive information. Both counterexamples
were reproduced as failing regressions; scaling now uses only likelihood-effective
values, preserving raw responses and the unchanged information/convergence gates.
All six current kernel tests/current stats all-target Clippy pass. Probabilities/
observed means legitimately change when a prediction bound changes, even if an
entirely uncensored estimation likelihood is unchanged.

The original source numerical probe additionally checks all48 R quantities,
nine full joint covariance entries/600 probabilities/latent/observed-mean
predictions and joint-delta AMEs under declared1e-9 absolute+1e-8 relative scalars,
1e-8 positive-tail relative and1e-10 probability gates. Source conversion and
malformed/truncated/output-collision guards pass. Parser acceptance is existing
behavior. Owned Gaussian session state, command execution, retained continuous
observed-mean effects, current xb/pr/mean predictions and terminal/CLI-v1/help
are now implemented. Two focused parser/four runtime cases pass, including
joint sampling/full covariance, original-X effects after edits, NULL predictions
from missing/nonfinite X, unused outcomes, labels/order and failure atomicity.
Current all-target execution/reporting/language/runtime Clippy and the explicit
prediction discovery contract pass. The native original-source script now passes
all48 R reference gates (46 comparisons plus two independently gated R solver
certificates), nine full covariance entries/600 predictions and1400 original
cells/ordinals. It independently binds the natural-coordinate source score,
observed-information inverse, retained gradient/full delta variance and tails;
Rust/R convergence coordinates are not equated. Nine permanent corruption
regressions reject shared zero tails, wrong covariance/gradients and false
stationary controls alongside source/order/cell/inventory failures, preserving
all six input hashes. Two actual-script cases use a separate closed-form
Gaussian control, full joint covariance/delta and byte-identical JSON/text
exports, plus existing-target/missing-input failures. Added runtime controls
validate the independent-R nonzero-limit/no-constant/below-limit sample and
numerical prediction rollback/failed numerical refit clearing. Independent
read-only source/evidence review found no P0/P1 and one P2 CLI predictor-requirement
mismatch; corrected docs/schema and explicit parser/discovery regressions resolve
it without parser expansion. All256 current workspace test artifacts are
hash-reconciled:1486 passed/two pre-existing ignored, no omitted artifacts.
Original nextest/Cargo timeouts remain incomplete; completed passing artifacts
were retained and only never-started artifacts resumed under bounded runners.
Workspace Clippy/formatting and the applicable final schema/test checks pass;
local macOS evidence is not Actions/other-platform certification or a
whole-illustration claim. The conditional means, truncated regression and
bounded corrected Heckman comparison have separate evidence. Other selection,
two-part and multivariable CLAD analyses remain required.

### MMA-TRUNC bounded lower-truncated Gaussian contract and evidence

**Exact source and honest scope.** March2005 `mma16p1tobit.do` §2A, using the
same six-field `mma16p1tobit.asc`/converter as MMA-TOBIT and MMA-SELECT. The program
executes truncated OLS, then comments on an intended truncated Gaussian MLE and
explicitly warns that `tobit ytrunc lnwage, ll(0)` is not that estimator. There is
NO executed historical truncated-MLE coefficient table to replay. This slice is a
validated extension filling that documented gap, not a published illustration/
historical stopping-parity claim. MMA-CLAD has separate local-fit evidence. Other
selection and censoring illustrations remain open.

**Bounded outcome.** Implement `truncreg y xvars, ll(number) [noconstant]` and a
source script on original `ytrunc ~ lnwage` plus intercept, lower limit0. Its exact
sample is the130 positive original outcomes; the70 missing truncated outcomes
are excluded, not censoring masses or extra Bernoulli observations. Original
order, cells and ordinal sample identities must be audited. CLI requires at
least one numeric predictor; kernel intercept-only support does not imply CLI
acceptance. Joint-finite y/X selection precedes strict support validation:
finite retained y<=lower is an error, not censoring/clipping or silent exclusion.

For mu=X beta, s>0, t=(mu-lower)/s and z=(y-mu)/s, maximize
`sum(log(phi(z))-log(s)-log(Phi(t)))`. Full beta/ln(s) observed-information inverse,
correction1/normal95 location and positive log-Wald scale intervals; no sigma0
test or residual-DF multiplier. Refit same-sample intercept+scale null (fixed
zero-location+scale without intercept), report LR/slopes df only with regular
null/full fits. Require finite score/Newton-step certificates and positive full
information; boundary/nonidentified scale fails honestly. A four-start base-R
probe reaches the same finite regular source optimum, but is not global proof.

Retain owned X/sample/full covariance for continuous conditional-truncated-mean
AMEs `beta_j*average(1-lambda*(lambda+t))`, lambda=phi(t)/Phi(t), with full joint
delta uncertainty. Current X-only point `predict` xb/pr/mean means latent mu,
underlying-population retention Phi(t), and conditional mean mu+s*lambda,
respectively. pr is NOT conditional probability1 in the observed truncated
sample, and mean is NOT Tobit censored mean/Heckman selection/count mean or causal
imputation. Current y is unnecessary; missing relevant X gives NULL; numerical
failure aborts before typed atomic publication. Failed new fits clear stale
estimation without mutating data/labels; prediction failures preserve fit/data/
labels/targets. Named storage, generic tests/lincom, upper/two-sided/variable
truncation, factors, robust/cluster/weights, censoring and endogeneity are out.
Reuse existing matrix/distribution/typed-publication seams; no production R/
Python or new dependency. Planned bounds match the small Gaussian foundation:
N<=10000,K1..32 including intercept,N>K+1,N*(K+1)^2<=10million; current rows<=10000.

**Reference and acceptance.** Independent development-only R `truncreg`0.2-5
(maxLik observed-information fit) plus separately reconstructed score/Hessian/
Newton/null/delta checks; pin versions/source provenance. Compare actual130
identities, all coefficients/covariance/SE/normal tails/intervals, sigma/log-scale
covariance, likelihood/null/LR, AMEs and all600 source-row projections (missing
outcome rows can receive current-X predictions). Add small independent controls
with nonzero limits/no constant, outcome shift/units and permutation; actual
shipped-script JSON/text export equivalence; support/missingness/stale-state and
prediction/file/overflow failure controls. Do not widen tolerances for an
unexplained difference or substitute generated control data for the author data.
High risk: novel estimator/inference and public data/model/script contracts.
Before merge require affected/reverse-consumer checks and independent read-only
statistical/integration review. Native integration and these gates now pass;
final evidence is below. This bounded outcome does not complete Chapter16.

**Reference and kernel milestone.** R4.6.1/truncreg0.2-5/maxLik1.5-2.2,
source/archive-pinned installed function bodies, analytic package information
plus independent symbolic full/null observed-Newton and three-step full-joint
AME-gradient checks. Source130-row LL=-1012.605957391; beta=(-1682.93983040031,
789.454004335952),sigma=874.882624503239; same-sample LR=17.8020155567762,
df1,p=0.0000245123441161169; conditional-mean AME=451.714502048142,
SE=104.559756594971. All49 exact-inventory quantities (45 numeric/four separately
bounded certificates),9 covariance entries,600 projections,1400 cells/ordinals
and exact130 membership pass an independent standard-library audit. Six existing/
malformed source/archive/installed-body/output controls reject with empty stdout/
no new predictions; four input fingerprints unchanged. Full provenance,
reproduction and limitations: [source/reference notes](../../examples/mma16p1tobit/truncreg.md).
A bounded safe-Rust kernel now implements canonical precision ML, full observed
beta/lnsigma inference/null/LR, retained conditional-mean delta effects and
mode-specific current projection helpers. Three240-row R controls supply153
reference quantities/27 covariance entries/2160 projections. Six focused kernel
tests, canonical derivative checks and six affected Tobit integration tests pass;
original-source probe passes45 numerical quantities/nine covariance entries/600
projections and separately bounded native certificates. Malformed duplicate-ID
failure led to explicit independent-original-sample checks, not a generic sample
API change. A small shared guarded Gaussian Newton loop preserves Tobit behavior.
Independent frozen118a9d3 kernel/math review found no issues (no reviewer
executions). Affected stats:199 passed/one pre-existing ignored across46 exact
all-fresh hash-checked artifacts; stats doctests and eight reverse-consumer
runtime/actual Tobit script tests pass. Incomplete discovery/loader/helper
attempts remain separate from the reconciled accepted records.
Native parser/owned state/terminal/CLI-v1/current-X projection/retained effects
and discovery/help are now implemented. Parser2/wire2/runtime4 and actual shipped-
script2 tests pass. The original130-row JSON/text script exports are byte-identical:
45 numeric comparisons/four R certificate bounds/nine covariance entries/600
projections/1400 source cells and exact membership pass, with independent full/null
score/information/inverse and conditional-moment null/LR/full-delta gates.
Twelve corruptions reject with six fingerprints unchanged. Parent paired native/R
SE/statistic/p/CI poisoning reproduced an audit gap; coefficient SEs are now
anchored to independently reconstructed observed covariance, with unchanged
native estimates and tolerances. A separate affine
certified-R control validates actual script49 gates/nine covariance entries/726
projections and file-failure preservation; it is not substitute author data.
Default-package endpoint error5.884176e-8 was resolved by actual-density symbolic
full/null refinement, not a widened gate. Frozen a2a5708 independent integration/
source-math review found no issues, without reviewer execution. The earlier
quota-failed request gave no approval; the same-profile retry followed a verified
session reset. Final parent local validation reconciles1515 passed/0 failed/two
pre-existing ignored across264 all-fresh inventoried, current-hash-checked
artifacts, plus workspace all-target Clippy/doctests/format/diff. Test-only count
and native-extension assertions were corrected while preserving the immutable
Python oracle. Diagnosed loader-incomplete/unstarted work and a stopped
preflight-helper failure remain separate from passing evidence. A fresh current-
binary original JSON/text replay and all12 audit corruptions pass, with identical
exports and six fingerprints preserved. Full provenance and limits are in the
[source notes](../../examples/mma16p1tobit/truncreg.md#final-slice-acceptance-pr329);
this is not other-platform/release or whole-Chapter16/book certification.

### MMA-SELECT bounded Heckman two-step contract and evidence

Next exact analysis: March2005 `mma16p1tobit.do` §2A's built-in Heckman
comparison, using the same original200-row export: selection `dy` on intercept
and `lnwage`, outcome `ytrunc` on intercept and `lnwage` for130 selected rows.
This is an author-program extension associated with §16.2.1, not a published
coefficient table or completion of Chapter16. Source assets/fingerprints and
preparation are shared with MMA-TOBIT; no replacement random sample.

The source expressly says the manual second-stage OLS SEs are incorrect. Use
first-stage probit observed ML covariance and the conventional model-based
Heckman/Greene generated-regressor correction for the augmented outcome
coefficients, not naive/HC second-stage OLS. Scale is reconstructed from
selected RSS/n_selected plus alpha^2*mean(delta), alpha=rho*sigma. Report
normal95 for selection/outcome/Mills coefficients; sigma/rho are points only.
Selection and augmented-outcome covariance are separate declared blocks.
Do not fabricate their uncertainty, a joint ML likelihood/LR, cross-equation
restrictions or causal identification. Original regressors have **no exclusion
restriction**; identification is functional-form dependent and weakly separated
from the inverse Mills regressor (author reports correlation−.9745).

Command for this comparison: `heckman y xvars, selectdep(d) select(zvars)
twostep`. The bare command now selects joint ML, validated separately on the
§16.6 RAND illustration; it is not a two-step alias or a benchmark for this
§16.2.1 source. No weights/robust/cluster/factors, switching, general tests,
or prediction uncertainty are added here. MMA-CENSORED-REPORTS covers
named two-step comparisons separately. Both equations share the
intercept option. Require regular finite probit/rank/covariance and interior
|rho|<1; reject rather than clip invalid correlations/adopt Stata's ad-hoc fixes.

Sample: first require finite exact0/1 selection and selection regressors;
selected units additionally need finite outcome/outcome regressors. Exclude a
bad selected unit from both stages, matching the reference's common eligibility;
missing outcomes/X on unselected units do not exclude them. Preserve original
positions for eligibility and its selected subset, and do not alter raw data.
Current point predictions distinguish latent xb, selection pr, Mills ratio,
conditional-selected mean and zero-filled observed-contribution mean; no Tobit
mean/count aliasing. Only the relevant current X/Z are needed, not current y/d.

Acceptance/failure cases before implementation:
1. Original200/130 source coefficients, both declared covariance blocks, sigma/
   rho and predictions against R glm/lm plus unmodified sampleSelection1.2-16
   `heckitVcov`, independently reconstructed/certified with base-R derivatives.
2. Independent synthetic controls with an exclusion variable and no-constant
   designs; exact eligible/selected membership including asymmetric missingness.
3. Owned stage/sample state, current predictions and source exports; explicit
   no-exclusion warning, first-stage-only likelihood label and sigma/rho points.
4. Reject nonbinary/separated/rank-deficient/all-selected/all-unselected,
   degenerate/out-of-range-rho and unsupported inference/method requests; failed
   new fits clear stale estimation, prediction/file failures preserve state/data.

Reference milestone: R4.6.1 glm/lm with base-R symbolic observed probit
score/Hessian refinement and the **unmodified** sampleSelection1.2-16
`heckitVcov` function (pinned external development source, not a full installed
package claim) emits58 exact-inventory quantities,13 covariance entries and
1200 finite point predictions. Independent algebra reconstructs the correction;
all1400 original cells/ordinals and five malformed/collision/reference-fingerprint
failure guards pass. Sigma740.143348254785, rho−.674188264626690;
outcome intercept745.306997010131, slope176.646780648963 and Mills
coefficient−498.995959534882, corrected SEs1617.58343858516,
425.002572278714 and760.500897353647. The first-stage LL is−105.296713010228;
there is no fitted joint two-step likelihood. These are declared float64 R
reference values, not exact historical Stata stopping/storage/digit parity.
Initial reference stdout/schema defects (top-level chol printing, named scalar
suffixes) were caught by CSV/inventory validation and corrected, with diagnostics
preserved. No numerical tolerance was widened.

Kernel milestone: `crates/tabdat-stats/src/heckman.rs` now implements explicit
two-problem sample identity, existing observed-probit/QR reuse, full augmented
outcome generated-regressor covariance, sigma/rho points and five projections.
Two synthetic independent R cases cover98 quantities/26 covariance entries and
3600 predictions; seven focused tests include affine units, permutation and
IID replication, exact identity and rank/separation/scale/rho/unsupported failures.
Original-source native kernel probe passes55 numerical quantities and3 separately
bounded coordinate-dependent certificates,13 covariance entries,1000 core-helper
projections plus200 fitted-selection indices and1400 exact source cells/ordinals.
Read-only independent frozen-source review found no issues; parent current-code
execution passed192 stats tests/1 pre-existing ignored across45 current
hash-checked artifacts. The all-stats nextest discovery timeout remains incomplete;
exact-inventory bounded direct execution supplied the regression evidence, with
all-target stats Clippy/workspace format/diff/zero-doctest checks. See the
[source/kernel notes](../../examples/mma16p1tobit/heckman.md) for numerical limits,
provenance and final integration evidence. Native integration implements explicit `twostep`, legacy-default deferred
behavior, owned state/wire compatibility, DuckDB asymmetric eligibility and
atomic current prediction, terminal/CLI-v1/help and `heckman.td`. Two new parser
tests, four related existing parser-unit tests, two wire tests and six runtime
contracts pass. The actual original-source script passes the independent audit;
10 adversarial shared-reference/native corruptions are rejected with all6 input
fingerprints preserved. Two actual-script tests use a distinct closed-form24-row
control (NOT replacement book data):49 independent R quantities/all13 covariance
entries/120 predictions, exact beta=(3,2),alpha=.5,sigma=1,rho=.5, byte-identical
JSON/text exports and file/input/prediction-target failures. The original200-row
source script also passes the current JSON/text export comparison. Independent
frozen integration/source-checker review found no issues; reviewer did not run tests.

Final local shared-API/reverse-consumer evidence:1497passed/two pre-existing ignored
across259 current exact fresh workspace artifacts, with main/all test hashes
reconciled. Interrupted nextest/build/Clippy/doctest attempts and dyld loader
samples remain preserved, not counted passing. Bounded exact-artifact resumptions
retain completed passes and only run unexecuted/diagnosed loader-stalled records.
One stale discovery expectation omitted mills/ycond/yexpected: explicit updated
schema/help/explain contracts and all25 target tests pass; no numerical tolerance
or parser widening. Workspace all-target Clippy/format/diff and completed doctest
scope pass. CI disabled/other platforms unverified. This validates the bounded
§16.2.1 source workflow, not a published coefficient table, a valid exclusion/
causal claim, the separate RAND illustration or whole Chapter16.

### MMA-RAND-LEVELS

The [dollar comparison](../../examples/mma16p3selection/levels.md)
retains the source's conditional-log adjustment and the two-part
comparator in the positive-spender correlation calls. The separate
Gaussian expectation uses the shifted selection CDF. On the full
sample the joint ML expectation averages 158.39 dollars compared with
184.56 from exponentiating the fitted selected log mean with the
unconditional variance adjustment. The corresponding two-step
averages are 140.93 and 142.14. All 11,148 numerical integrals and
their probability-normalized counterparts agree with the native means.
The logged calculations match all correlation fields. Four joint ML
extrema account for seven last-place differences, recorded separately
from the independent checks. The source does not provide full precision
historical ML parameters. Original-scale prediction intervals, clustered
inference and causal identification are outside this result.

### MMA-RAND-DESIGN

The [diagnostics](../../examples/mma16p3selection/diagnostics.md) use
the DTA sample and binary32 generation steps. Three auxiliary OLS
fits use all 5,574 rows. The largest normalized design index rises from
36.660119 to 82.333696 after adding the inverse Mills ratio. Both manual
log-spending equations use the 4,281 positive rows, giving residual
df of 4,262 and 4,261. Independent base R SVD, cross-product eigenvectors
and QR regression check the spectra, variance shares, model covariance
and generated values. The manual OLS standard errors condition on the
generated ratio. They do not include the first-stage correction.
Zero columns fail without state changes and exact dependence yields
null indices at numerical rank loss. All 402 directly compared fields
agree. Of the 124 R interval endpoints, nine differ in the last displayed
unit. The historical critical values remain unresolved.

### MMA-RAND-RIDGE

The [original DTA workflow](../../examples/mma16p3selection/bayes.md)
uses the supplied log spending for 4,281 positive cases in the 5,574-row
year-two cohort with observed education. It fits the 17 source regressors
with a plug-in intercept and a common normal prior on the slopes. Default
and tight convergence criteria and an alternative age unit yield three
fits. Independent R Cholesky calculations check 1,098 fields including
867 posterior covariance entries. The comparison verifies all 105,906
projected source fields, 16,722 current log projections, 12,843 residuals
and missingness. The 95% credible intervals condition on estimated
precisions. Six synthetic cases cover both intercept choices, a capped
update, rank loss and more predictors than rows. Extreme scale failures
and atomic prediction failures have separate tests. The extension neither
adjusts for selection nor carries a historical table target.

### MMA-RAND-PENALTY

[The fixed-penalty extension](../../examples/mma16p3selection/regularized.md)
uses the same 5,574 source rows and 4,281 positive spenders. An independent
bounded optimizer, direct stationarity checks and R OLS refits verify eight
designs, 571 fit fields including 265 covariance entries, all projections
and residuals with their missing masks. The 16-row fixture adds 176
checks including classical and HC1 uncertainty, a no-intercept refit and
an empty screen. Tests also cover collinear columns, missing candidates,
failed predictions and failed refits. The selected OLS t tests ignore
variable selection. The reported R² values describe the estimation sample.

### MMA-RAND-CV

[The site holdout](../../examples/mma16p3selection/cv.md) masks test outcomes
before any penalty choice. R independently reads the original data and
solves each training fold. The comparison checks 119,347 finite inputs,
missing masks, 360 fold errors, 72 means, 78 refit fields, 27,480 finite
predictions and residuals, and eight test metrics including the baseline.
A 16-row fixture tests unequal fold sizes, endpoints and omitted intercepts.
Failure tests include too many folds, nonfinite losses and a blocked
artifact path. Site 6 error is descriptive for positive spending there.
Grouped and time-ordered validation and selection-aware inference remain open.

### MMA-RAND-TWO-PART

The [two-part dollar comparison](../../examples/mma16p3selection/twopart.md)
checks the full 20,190-row DTA import and 5,575 year-2 positions before
excluding the single missing education record. All 111,480 selected cells
agree with the independently extracted fields. The positive mean uses
exp of the fitted log mean plus half the OLS residual mean square,
with 4,263 residual df. Correlations with spending are 0.1669 on positive
spenders and 0.1772 on everyone. The complete-sample matrices agree
with independent R. Both printed summary and correlation panels agree
on all 60 fields with the original input. A separate calculation on
the rounded ASCII input explains five summary discrepancies.
The residual diagnostics use the same original data in a separate run.

### MMA-RAND-RESIDUALS

The [residual analysis](../../examples/mma16p3selection/residuals.md)
checks 5,574 year-2 rows and the 4,281 positive observations retained
by log-spending OLS. The 17 original slopes and constant leave 4,263
residual df. The normal-error variance score against fitted values is
17.108780 on one df. The IID score is 13.624220. Independent R fits
check the residuals, fitted and expanded auxiliary designs and six
univariate skewness and kurtosis calculations. All 157 selected printed
values agree. Two blank joint statistics remain unavailable in the
historical log. The tests on fitted residuals are approximate and do
not account for household dependence. Clustered and non-OLS parents
fail the variance test without losing estimates. The automobile checks
validate method behavior separately from the textbook comparison.

### MMA-RAND-REPORTS

The [Table 16.1 comparison](../../examples/mma16p3selection/reports.md)
checks all four saved fits on the year-2 source export. Both report panels
agree with 239 numeric tokens and nine unavailable cells. K counts 18
probit terms and 18 OLS terms in the first panel, 37 two-step terms
and 38 joint ML parameters in the second. OLS excludes its profiled
variance. Two-step has no joint likelihood, AIC or BIC. The separate
likelihoods sum to −10,184.076 under the independence restriction.
Joint ML gives −10,170.110 and LR 27.9307 on one df. The equal regressor
lists leave no exclusion restriction.

### MMA-SELECTION bounded RAND contract and evidence

The source-pinned [RAND workflow](../../examples/mma16p3selection/README.md)
replays the year-2 `mma16p3selection.do` sample and its 5,574×20 prepared ASCII
export in original order. The author program drops one row for missing education;
4,281 rows have `DMED=1` and observed `LNMED`, while 1,293 have `DMED=0` and
missing `LNMED`. The source's six-decimal `LNMED` is retained rather than
recomputed from `MED`. The converter checks the 111,480-token export, and the
reference checker pins the `.do`, `.txt` and `.asc` SHA-256 hashes and verifies
every prepared source cell.

The executable composition reports a positive-spending probit and selected-case
OLS, then fits default joint IID Gaussian Heckman ML and explicit `twostep` on
the declared source designs. Both Heckman equations use the same 17 regressors;
there is no excluded selection predictor. The joint likelihood uses all 5,574
selection outcomes and the Gaussian outcome density only for the 4,281 selected
units. ML keeps the full inverse observed-information covariance in
`[outcome coefficients, selection coefficients, lnsigma, athrho]` order and
reports the same-sample `rho=0` LR test. Two-step retains its distinct generated-
regressor covariance and does not report a joint likelihood or cross-equation
inference. The household nature of RAND does not change the IID covariance into
a cluster correction.

Independent base R codes the probit/OLS/two-step and joint ML likelihood, supplies
an analytic score, and finite-differences that score for the observed
information. The source audit checks exact ordered sample positions, all 1,444
joint covariance entries, the other fit covariance matrices, likelihood and
transformed-parameter gates, and all ten point predictions on every source row.
Rust computes the joint observed information analytically. An off-optimum
check compares every entry at four correlations and unequal scales with
numerical score derivatives. The RAND fit and the independent R optimization
agree within 1e−9 for ML points and predictions and 2e−10 for covariance
entries. Neither tolerance includes the source's ASCII rounding. The printed
ML benchmarks are checked separately.

Interpretation remains bounded: there is no exclusion restriction, so Gaussian
functional-form identification may be weak; estimates are latent-mean
associations, not causal effects. The author program's `yexpected` is a
zero-filled log-expenditure contribution, not an observed log-spending mean.
General two-part estimation, clustered inference, prediction uncertainty, other
selection and multivariable CLAD illustrations and the rest of Chapter16 remain required.

### MMA-PANEL and MMA-NLPANEL integer-period checks

The [declared-panel scripts](../../examples/mma21p1panel/calendar.md)
cover C21-P1-FD (lines 233–255) and P-LAGS (lines 126–137). On the
5,320 MOM rows, 4,788 annual pairs enter regressions with the author
intercept. R and sandwich verify 90 scalars under classical, HC1 and person
CR1 inference. Direct key lookup and the R fit check 51,604 values within
9.33e−15 and 6,916 NULLs, including one-period leads and three-period
changes. Source ordering and key gaps are tested separately.
For 346 patent histories, direct raw-token indexing agrees on 17,300
full-decade and 8,650 selected lag cells. All five pre-restriction lags
are observed in 1975–1979. This adds a native preparation route to existing
illustrations. Date conversion, inline model operators and additional
patent regressors remain out of scope.

### MMA-PANEL source extension for conditional logit

[Disability status within persons](../../examples/mma21p1panel/panel_logit.md)
uses the same 5,320 complete person-years and the original binary `disab` with
`lnhr lnwg kids ageh`. Conditional likelihood retains 108 people with
both outcomes, 1,080 rows and 264 events. With 418 always-zero and six
always-one people, all 532 totals are exactly determined for prediction.
Exact R conditional logistic regression and independent subset enumeration
verify 94 model and unit-sandwich report cells within 5.69e−13 and 15,960
current-row values within 1.07e−14. The synthetic unbalanced reference
also exercises multiple events, constant units and missing-period designs.
Rank loss and separation fail without a retained model. This is an
additional method check on Chapter 21 data. It adds no printed Table 21.2
cells, random-effects binary inference or unconditional forecasts.

### MMA-PANEL bounded POLS/first-difference contract and evidence

The [native workflows and independent audit](../../examples/mma21p1panel/README.md)
resolve §21.3 pp.709–714, Table21.2 p.710 against the March2005 author program/log.
Their header says Table21.1, but the POLS/FD section markers and final table block
identify Table21.2. This is chapter21, not chapter24's clustered-sample examples.

- **C21-P1-REPORT, lines 327–331.** [Three saved comparisons](../../examples/mma21p1panel/comparisons.md)
  distinguish the 532 Between means from 5,320 person-years and the 4,788
  annual pairs, FE overall from within SS, cluster inference from RMSE df,
  and ML observed information from PA working uncertainty. Independent R
  verifies 178 fit and decomposition values, all 11 sample memberships
  and the complete keyed prediction export. All 73 empty data cells and
  108/109 printed numbers match. The ML log likelihood rounds to −266.911
  on decimal data and to the printed −266.912 after binary32 input rounding.
  Historical software internals and detailed ML SE parity remain open.
- **C21-P1-REPORT, lines 333–339.** [Six bootstrap matrices](../../examples/mma21p1panel/bootstrap_matrices.md)
  share 266,000 ordered person draws with distinct copies, 500 refits
  per design and a B−1 denominator. Independent R checks all 3,000 pairs
  and 12 SEs. All 12 historical SE windows overlap the detailed output.
  Merging repeated IDs moves all six Between/RE errors closer to the log
  in a sensitivity check. Exact historical replay remains unestablished.
- **Data/design:** externally downloaded, checksum-pinned `MOM.dat`, not the
  higher-precision chapter22 file: 5,320 rows, 532 men, all years1979–1988, numeric
  IDs1–532. Strict token-preserving AWK ingestion adds original source-row IDs;
  atomic staged publication refuses existing targets. Native `isid` and SQL
  guards reject duplicate/missing/noninteger keys. POLS is `lnhr~1+lnwg`;
  partitioned, year-ordered SQL LAG admits only consecutive annual pairs before
  complete-finite fitting. FD is `dlnhr~1+dlnwg`, N4,788/G532, retaining the
  author's estimated differenced intercept. No optional covariates/year dummies.
- **Usable analysis:** both scripts fit classical/HC1/person-cluster covariances,
  tests and slope95 intervals, immutable named comparisons, fitted/residual
  summaries and exports through existing text/CLI-v1/script surfaces. Cluster
  correction is G/(G−1)*(N−1)/(N−K), K2; inference uses G−1=531 t/F DF while fit
  residual DF remains N−K. Classical/HC1 are independent-row comparison columns,
  not panel-robust inference; Gaussian working likelihood is not a panel LR test.
- **Independent evidence:** R4.6.1/sandwich3.1.1 validates180 scalar quantities,
  full covariance/fit/test/interval/DF and all10,108 exported rows/111,188 cells.
  Numeric tolerance1e-9 absolute, nonzero tails1e-8 relative; exact source/person/
  year/pair identities. Separate R float32 ingestion/generated-difference audit
  reproduces24 author coefficient/SE facts at original printed precision; native
  float64 is not rounded to mimic Stata8 storage. The small synthetic CLI test
  protects unsorted/interleaved/gapped/missing sample semantics, text/JSON export
  equivalence, located early errors, unchanged inputs and refused outputs.
- **Still partial:** POLS/FD compose SQL/OLS; FD is not within-FE at T>2.
  See the separate declaration and transformation checks below for
  within and between designs. Raw source redistribution/platform
  guarantees are not claimed.

### MMA-PANEL declared keys and transformed data

[Session-local declarations and transforms](../../examples/mma21p1panel/declared.md)
replay the manual design on 532 people and ten periods from the original MOM
file. Base R group means, a person-indicator regression and equally weighted
person means verify 5,320 ordered rows, all 21,280 new cells, six fit checks
and three residual degrees of freedom. Duplicate or missing keys and colliding
targets fail without replacing the active relation. Per-variable means and
the joint model sample can differ when inputs are incomplete. This adds no
new printed cells, general time-series syntax or file-persistent declaration.

### MMA-PANEL bounded Between portion

The [Between workflow](../../examples/mma21p1panel/README.md#between-mean-response-inference-and-reproduction)
executes Table21.2's classical Between coefficient/inference portion using
native SQL plus OLS, with a separately validated independent-person HC1
comparison. It audits raw keys, jointly selects finite lnhr/lnwg pairs, computes
one equally weighted mean row per person, and orders IDs. Original MOM.dat
contributes ten rows per each of 532 people; inference DF is G-2=530. Modified
input retains singleton people and drops people with no joint cases; no T_i
weighting or separate-variable averaging. Named reports, tests/intervals,
mean-response predictions/residuals and count/year/mean exports complete the
bounded workflow. These are 532 mean observations, not 5,320 panel fit rows.

R4.6.1/lm and sandwich3.1.1 independently validate **60 scalars** and every one
of **4,256 exported cells/532 mean rows**, using absolute1e-9/nonzero-tail
relative1e-8 tolerances and exact identities/counts/year bounds. Separate
float32 ingestion reproduces seven author printed classical facts at half-unit
printed precision. The source hash is pinned. Synthetic CLI cases protect
joint membership, unequal counts/equal person weights, singleton/all-excluded
units, inference DF, text/JSON identity, key/sample/rank failure and export
preservation. HC1 is not the author's bootstrap; R²/working likelihood are for
means, not within/overall panel statistics or cross-design LR inference.
Correlation of wages with person effects remains an identification concern.

**P2-BASE-BE / P2-REPORT-BE.** The [native Between regression](../../examples/mma21p1panel/native_between.md)
keeps the source and mean samples distinct, with classical or mean-row
HC1 inference, Student t intervals, joint slope F, retained restrictions,
current-row predictions and immutable reports. Independent R checks 170
numerical values and all 540 keyed means under both covariances across
MOM and an interleaved ragged control. All 33 reported numbers and nine
blank data cells of the manual program's comparison match. Of 20 detailed
values, only the last digit of the slope differs. Rounding inputs through
binary32 reproduces it. This leaves the separate resampling rules intact.

**P2-DATA / PREP / BASE / REPORT-FE / GLS / ML / DIAG.** The
[manual panel comparisons](../../examples/mma21p1panel/manual_comparisons.md)
use the original joint sample for absorbed FE, Swamy–Arora GLS, marginal ML
and the auxiliary OLS designs. They preserve the program's GLS-HC1 column
under `remlehet` and the distinct fit and inference denominators. The extra
within-wage test gives F(1,5317) = 13.690345 under working IID and F(1,531)
= 1.649507 under person CR1. Independent R checks 236 additional fields and
all 5,320 × 17 prepared cells. With Between included, 158 of 159 numeric
entries and 83 blank cells agree. Source, wide and long summaries agree on
212 of 215 fields and the clustered diagnostic rounds to the logged value.
Binary32 storage accounts for the other three diagnostics, three descriptive
summaries and marginal ML log likelihood. This does not resolve historical
ML detailed SEs or establish identical random streams.

**P2-REPORT-BOOT.** The [manual SE report](../../examples/mma21p1panel/manual_bootstrap_matrices.md)
pairs 200 Between resamples with the first 200 of 500 whole-person draws for
the FE, GLS and ML auxiliary regressions. Both RE weights stay fixed.
Independent QR checks 1,700 refits and 64 coefficient and covariance entries.
The four matrices show slope then intercept. Five original coefficients
round to the recorded values, all eight under binary32 preparation. All
eight new SEs differ at the saved matrix precision. The centered FE intercept
is a numerical artifact and the original random stream remains unknown.

### MMA-PANEL bounded native RE-GLS portion

The [RE-GLS script/reference](../../examples/mma21p1panel/README.md#re-gls-balanced-swamyarora-workflow)
executes the classical Table21.2 RE-GLS coefficient/inference portion on all
5,320 MOM.dat rows/532 people/T10. Native `xtreg ..., re id(id) time(year)`
uses balanced Swamy–Arora components (within N-G-p; between G-p-1 with sigma_e²/T
subtraction, negative unit variance truncated/reported), transforms the
intercept/slopes/outcome, and uses transformed RSS/(N-p-1) covariance scale.
Normal coefficient intervals and joint chi-square slope Wald are explicit;
DF5318 is a residual-scale DF, not a t reference. Population xb/residuals use
current rows and retained coefficients. The [conditional selectors](../../examples/mma21p1panel/random_effects_residual_correlations.md#predict-after-fitting) add fitted unit effects by key.

R4.6.1/plm2.6.7 and explicit matrix algebra validate **30 quantities**, every
**58,520 exported cells/5,320 source/design/prediction rows**, and eight
separate author float32 printed facts. Synthetic fixtures add **352 R/plm/matrix
comparisons**, including two slopes/full covariance, outcome shifts,
interleaving and the negative-component boundary. Tolerances remain absolute
1e-9/nonzero-tail relative1e-8 with exact source identity. Runtime/CLI tests
protect raw-key auditing, joint-case/balanced retained membership, fully omitted
units, current predictions, state on error and text/JSON/export preservation.

For the published balanced fit, retained counts must be equal T>=2 and both
within/between designs must be full rank. See the [inventory](../../examples/mma21p1panel/inventory.md)
for the separate ML, Hausman, bootstrap and table evidence.
Model-based inference assumes exogenous unit effects and the specified
error-components covariance with independent units. The GLS result omits
panel likelihood and within/between/overall R². For affine restrictions
on the population coefficients see the separate
[household profiles](../../examples/mma24p1olscluster/profiles.md).

The separately validated [unit-cluster RE extension](../../examples/mma21p1panel/README.md#unit-cluster-re-extension)
uses grouped quasi-demeaned scores with multiplier G/(G-1)*(N-1)/(N-K),
K=p+1, matching R/plm Arellano `sss`; `robust` aliases declared-unit clustering.
Point fit/sample/components/predictions stay unchanged. Normal95 and
chi-square(p) inference remain explicit; singular slope covariance suppresses
the Wald test with a reason, preserving marginal SEs and the requested p.
R4.6.1/plm2.6.7 plus independent group-score algebra validates **31 quantities per
alias/62 across two fits** and **69,160 exported cells/5,320 source/design/prediction
rows**; **438 synthetic R comparisons** cover full covariance, shifts, zero
component and rank failures. Text/JSON exports are identical, with unchanged
1e-9 absolute/nonzero-tail1e-8 relative tolerances and exact source identity.
Deterministic group summation protects alias equality in the shared linear
cluster path. Independent people/exogenous unit effects are assumptions, not
conclusions; no bootstrap, few-cluster, household/survey/multiway or new printed
Table21.2 coverage is claimed.

### MMA-PANEL unbalanced RE-GLS sensitivity extension

The [unbalanced GLS workflow](../../examples/mma21p1panel/README.md#unbalanced-re-gls-sensitivity-workflow)
fits the same lnhr~1+lnwg specification on a deterministic ragged MOM cohort
(4,738 rows/532 people, retained counts5–10). This changed sample is a method
extension, not another author Table21.2 result. Balanced entry points and result
shapes stay intact; the distinct `UnbalancedRandomEffectsGlsResult` reports a
T_i-weighted Swamy–Arora between fit, trace-corrected unit variance and unit-
`cluster(id)`/`robust` uses grouped quasi-demeaned scores with
G/(G-1)*(N-1)/(N-K). Coefficient inference is normal and the slope Wald is
chi-square; no few-cluster t/F guarantee or variance-component uncertainty is
claimed.

R4.6.1/plm2.6.7 and explicit matrix algebra validate **9,515 reference scalars**,
retained source identity and model inputs plus **71,070 exported cells** across
4,738 rows. The audit includes model-based/cluster covariance and inference,
per-unit transforms, predictions/residuals, and exact `cluster(id)`/`robust`
alias equality; text and JSON data exports are byte-identical. Synthetic
unequal/interleaved/boundary references add321 comparisons. Singleton units are
permitted only when rank/DF checks pass. Time-invariant predictors and general
restrictions remain unsupported. See the separate interior ML unit-score evidence below.

### MMA-PANEL interior Gaussian RE-ML portion

The [interior ML workflow](../../examples/mma21p1panel/README.md#interior-re-ml-coefficientlikelihood-workflow)
now executes `xtreg lnhr lnwg, mle id(id) time(year)` on the same5,320 original
MOM rows/532 people/T10. Gaussian marginal likelihood, full joint observed
information (beta and two log variance parameters), normal coefficient intervals,
slope Wald and re-estimated intercept-only null/LR, population predictions and
text/JSON/export paths are executable. R4.6.1/nlme3.1.169 and independent
information algebra validate46 full-source quantities and58,520 cells;447
synthetic comparisons cover two slopes/full covariance, shifts/interleaving and
a boundary null (LR reference withheld). Absolute1e-9/nonzero-tail relative1e-8
and exact source/sample identity remain unchanged. Base-R `optimHess` checks
analytic information. Runtime tests protect retained sample/state and failures.

Explicit limits: balanced, full within rank;
eta[0,24]/0.5-grid with polished detected maxima is not a general global-optimum
guarantee. Zero-unit fits use the constrained extension below. Boundary ML
sandwich inference, non-unit clustering and variance-component restrictions remain unsupported. The exact stationary observed SEs
have a small unresolved discrepancy with old printed Stata8 uncertainty;
**not a validated published uncertainty column or whole-table replication**.
Assumptions include Gaussian error components, exogenous unit effects and
independent people. Positive-interior variance-component uncertainty now uses
joint observed information and log-Wald intervals. The one-sided zero-unit-variance
LR test uses the 50:50 chi-square(0,1) boundary mixture. Robust ML inference and
remaining panel methods remain required work.

The zero-unit-variance extension now supports selected eta=0 optima with a
nonpositive inward score, Gaussian ML RSS/N scale and beta/log(sigma_e²)
constrained observed information. Normal coefficient intervals/Wald remain
asymptotic; the unit-variance component has no regular normal-Wald SE, and no
finite-sample/post-selection coverage is claimed. CLI JSON exposes the boundary
and matching K+1 covariance parameter order; interior K+2 and strict-interior API
behavior remain intact. **378 synthetic base-R lm ML/optimHess/nlme-null
comparisons** validate points,
complete covariance/inference, likelihoods and fitted/residual values on shifted,
interleaved and both-boundary cases. Runtime/CLI tests protect successful state
replacement, data/predictions/exports, metadata and genuine degenerate failures.
Full or null boundary withholds ordinary LR references. This is additional method
evidence, not a newly validated published uncertainty row; the original-MOM
interior audit and old printed-SE limitation remain unchanged.

### MMA-PANEL bounded native Within portion

The same exact `MOM.dat` sample/design now runs `within.td`: 5,320 rows/532 men,
`lnhr` on `lnwg` with unit intercepts, no time effects/extra regressors. Native
`xtreg ..., fe id(id) time(year)` audits all raw keys before joint-finite model
selection and centers only retained cases; unbalanced/gapped/interleaved panels
and singletons are supported. Classical residual/inference DF is N-G-p=4787;
unit-cluster grouped-score covariance uses G/(G-1)*(N-1)/(N-p), matching plm
Arellano sss, with t/F inference DF G-1=531. `robust` aliases unit clustering,
not OLS HC1. Unit deviations have observation-weighted mean zero. The separate
[classical normalized common-intercept increment](../../examples/mma21p1panel/classical_intercept.md)
adds joint covariance with slopes, SE/t/p/95CI and `_cons` lincom/test under
classical N-G-p inference;39 original full-dummy QR fields/all5,320 predictions,
96 multi-predictor balanced/unbalanced/interleaved fields and a160-row control
are independently validated. Clustered fits remain slope-only with a reason;
individual unit-effect uncertainty is not implemented.

Complete text/CLI-v1/script workflow includes slope tests/95 intervals,
within/conditional R² and group/sample diagnostics, current-data xb/xbu/u/residual
prediction from retained centers, descriptive summaries and refused-overwrite
exports. Missing/nonfinite/unestimated conditional IDs yield NULL, not zero
unit effects; exact ID logical type is required. Runtime fit failures clear
stale model only; prediction failures preserve data/model.

R4.6.1/plm2.6.7, explicit LSDV and independent group-score algebra validate
**64 scalars, all5,320 exported rows/90,440 cells and1,064 recovered unit-intercept
comparisons**. Separate float32 ingestion reproduces six printed Within facts
at half a unit of printed precision, never rounding the native float64 oracle.
Author bootstrap is not analytic cluster inference. Synthetic fixtures add855
R/plm/LSDV scalar comparisons, including the unit-effects F diagnostic;
runtime/CLI tests protect sample/key/type/order/state and identical text/JSON
exports. Tolerances remain1e-9 absolute/nonzero-tail
1e-8 relative with exact source identities.

**Still required:** date calendars and inline lag operators, remaining illustrated ML inference, two-way effects, richer
design/weights, individual unit-intercept uncertainty and cluster-robust unit-effects
testing, Hausman and other panel-specific
diagnostics/comparisons, bootstrap/RNG, lowess/Figures21.1–21.4 and remaining
Table21.2/illustration outputs. No full Within column, table/chapter/panel-family
completion is claimed; conditional R² is not Stata overall/between R² and no
panel likelihood is supplied.

### MMA-BINARY native published-analysis contract and evidence

- **Identity:** Cameron–Trivedi (2005), §14.2 pp. 464–466; authors'
  [`mma14p1binary.do`](https://cameron.econ.ucdavis.edu/mmabook/mma14p1binary.do)
  and [output](https://cameron.econ.ucdavis.edu/mmabook/mma14p1binary.txt).
  The composed `analysis.td` validates published Tables14.1–14.2/Figure14.1,
  all source/cohort/fitted descriptive blocks and usable prepared-data output.
  This is the defined native analytical contract, not every auxiliary Stata
  fit-log field or literal log replication. Converged information, float64
  preparation, CSV/SVG, source order and native layout/display jitter are
  explicit conventions; see the example's author-output audit. Individual OLS
  ANOVA/F/interval displays are not added to the comparison table (`test`/`lincom`
  remain separate native commands). No historical Stata storage/pixel/RNG,
  headerless LIMDEP input or general estimates-restoration parity is claimed.
- **Data/preparation/sample:** external `Nldata.asc`, 1,182 people, 16 numeric
  fields per person; token-based CRLF/unterminated-last-line conversion preserves
  original 1-based source IDs. Select mode 2 (pier) or 4 (charter): N630,
  178 pier/452 charter, original row order, no additional complete-case drops.
  Outcome `1(mode==4)`, x `ln(pcharter/ppier)`, intercept; unweighted float64
  preparation. Executable author code/output resolve a reversed-code comment.
- **Inference/workflow:** model-based covariance without N-K scaling —
  inverse Fisher for logit, inverse per-observation observed information at the
  converged fit for probit; normal95 coefficient inference, LR chi-square(1),
  current-X probabilities/xb, retained-X continuous AME with full
  conditional-design normal delta inference. The AME is an independently
  validated extension, not a published table claim.
- **Evidence:** [runnable script, hashes, reference and tolerances](../../examples/mma14p1binary/README.md);
  independent R4.6.1 glm/Fisher/delta reference; the logit glm stop already sits
  at the score fixed point, while the probit reference polishes glm's solution
  with Newton steps on the analytic observed information until the gradient
  norm is < 1e-13; all 630 source IDs, outcomes, design values, probabilities
  and indices compared for both families. Logit intercept/slope
  2.0531249423051365/-1.8225304317903031; log likelihood -206.82697122830305;
  AME -0.18392143550221252, SE 0.0052985086445694511. Probit fixed-point
  intercept/slope 1.1943604331481330/-1.0555145307066702; log likelihood
  -204.4108645034095; AME -0.18675505365724743, SE 0.0054545071552692895.
  Four small independent synthetic designs additionally cover
  intercept/noconstant and multiple columns.
  [PR #270](https://github.com/SaehwanPark/tabdat-explore-rs/pull/270),
  [PR #271](https://github.com/SaehwanPark/tabdat-explore-rs/pull/271).
- **Failure/state evidence:** non-binary/nonvarying outcomes, rank/iteration limits,
  ordinary and combined outlier/quasi-separation contrasts reject without fit
  publication. Absolute normalized score/full-step convergence prevents a reviewed
  false-convergence trap; saturated but identified outlier models remain valid.
  Native tests verify retained sample identity, current-data prediction, preserved
  data/labels/order on prediction failure, and stale-fit clearing on failed refit.
- **Robust extension:** unclustered `, robust` retains identical MLE/sample/design
  and uses individual-score sandwich covariance with N/(N-1) ML scaling, not
  linear HC1. Converged inverse observed-information bread (Fisher for logit)
  propagates to normal coefficient and conditional-X delta-AME inference.
  [PR #272](https://github.com/SaehwanPark/tabdat-explore-rs/pull/272) adds
  runnable robust scripts, an independent R4.6.1 reference and an executable
  checker for all 44 coefficient/covariance/effect quantities on the exact
  630-person cohort; both existing R prediction references check all source
  identities and predictions. Eight synthetic family/design variants cover
  full covariance/normal inference; runtime/CLI tests cover retained samples,
  edits, state and invalid cluster/weight inputs. Existing absolute/relative 1e-10
  tolerances are unchanged. Probit robust intercept/slope SEs are
  0.0794501824989468/0.0692948032742171 at converged information, not the
  author Stata8 values 0.0794429/0.0692881; see the example for that explicit
  convention difference. Ordinary LR p/reference fields are null for robust
  fits. [PR #274](https://github.com/SaehwanPark/tabdat-explore-rs/pull/274)
  adds the selected-covariance omnibus Wald test of all non-intercept
  coefficients with asymptotic chi-square(q). The exact fishing tests match
  independent R: logit W=194.280378518603, p=3.69887865746942e-44; probit
  W=232.020896467226, p=2.16086165111978e-52. Author output rounds to
  194.28/232.07: probit's difference is the documented information convention,
  not an unexplained tolerance exception. The runnable checker now covers 50
  coefficient/covariance/effect/Wald quantities; full person/design/prediction
  checks remain. Sixteen synthetic robust/clustered family/design variants
  validate W/df/tails; singular/rank-limited restrictions produce explicit
  unavailable tests, not pseudoinverses/reduced-q inference or discarded fits.
- **General binary restrictions:** `test` after logit/probit uses the retained
  fit's model-based, independent-row robust or one-way cluster covariance and
  returns an asymptotic Wald chi-square(q); the existing `TestResult` envelope
  sets `df_residual` null. A separate Base R4.6.2 reference validates one- and
  two-restriction tests for both families and all three covariance modes on a
  deterministic 40-row design (12 comparisons). On the exact fishing cohort,
  classical/robust logit and probit `test lnrelp = 0` match independent R within
  8e-12 in W and 4e-12 relative in the upper-tail probability. See the
  [runnable test and evidence](../../examples/mma14p1binary/wald-test.md).
  Runtime checks cover retained-fit reuse after data edits and state-preserving
  unknown/singular failures. General binary `lincom` evaluates affine
  combinations of retained linear-index coefficients with the selected
  covariance and asymptotic normal inference. On the synthetic 240-row factor
  fixture (237 complete cases), an independent Base R 4.6.2 reference covers
  slope/offset, factor-dummy and intercept/slope combinations for both links
  under model-based, row-robust and one-way cluster covariance (18 comparisons).
  Runtime/CLI contracts cover retained factor names, state-preserving failures
  and null residual degrees of freedom. This is linear-index inference, not
  odds-ratio or probability-scale inference. Finite-sample or few-cluster
  inference and other specification tests remain unsupported. Grouped
  Hosmer–Lemeshow calibration is separately bounded to unweighted model-based
  logit/probit fits, with exact-probability ties kept together, actual-group
  `G-2` degrees of freedom and Base R4.6.2 evidence on a synthetic 160-row
  design (159 retained rows; logit/probit `group(10)` each form four groups).
  Robust/clustered fits and the default covariate-pattern Pearson test remain
  unsupported. See the [grouped GOF method evidence](../../examples/binary-hosmer-lemeshow/README.md)
  and [PR #452](https://github.com/SaehwanPark/tabdat-explore-rs/pull/452).
- **Additive binary factor-design method slice:** logit/probit accept ordered
  `i.var` and `ib(level).var` main effects, retaining numeric, text or boolean
  levels and scoring current rows from the fit-time factor map. On a deterministic
  synthetic 240-row fixture (237 complete cases), Base R 4.6.2 compares exact
  sample positions, coefficient order/values, model-based covariance and
  likelihood for both links across default, explicit-reference, `noconstant`,
  numeric-code and boolean designs. It also checks all-row default-design
  `xb`/probabilities plus independently constructed robust and one-way cluster
  score covariances for text-factor fits. `estat margins, factor(var)` compares
  every other retained level against the fit-time reference, or the first sorted
  level after `noconstant`, averaging over the retained design and using the full
  selected covariance for delta inference. Base R computes logit/probit contrasts
  across default, explicit-reference, `noconstant`, numeric-code and boolean
  designs, plus model-based/robust/clustered text-factor covariance. Coefficient,
  covariance, likelihood, prediction and contrast checks use 2e-8 absolute
  tolerance. R polishes both `glm` starts to score norm <1e-13; the probit
  reference computes inverse observed information, matching the installed OIM
  convention rather than R `glm`'s default Fisher covariance. Missing rows,
  complete-row invalid outcomes, absent references, `noconstant`, unseen
  prediction levels and factor-contrast failure paths are covered.
  Bare `estat margins` also reports continuous source-term AMEs in these additive
  factor designs, excluding dummy columns while retaining every factor
  coefficient in the delta gradient. Base R checks both links over default,
  explicit-reference, `noconstant`, numeric-code and boolean designs, with
  model-based/robust/cluster covariance for the text-factor design; runtime tests
  cover retained-sample, data-edit and factor-only failure behavior. The same
  runtime/R matrix checks `estat margins, discrete(var)` for an original
  continuous term with exact 0/1 support in these mixed designs. It changes only
  that term across retained rows, includes all coefficients in the delta
  gradient, rejects expanded factor dummy columns and matches model-based,
  robust and one-way cluster inference for both links on the text-factor design.
  Default, explicit-reference, `noconstant`, numeric-code and boolean factor
  references are included. This synthetic method evidence does not validate a
  textbook illustration;
  factor interactions, `##` expansion, and broader transformations remain
  unsupported. See the
  [fixture and independent reference](../../examples/binary-factor-design/README.md).
- **Retained binary classification method slice:** `estat classification[, cutoff(#)]`
  uses the exact retained outcome/probabilities after either link, classifies
  `p >= cutoff` as positive, defaults to 0.5 and reports TP/FP/FN/TN,
  class totals and nine descriptive percentages. A deterministic 240-row mixed
  factor fixture (237 complete cases) is compared with Base R 4.6.2 for both
  links and cutoffs 0.5/.35 (four comparisons); counts match exactly and every
  percentage matches within 2e-8 absolute tolerance. Runtime/CLI checks cover
  retained results after active-data edits, cutoff boundaries and undefined
  zero-denominator metrics. This is a synthetic in-sample summary, not a
  probability calibration/specification test or new textbook illustration.
  See the [contract and evidence](../../examples/binary-classification/README.md).
- **Current-row binary probability uncertainty:** after logit/probit,
  `predict target, pr se` writes the probability delta-method SE and
  `predict target, pr interval [level(95)]` writes the point probability plus
  transformed latent-index normal bounds. Both use the selected retained
  model-based, row-robust or one-way clustered covariance conditional on current
  X; missing/unseen factor rows remain NULL and interval columns publish
  atomically. Base R 4.6.2 checks mixed-factor and continuous-only designs,
  240 rows, both links, all three covariance forms and 90%/95% levels (5,760
  row/level/design comparisons) within 2e-8 absolute tolerance. Runtime tests
  also cover current edits, unseen factors, collisions
  and unchanged retained fit. This synthetic method fixture adds no textbook
  replication claim. See the [workflow and reference](../../examples/binary-probability-inference/README.md).
- **Numeric binary discrete probability change:** `estat margins, discrete(var)`
  sets one exact numeric 0/1 original continuous predictor to each level for
  every retained row and averages the fitted probability difference.
  Other predictors stay at their observed row values, including factor
  indicators in additive factor designs; expanded factor dummy columns cannot be
  selected. The full delta gradient uses the retained logit or
  probit model-based, independent-row robust or one-way clustered covariance;
  inference is conditional on observed X and asymptotic normal. A separate
  Base R4.6.2 reference independently checks estimate, SE, z, p and 95% interval
  for both links under all three covariance conventions on a deterministic
  120-row synthetic fixture (six comparisons; absolute tolerance 2e-10).
  Point changes are 0.183329669025602 for logit and 0.182161202616056 for
  probit; logit model/robust/20-group cluster SEs are
  0.087144810436201/0.0874645296037798/0.0882884728319724, and probit SEs are
  0.0872000553269167/0.0874502399969682/0.0879864301019988. Runtime/CLI
  contracts verify fitted-sample retention after current-data edits, bare
  continuous-margins compatibility, text/JSON semantics and recovery after
  no-fit, unknown-variable and nonbinary failures. Exact 0/1 is the only
  installed discrete contrast; this synthetic method evidence is not a new
  textbook replication or causal claim. See the [independent reference and
  runnable workflow](../../examples/binary-discrete-change/README.md) and
  [PR #461](https://github.com/SaehwanPark/tabdat-explore-rs/pull/461).
- **Continuous interaction method slice:** `c.x#c.z` contributes one `x*z`
  column to OLS, logit and probit without implicit main effects. A deterministic
  synthetic 240-row fixture retains 236 rows per model after missing inputs,
  product overflow and model-specific missing outcomes. Independent Base R
  4.6.2 comparisons cover OLS coefficients, standard errors, full covariance
  and current-row predictions; logit/probit coefficients and standard errors,
  current-row probabilities, probability SEs and 95% intervals; and binary
  product-rule average derivatives/SEs for full and interaction-only designs.
  Runtime coverage checks invalid/duplicate syntax, failed-fit state, product
  reconstruction for current predictions, discrete-change rejection and AME
  stability after editing active data. Numerical comparisons use 3e-8 absolute
  tolerance. This is synthetic method evidence, not a textbook illustration
  replication. See the [fixture and independent reference](../../examples/continuous-interaction/README.md).
- **OLS/six-column comparison:** [PR #275](https://github.com/SaehwanPark/tabdat-explore-rs/pull/275)
  adds `comparison.td`, independently checked by base R4.6.1 and a standard-library
  checker: all 94 classical/robust logit/probit/OLS numerical quantities and all
  630 source/outcome/design/prediction records match. OLS intercept/slope are
  0.784154230742988/-0.242913654440961; classical slope SE 0.0104328468939993,
  HC1 slope SE 0.00862919092660423, R² 0.463304487997616 and Gaussian working
  log likelihood -195.167320651517 (ML variance RSS/N, not RSS/(N-K)). OLS uses
  t(628), binary fits normal z; linear fitted values span -0.202734122 to
  1.307384388 and are not clipped or relabeled probabilities. Native JSON/text
  reports the six ordered fits and selected covariance; the optional checker's
  joined comparison is not native named-fit storage/table support. No R/Python
  production dependency is introduced, and no cross-family LR test is implied.
- **Figure14.1:** [PR #276](https://github.com/SaehwanPark/tabdat-explore-rs/pull/276)
  adds native `figure.td` (reusing `comparison.td`) and `check_figure.py`.
  Fresh checksum-verified conversion and R4.6.1 references regenerate identically;
  all 94 fit quantities/630 exported records remain checked. The actual SVG
  matches all 630 raw outcomes and 1,890 R prediction vertices, stable x/row
  ordering and screen geometry (1e-8 pixel absolute; unchanged statistical/design
  tolerances). The unbounded OLS range is visible, not clipped. Native SVG was
  visually inspected in Chrome on macOS27.0.1 arm64; no broad platform/font or
  pixel-parity claim. Display jitter is deterministic y-only ±0.03 outcome units,
  not the author's Stata jitter(3)/RNG convention. JSON and piped-terminal runs
  produce identical SVG/prediction bytes. Corruption probes reject clipped
  geometry, permuted row identities and fabricated un-jittered metadata.
  Data/model/labels/order and no-clobber publication invariants have native tests;
  SVG contains raw float64 metadata and is not anonymized. No author dataset or
  generated graphic is redistributed in the repository.
- **Table14.1 summaries:** [PR #277](https://github.com/SaehwanPark/tabdat-explore-rs/pull/277)
  adds `summary.td`, using existing conditional `summarize` for charter, pcharter,
  ppier and lnrelp overall, pier (N178) and charter (N452). All 60 quantities
  (N/mean/sample n−1 SD/min/max) match independent base R4.6.1, with every one of
  the 630 source/outcome/design records checked in original source-ID order.
  Fresh checksum-verified conversion is byte-identical; unchanged absolute
  1e-10 summary/1e-12 prepared-record tolerances. JSON/text/piped-terminal exports
  are byte-identical and native terminal blocks were inspected. Checker probes
  reject population SD, swapped cohorts, wrong counts and permuted IDs; native
  actual-script tests cover small samples, constant-outcome SD0, ordering,
  invalid data/keys and file-collision preservation. This uses three ordered
  summary blocks, not a joined table, and introduces no engine/schema change,
  production R/Python dependency or source-data redistribution.
- **Native Table14.2 comparison:** [PR #278](https://github.com/SaehwanPark/tabdat-explore-rs/pull/278)
  adds `stored_comparison.td` and immutable named-report store/table/drop commands.
  The native requested six-column table independently matches all 94 R4.6.1
  quantities, selected covariance/normal-versus-t/likelihood/sample metadata and
  all 630 source/design/prediction records. Fresh checksum-verified conversion
  and regenerated R references are byte-identical; unchanged absolute/relative
  tolerances. Actual native text table inspected; text/piped table and all
  JSON/text/piped prediction bytes match, including the previous sequential-fit
  workflow. Corruption probes reject zeroed tiny tails, binary t metadata,
  wrong covariance/sample positions/order and mislabelled OLS likelihood.
  Native runtime/CLI/serde tests cover owned snapshots, reload/refit/failure,
  alignment/missing terms, registry limits/atomicity and zero-variance nulls.
  Clustered OLS t(G−1) is distinguished from residual df and binary normal z.
  This is report-only storage with selected covariance and fit-time sample
  positions, not restore, persistence, current-data identity/staleness claims,
  or arbitrary stored post-estimation. The [Chapter 4 comparisons](../../examples/mma04linear/README.md)
  provide separate evidence for WLS, diagonal GLS and 2SLS reports.
- **Composed preparation/descriptive workflow:** [PR #279](https://github.com/SaehwanPark/tabdat-explore-rs/pull/279)
  adds `analysis.td`, reusing the existing six-model stored comparison and native
  figure commands, plus independent base-R `reference_analysis.R` and standard-
  library `check_analysis.py`. Eight ordered blocks cover 17 source variables,
  20 prepared variables overall/pier/charter, the explicit four-variable
  Table14.1 blocks and four fitted-value summaries. All **465 quantities**
  (93 rows × N/mean/sample n−1 SD/min/max) match R4.6.1 at unchanged absolute
  1e-10; every field/ID of 1,182 source and 630 prepared records matches at
  1e-12. Added income/1000 and 100*ln(pcharter/ppier) transformations are checked
  explicitly. Source/program/output hashes were freshly verified; conversion,
  R references and leaf predictions/SVG regenerate byte-identically. All 94
  stored-table quantities/630 prediction records and 630+1,890 SVG vertices/
  geometry pass on the same composed native output. JSON/text/piped exports
  and SVG bytes match. Native terminal summaries/table inspected. Seven
  corruption probes reject population SD, swapped cohorts, clipped OLS summary,
  income/pratio scaling errors, permuted IDs and changed source prices.
  Actual-script CLI tests cover composition, original order/transforms/sample SD,
  nested paths, all three surfaces, source preservation and four output-collision
  stages. Failures report the originating script/line and stop subsequent work;
  earlier successful exports remain, not whole-script rollback. No engine,
  inference, structured-result schema, dependency or source-data redistribution
  change. The example README audits every author program block against native
  execution and documents remaining format/display differences.
- **Still required:** reporting for future estimator families, other exact binary
  illustrations and general factor/interaction or broader categorical-contrast
  foundations.
  Maximum score is a separate required locator, not silently absorbed into logit
  or removed from the inventory.
  This is neither complete binary-family nor full-book validation.

### MMA-IV weak-instrument replication contract and evidence

- **Identity/source:** Cameron and Trivedi (2005), §4.9.6, pp. 110–112,
  Table 4.5; author program [`mma04p4ivweak.do`](https://cameron.econ.ucdavis.edu/mmabook/mma04p4ivweak.do)
  and its [Stata 8 output](https://cameron.econ.ucdavis.edu/mmabook/mma04p4ivweak.txt).
  The data page identifies `DATA66.dat`/`DATA66.dct` and cites Kling (2001),
  “Interpreting Instrumental Variables Estimates of the Return to Schooling.”
- **Prepared sample/design:** retain `nlsflt == 1` and nonmissing `wage76` and
  `grade76`; the regression then uses complete cases over every model variable.
  Outcome is `wage76` (log wages). Endogenous regressors are `grade76`, `exp76`,
  `expsq76`; included exogenous controls, in source order, are `black`, `south76`,
  `smsa76`, `reg2`–`reg9`, `smsa66`, `momdad14`, `sinmom14`, `nodaded`,
  `nomomed`, `daded`, `momed`, `famed1`–`famed8`. Excluded instruments are `col4`,
  `age76`, `agesq76`; the controls are also instruments. Include an intercept.
  The source reports 3,010 observations for the retained analysis.
- **Reference outputs:** Stata 8/Table 4.5 reports the `grade76` 2SLS coefficient
  as 0.1324, with classical SE 0.0493 and robust SE 0.0488 (four-decimal
  comparison). The first-stage excluded-instrument test for `grade76` is
  F(3, 2980) = 8.07; the source additionally reports Shea partial R² = 0.00640757.
  The first-stage F is a conventional relevance diagnostic, **not** weak-IV-robust
  inference. Preserve the source's reported degrees of freedom for comparison;
  diagnose any sample/design discrepancy rather than adjusting tolerances.
- **Published comparison:** [Table 4.5 replay](../../examples/mma04p4ivweak/table_4_5.md)
  checks the original float storage and sample positions from 5,225 raw
  records, 5,139 eligible and 3,010 retained. Four named OLS/2SLS reports
  have residual df 2,980. Schooling coefficients are 0.072635 for OLS
  and 0.132448 for 2SLS under both classical and HC1 inference. The
  first-stage exclusion F statistics are 8.06710, 1772.02745 and 1542.36031.
  Squaring the manual residual correlation gives 0.00640756566 versus
  0.00640757458 at full calculation precision. All 499 printed numeric
  checks pass at the last displayed place. Independent fixed-width and
  base R checks cover 295 coefficient rows, 8,711 covariance entries,
  the variance score and 30,100 generated values. Program sections B
  and E lack published results, C describes a single endogenous variable
  and F is inapplicable under exact identification.
- **Independent extension to B.** [Retained relevance checks](../../examples/mma04p4ivweak/first_stage.md)
  verify `grade76 + exp76 = age76 − 6` on all 3,010 selected records.
  The original disturbance matrix has rank two. The classical Cragg–Donald
  minimum eigenvalue is unavailable. Moving age to the included regressors
  and substituting for experience preserves the fitted equation and gives
  6.01496230 on the F scale for the two remaining endogenous variables.
  This is a separate calculation with different exclusion tests. Base R
  and an independent housing example check the definition. Classical and
  HC1 reparameterizations recover all 60 coefficients and both complete
  covariance matrices. No critical-value or robust-root claim is made.
- **CSV-precision validation:** the runnable [`schooling_iv.td`](../../examples/mma04p4ivweak/schooling_iv.td)
  and fixed-width [`data66_to_csv.awk`](../../examples/mma04p4ivweak/data66_to_csv.awk)
  converter were executed against the authors' `DATA66.dat`/`.dct` without
  copying source data into this repository. On the specified sample, TabDat
  returned N=3,010, `grade76` coefficient 0.13244845, classical SE 0.04934188,
  HC1 SE 0.04878509, and first-stage F(3, 2980)=8.06710. These match the author
  Stata 8 output rounded to four decimals. The runtime's conventional first-stage
  partial R² is 0.00805582; it is distinct from the separately reported Shea
  partial R²=0.006407574586203226, matching the author's 0.00640757 to eight
  decimal places (absolute rounding tolerance 5e-9). The independent
  [`reference_shea.R`](../../examples/mma04p4ivweak/reference_shea.R) uses base
  R 4.6.1 residualization of original/projected columns on the identical
  selected complete-case design; it also reports Shea values 0.0876256840 for
  `exp76` and 0.0829397109 for `expsq76`. The synthetic multi-endogenous
  R reference and executable regression tests in `crates/tabdat-stats/tests/`
  check distinct ordinary/Shea statistics, covariance invariance, no-intercept
  and single-endogenous designs, and zero/constant outcomes. The original data
  SHA-256 is `a3fc1600cee50ccf565128118b4f901d03b07c46fb471a9c08464250eb39486a`;
  dictionary SHA-256 is `600912c801d7e05489fd8651bd2659243a8a74b243b907bd56de8a07b8582988`.
  These are bounded diagnostics, not a completed weak-instrument analysis.
- **Access/limits:** source data remain external and are not copied into the
  repository until redistribution rights are established. The converter retains
  numeric values but not source labels. The example is just-identified, so an
  overidentification test does not apply to this design. GMM for this design with included exogenous regressors remains unimplemented;
  the schooling-specific scalar interval has now been replayed on DATA66 as described
  below. A successful 2SLS fit or conventional first-stage
  F does not resolve weak identification.
- **Bounded joint AR method:** `estat ar, null(b1 b2 ...)` after a nonrobust 2SLS
  fit tests all endogenous coefficients jointly using retained sample/design.
  Exogenous coefficients are unrestricted nuisance parameters; inference assumes
  valid instruments and homoskedasticity (exact F additionally requires conditional
  normality). `crates/tabdat-stats/tests/fixtures/anderson_rubin_reference.R`
  uses independent R 4.6.1 `lm`/`anova` on the existing synthetic two-endogenous
  fixture: null(1.7 -0.6) gives F(2,56)=5.42272181993005 and p=0.00703483761854517.
  Rust tests cover zero/nonzero nulls, no-intercept/no-control designs, weak
  relevance, and auxiliary failures; runtime/CLI tests verify retained sample,
  state, scripts and reporting. This is **method evidence**, not a newly validated
  book illustration or an empirical scalar schooling confidence set with experience
  effects left as endogenous nuisance parameters. Robust/cluster AR confidence
  sets for one endogenous coefficient and homoskedastic subset tests have
  separate evidence below.
- **Bounded scalar AR confidence-set method:** after a nonrobust fit with exactly
  one endogenous regressor, `estat ar, ci [level(95)]` analytically inverts the
  homoskedastic AR test, leaving exogenous coefficients unrestricted. Independent
  R 4.6.1 `lm.fit`/`qf`/`polyroot` evidence is in
  `crates/tabdat-stats/tests/fixtures/ar_confidence_set_reference.R`. The 40-row
  orthogonal fixtures validate bounded [1.282246370466847, 1.717753629533153],
  disjoint (-inf, -4.536179309204275] union [5.198096652710294, +inf), all-real and
  empty 95% sets, plus a 90% no-intercept reference. Tests compare roots/critical F
  with absolute tolerance 1e-10, check membership against null tests, and exercise
  linear/constant/singleton polynomial boundaries and retained state/reporting.
  Rank/DF/nonfinite/range failures and numerically degenerate auxiliary residual
  pairs are explicit errors; see `help estat` for the positive-variance condition.
  This is synthetic method validation, not a newly replicated empirical
  illustration or a schooling-only interval from the three-endogenous design.
- **HC1/CR1 scalar AR method evidence (not a textbook replication):** the
  [`robust-ar` workflow](../../examples/robust-ar/README.md) inverts the robust
  auxiliary Wald test for exactly one endogenous regressor and one to twelve
  excluded instruments, with included exogenous coefficients unrestricted.
  The deterministic 80-row design retains 78 rows under HC1 (two missing outcome/
  instrument rows) and 77 under CR1 (one additional missing group); the clustered
  sample has 10 groups. Independent base R 4.6.2 `lm.fit`, explicit HC1/CR1
  score sandwiches and `polyroot` validate the 95% chi-square(1) critical value,
  corrections 1.04 / 1.14114114114114, and endpoints [1.36445194119086,
  1.96845342740648] / [1.20537141708336, 2.13637942939771] within absolute
  1e-10. Tests compare exact retained source positions, several test statistics,
  endpoint membership and current-data/retained-fit behavior through both CLI
  modes. HC1 requires independent rows; CR1 requires independent groups and many-
  group asymptotics, with no finite-sample or few-cluster guarantee. The scalar
  one-instrument path and the two-to-twelve-instrument path use distinct result
  types; the latter isolates boundaries up to degree twenty-four through derivative
  roots without a finite grid.
  Independent base R `lm.fit`/HC1/CR1 references validate the 20-row two-instrument
  fixture: K_aux=4, residual DF=16, 95% critical chi-square(2)=5.99146454710798,
  with corrections 1.25 / 1.31944444444444. The HC1 design gives three components
  (two rays and a bounded interval), CR1 gives two rays, and both covariances
  return all-real sets for a fixture with nonzero first-stage relevance. Tests
  compare endpoints, direct AR statistics at probes including both tails,
  instrument rescaling, retained-fit behavior,
  text/JSON metadata and unsupported dimensions. Root ambiguity, singularity and
  ill-conditioned score covariance are errors. The three-instrument Base R 4.6.2
  `lm.fit`/HC1/CR1 reference uses 36 rows, K_aux=5, residual DF=31 and the
  95% chi-square(3) critical value 7.81472790325118. Corrections are
  1.16129032258065 / 1.2316715542522 for HC1 / CR1 with 12 groups. Independent
  cases include a three-component HC1 set, a disjoint CR1 set, an all-real HC1
  set, and a CR1 design with six boundary roots and four accepted components.
  Tests compare all finite endpoints and direct auxiliary-Wald probes, verify
  the six-root degree-six boundary, and cover rescaling, retained fit, JSON/text,
  rank, and support through nine instruments. The four-instrument Base R 4.6.2
  `lm.fit`/HC1/CR1 reference uses 48 rows, K_aux=6, residual DF=42 and the
  95% chi-square(4) critical value 9.48772903678115. Corrections are
  1.14285714285714 / 1.22077922077922 for HC1 / CR1 with 12 groups. Cases
  include bounded HC1 and CR1 sets, an empty set for both covariances, and a
  two-component CR1 set with four real degree-eight boundary roots. Tests
  compare all endpoints and direct Wald probes, test the eight-root/five-
  component polynomial boundary, rescaling, runtime/CLI retained-fit behavior,
  text/JSON. The five-instrument Base R 4.6.2 lm.fit/HC1/CR1 reference has
  100 rows, K_aux=7, residual DF=93 and a 95% chi-square(5) critical value of
  11.0704976935164. Corrections are 1.0752688172043 / 1.12054329371817 for
  HC1 / CR1 with 20 groups; the multiple design yields [1.06421221080996,
  1.39773070439002] / [1.16236801651081, 1.39363336463301], and a separate
  design gives an empty CR1 set. Rust compares endpoints and direct Wald probes
  within 3e-8, checks the degree-ten boundary, ten-root/six-component polynomial,
  rescaling, retained state and text/JSON. The six-instrument Base R 4.6.2
  `lm.fit`/HC1/CR1 reference uses 150 rows, K_aux=8, residual DF=142 and the
  95% chi-square(6) critical value 12.591587243744. Corrections are
  1.05633802816901 / 1.09301643192488 for HC1 / CR1 with 25 groups; the primary
  design yields [0.915364151803677, 1.53507912187761] /
  [0.951605392208714, 1.45797127952922], and a secondary design yields
  [0.744654120556704, 1.63797231436378] /
  [0.848220516944529, 1.52707474910469]. Rust compares endpoints and direct
  Wald probes within 3e-8, checks the degree-twelve boundary, twelve-root/
  seven-component polynomial, rescaling, retained state, text/JSON and upper-bound
  rejection. Nineteen or more excluded instruments, multiple endogenous
  regressors outside the bounded
  projected
  two-by-two slice, robust projection outside that slice, HAC/survey covariance
  and few-cluster methods remain unsupported. This synthetic method
  evidence does not change the Table 4.5 status above.
- **Seven-instrument HC1/CR1 scalar AR method evidence (not a textbook replication):**
  the deterministic Base R 4.6.2 reference uses 168 rows, one included control,
  seven excluded instruments, K_aux=9 and residual DF=159. Its 95% critical
  chi-square(7) value is 14.0671404493402; corrections are 1.05660377358491
  for HC1 and 1.09598031173093 for CR1 with 24 groups. The primary HC1/CR1
  sets are [0.87058126469739, 1.50944638151829] /
  [1.03741500489376, 1.47495371597571]. A second design validates
  [1.11163705575731, 1.51047538844265] /
  [1.17198974024994, 1.53810157793966]. The boundary has degree fourteen;
  Rust compares endpoints and direct Wald probes within 3e-8, checks rescaling,
  retained fit and state, and text/JSON output. The eight-instrument reference
  below extends support through q=8; the following q9 evidence extends the bound.
- **Eight-instrument HC1/CR1 scalar AR method evidence (not a textbook replication):**
  the independent Base R 4.6.2 references use two 192-row designs, one included
  control, K_aux=10 and residual DF=182. The 95% critical chi-square(8) value is
  15.5073130558655; corrections are 1.05494505494505 for HC1 and
  1.09507883420927 for CR1 with 24 groups. The primary HC1/CR1 sets are
  [1.0887754541176, 1.40883145836894] / [1.22474047234525, 1.32397269272157];
  the secondary sets are [1.11427595691973, 1.40051392176535] /
  [1.01318139921973, 1.37571882762637]. Rust compares all endpoints and six
  direct Wald probes per design/covariance within 3e-8, along with corrections,
  metadata, rescaling, retained state and text/JSON output. The degree-sixteen
  solver is tested with sixteen real roots and nine accepted components. The
  later entries extend support through q=17.
- **Nine-instrument HC1/CR1 scalar AR method evidence (not a textbook replication):**
  the Base R 4.6.2 references use two 216-row designs, one included control,
  K_aux=11 and residual DF=205. The 95% chi-square(9) critical value is
  16.9189776046204; corrections are 1.05365853658537 for HC1 and
  1.09437963944857 for CR1 with 24 groups. The primary HC1/CR1 sets are
  [0.911362825704433, 1.28291406681336] / [0.945792747726182, 1.20035149024702];
  the secondary HC1 set is [1.072618576308, 1.2584091894859] and its CR1 set is
  empty. Base R cross-checks the degree-eighteen determinant coefficients with
  numeric `det()` evaluations at 19 Chebyshev nodes before root extraction.
  Rust compares all endpoints and six direct Wald probes per design and
  covariance within 3e-8, plus corrections, metadata, rescaling, retained state
  and JSON/text. The degree-eighteen boundary test covers all eighteen real
  roots and ten accepted components. Robust scalar AR sets now support q=2..25;
  q26+ and other covariance/design extensions remain unsupported.
- **Ten-instrument HC1/CR1 scalar AR method evidence (not a textbook replication):**
  the independent Base R 4.6.2 reference uses two 240-row designs, one included
  control, K_aux=12 and residual DF=228. The 95% critical chi-square(10) value
  is 18.3070380532751; corrections are 1.05263157894737 for HC1 and
  1.09382151029748 for CR1 with 24 groups. Primary HC1/CR1 sets are
  [0.954530263639083, 1.303078784421] / [0.967341667827175, 1.2132537558033];
  secondary sets are [1.08640362505417, 1.35816576012896] /
  [1.22845849212421, 1.35889967966114]. The reference checks degree-twenty
  determinant coefficients at 21 Chebyshev nodes, then checks endpoints and six
  direct Wald probes per design/covariance. Rust compares endpoints within
  3e-8 and checks metadata, corrections, rescaling, retained state, JSON/text,
  and q=26 rejection. The polynomial boundary test covers twenty real roots
  and eleven accepted components. Robust scalar AR sets now support q=2..25;
  q26+ and other covariance/design extensions remain unsupported. This is
  synthetic method evidence, not a Cameron–Trivedi illustration.
- **Eleven-instrument HC1/CR1 scalar AR method evidence (not a textbook replication):**
  the independent Base R 4.6.2 reference uses two 240-row designs, one included
  control, K_aux=13 and residual DF=227. The 95% chi-square(11) critical value
  is 19.6751375726825; corrections are 1.05726872246696 for HC1 and
  1.09864010725915 for CR1 with 24 groups. Primary HC1/CR1 sets are
  [1.1070615225938, 1.36180085509442] / [1.23563485161083, 1.29735877469493];
  the secondary HC1 set is [1.1005376881432, 1.36072501094486], while its CR1
  set is empty. The independent reference cross-checks degree-22 determinant
  coefficients at 23 Chebyshev nodes before root extraction and compares
  endpoints and six direct Wald probes per design/covariance. Rust compares
  endpoints within 3e-8, corrections, metadata, retained state, rescaling,
  JSON/text, and q=26 rejection. The degree-22 boundary test covers all 22
  simple real roots and twelve accepted components. Robust scalar AR sets now
  support q=2..25; q26+ and other covariance/design extensions remain
  unsupported. This is synthetic method evidence, not a Cameron–Trivedi
  illustration.
- **Twelve-instrument HC1/CR1 scalar AR method evidence (not a textbook replication):**
  the independent Base R 4.6.2 reference uses two 288-row designs, one included
  control, K_aux=14 and residual DF=274. The 95% chi-square(12) critical value
  is 21.0260698174831; corrections are 1.05109489051095 for HC1 and
  1.09298635353856 for CR1 with 24 groups. The primary HC1/CR1 sets are
  [1.03010254615802, 1.28953391130388] / [1.14531210503888, 1.21665138888151];
  the secondary set is empty under both covariances. The reference cross-checks
  degree-24 determinant coefficients at 25 Chebyshev nodes, `polyroot` endpoints
  and six direct Wald probes per design/covariance. Rust compares endpoints
  within 3e-8, corrections, metadata, retained state, rescaling, JSON/text and
  q=26 rejection. The degree-24 boundary test covers all 24 simple real roots
  and thirteen accepted components. Robust scalar AR sets support q=2..25;
  q26+ and other covariance/design extensions remain unsupported. This is
  synthetic method evidence, not a Cameron–Trivedi illustration.
- **Thirteen-instrument HC1/CR1 scalar AR method evidence (not a textbook replication):**
  the independent Base R 4.6.2 reference uses two 312-row designs, one included
  control, K_aux=15 and residual DF=297. The 95% critical chi-square(13) value
  is 22.3620324948269; corrections are 1.05050505050505 for HC1 and
  1.09266578831796 for CR1 with 24 groups. Both designs have bounded HC1 sets:
  [1.17583577145803, 1.25479744110509] for the primary design and
  [1.06929085556435, 1.35865752789142] for the secondary design; both CR1 sets
  are empty. The reference checks degree-26 determinant coefficients at 27
  Chebyshev nodes, `polyroot` endpoints and six direct Wald probes per design
  and covariance. Rust compares endpoints within 3e-8 and checks corrections,
  metadata, retained state, rescaling, JSON/text and q=26 rejection. The
  degree-26 boundary test covers all 26 simple real roots and fourteen accepted
  components. Robust scalar AR sets support q=2..25; q26+ and other
  covariance/design extensions remain unsupported. This is synthetic method
  evidence, not a Cameron–Trivedi illustration.
- **Fourteen-instrument HC1/CR1 scalar AR method evidence (not a textbook replication):**
  the independent Base R 4.6.2 reference uses two 336-row designs, one included
  control, K_aux=16 and residual DF=320. The 95% critical chi-square(14) value
  is 23.6847913048406; corrections are 1.05 for HC1 and 1.09239130434783 for
  CR1 with 24 groups. The primary HC1/CR1 sets are
  [1.0483570279782, 1.27564768652857] /
  [1.09853101002636, 1.26311629893277]. The secondary HC1 set is
  [1.12815797073209, 1.31220370829782], while its CR1 set is empty. The
  reference checks degree-28 determinant coefficients at 29 Chebyshev nodes,
  `polyroot` endpoints and six direct Wald probes per design/covariance. Rust
  compares endpoints within 3e-8 and checks corrections, metadata, retained
  state, rescaling, JSON/text and q=26 rejection. The degree-28 boundary test
  covers all 28 simple real roots and fifteen accepted components. Robust scalar
  AR sets support q=2..25; q26+ and other covariance/design extensions remain
  unsupported. This is synthetic method evidence, not a Cameron–Trivedi
  illustration.
- **Fifteen-instrument HC1/CR1 scalar AR method evidence (not a textbook replication):**
  the independent Base R 4.6.2 reference uses two 360-row designs, one included
  control, K_aux=17 and residual DF=343. The 95% critical chi-square(15) value
  is 24.9957901397286; corrections are 1.04956268221574 for HC1 and
  1.09215363163899 for CR1 with 24 groups. The primary HC1/CR1 sets are
  [1.09021173848078, 1.27421949335487] /
  [1.18150148333289, 1.27347361322705]. The secondary sets are
  [1.10032473852914, 1.28538623900457] /
  [1.1515371520644, 1.2281531524211]. The reference checks degree-30
  determinant coefficients at 31 Chebyshev nodes, `polyroot` endpoints and six
  direct Wald probes per design/covariance. Rust compares endpoints within
  3e-8 and checks corrections, metadata, retained state, rescaling, JSON/text
  and q=26 rejection. The degree-30 boundary test covers all 30 simple real
  roots and sixteen accepted components. Robust scalar AR sets support q=2..25;
  q26+ and other covariance/design extensions remain unsupported. This is
  synthetic method evidence, not a Cameron–Trivedi illustration.
- **Sixteen-instrument HC1/CR1 scalar AR method evidence (not a textbook replication):**
  the independent Base R 4.6.2 reference uses two 384-row designs, one included
  control, K_aux=18 and residual DF=366. The 95% critical chi-square(16) value
  is 26.2962276048642; corrections are 1.04918032786885 for HC1 and
  1.09194583036351 for CR1 with 24 groups of sixteen rows. The primary HC1/CR1
  sets are [1.11266606306348, 1.25891703334138] /
  [1.19071994538493, 1.2294493675657]; the secondary sets are
  [1.10152242485367, 1.29356316438751] /
  [1.16084602287508, 1.24209372746074]. Base R checks the degree-32 determinant
  coefficients at 33 Chebyshev nodes, polyroot endpoints and six direct Wald
  probes per design/covariance. Rust compares endpoints within 3e-8 and checks
  metadata, corrections, rescaling, retained state, JSON/text and q=26 rejection.
  The degree-32 boundary test covers 32 simple real roots and seventeen accepted
  components. Robust scalar AR sets support q=2..25; q26+ and other
  covariance/design extensions remain unsupported. This is synthetic method
  evidence, not a Cameron–Trivedi illustration.
- **Seventeen-instrument HC1/CR1 scalar AR method evidence (not a textbook replication):**
  the independent Base R 4.6.2 reference uses two 408-row designs, one included
  control, K_aux=19 and residual DF=389. The 95% critical chi-square(17) value
  is 27.5871116382753; corrections are 1.04884318766067 for HC1 and
  1.09176260198949 for CR1 with 24 groups of seventeen rows. The primary HC1
  set is [1.11927005953282, 1.24911390109925], while its CR1 set is empty.
  The secondary HC1 set is [1.13863792577277, 1.28154941634978], and its CR1
  set is empty. Base R checks degree-34 determinant coefficients at 35
  Chebyshev nodes, polyroot endpoints and six direct Wald probes per
  design/covariance. Rust compares endpoints within 3e-8 and checks metadata,
  corrections, rescaling, retained state, JSON/text and q=26 rejection. The
  degree-34 boundary test covers 34 simple real roots and eighteen accepted
  components. Robust scalar AR sets support q=2..25; q26+ and other
  covariance/design extensions remain unsupported. This is synthetic method
  evidence, not a Cameron–Trivedi illustration.
- **Eighteen-instrument HC1/CR1 scalar AR method evidence (not a textbook replication):**
  the independent Base R 4.6.2 reference uses two 432-row designs, one included
  control, K_aux=20 and residual DF=412. The 95% critical chi-square(18) value
  is 28.8692994303926; corrections are 1.04854368932039 for HC1 and
  1.09159983115238 for CR1 with 24 groups of eighteen rows. The primary HC1 set
  is [1.14897795120096, 1.28417758359007], while its CR1 set is empty. The
  secondary HC1 set is [1.06781387965329, 1.24512393946379], and its CR1 set
  is empty. Base R checks degree-36 determinant coefficients at 37 Chebyshev
  nodes, polyroot endpoints and six direct Wald probes per design/covariance.
  Rust compares endpoints within 3e-8 and checks metadata, corrections,
  rescaling, retained state, JSON/text and q=26 rejection. The degree-36
  boundary test covers 36 simple real roots and nineteen accepted components.
  Robust scalar AR sets support q=2..25; q26+ and other covariance/design
  extensions remain unsupported. This is synthetic method evidence, not a
  Cameron–Trivedi illustration.
- **Nineteen-instrument HC1/CR1 scalar AR method evidence (not a textbook replication):**
  the independent Base R 4.6.2 reference uses two 456-row designs, one included
  control, K_aux=21 and residual DF=435. The 95% critical chi-square(19) value
  is 30.1435272056462; corrections are 1.04827586206897 for HC1 and
  1.09145427286357 for CR1 with 24 groups of nineteen rows. The primary HC1 set
  is [1.14449413799833, 1.24290275755195], while its CR1 set is empty. The
  secondary HC1 set is [1.14004197948746, 1.31800191453891], and its CR1 set
  is empty. Base R constructs degree-38 determinant coefficients from 39
  Chebyshev nodes and checks them against direct determinants on a second
  39-node set; direct Wald crossings are bracketed and refined with `uniroot`.
  Six direct Wald probes per design/covariance are also recorded. Rust compares
  HC1 endpoints within 3e-8 and checks corrections, metadata, rescaling,
  retained state, JSON/text and q=26 rejection. The degree-38 boundary test
  covers all 38 simple real roots and twenty accepted components within 5e-7.
  Robust scalar AR sets support q=2..25; q26+ and other covariance/design
  extensions remain unsupported. This is synthetic method evidence, not a
  Cameron–Trivedi illustration.
- **Twenty-instrument HC1/CR1 scalar AR method evidence (not a textbook replication):**
  the independent Base R 4.6.2 reference uses two 480-row designs, one included
  control, K_aux=22 and residual DF=458. The 95% critical chi-square(20) value
  is 31.4104328442309; corrections are 1.04803493449782 for HC1 and
  1.0913233339662 for CR1 with 24 groups of twenty rows. The primary HC1 set is
  [1.1545701526622, 1.28896396017128], while its CR1 set is empty. The secondary
  HC1 set is [1.1353034144466, 1.26327828312882], and its CR1 set is empty.
  Base R constructs degree-40 determinant coefficients from 41 Chebyshev nodes
  and checks them against direct determinants on a second 41-node set; direct
  Wald crossings are bracketed and refined with `uniroot`. Six direct Wald probes
  per design/covariance are also recorded. Rust checks endpoints within 3e-8,
  corrections, metadata, rescaling, retained state, JSON/text and q=26 rejection.
  The degree-40 boundary test covers all 40 simple real roots and twenty-one
  accepted components within 5e-7. Robust scalar AR sets support q=2..25; q26+
  and other covariance/design extensions remain unsupported. This is synthetic
  method evidence, not a Cameron–Trivedi illustration.
- **Twenty-one-instrument HC1/CR1 scalar AR method evidence (not a textbook replication):**
  the independent Base R 4.6.2 reference uses two 504-row designs, one included
  control, K_aux=23 and residual DF=481. The 95% critical chi-square(21) value
  is 32.6705733409173; corrections are 1.04781704781705 for HC1 and
  1.09120491729187 for CR1 with 24 groups of twenty-one rows. The primary HC1 set
  is [1.16079113588054, 1.20960546902958], while its CR1 set is empty. The
  secondary HC1 set is [1.16603488492654, 1.22736462081383], and its CR1 set is
  empty. Base R constructs degree-42 determinant coefficients from 43 Chebyshev
  nodes and checks them against direct determinants on a second 43-node set;
  direct Wald crossings are bracketed and refined with `uniroot`. Six direct Wald
  probes per design/covariance are also recorded. Rust checks endpoints within
  3e-8, corrections, metadata, rescaling, retained state, JSON/text and q=25
  rejection. The degree-42 boundary test covers all 42 simple real roots and
  twenty-two accepted components within 1e-6. Robust scalar AR sets support
  q=2..25; q26+ and other covariance/design extensions remain unsupported. This
  is synthetic method evidence, not a Cameron–Trivedi illustration.
- **Twenty-two-instrument HC1/CR1 scalar AR method evidence (not a textbook replication):**
  the independent Base R 4.6.2 reference uses two 528-row designs, one included
  control, K_aux=24 and residual DF=504. The 95% critical chi-square(22) value
  is 33.9244384714438; corrections are 1.04761904761905 for HC1 and
  1.09109730848861 for CR1 with 24 groups of twenty-two rows. The primary HC1
  set is [1.17908288107397, 1.21622470286726], while its CR1 set is empty. The
  secondary HC1 set is [1.19565086102171, 1.24103468248184], and its CR1 set is
  empty. Base R constructs degree-44 determinant coefficients from 45 Chebyshev
  nodes and checks them against direct determinants on a second 45-node set;
  direct Wald crossings are bracketed and refined with `uniroot`. Six direct Wald
  probes per design/covariance are also recorded. Rust checks endpoints within
  3e-8, corrections, metadata, rescaling, retained state, JSON/text and q=25
  rejection. The degree-44 boundary test covers all 44 simple real roots and
  twenty-three accepted components within 5e-6. Robust scalar AR sets support
  q=2..25; q26+ and other covariance/design extensions remain unsupported. This
  is synthetic method evidence, not a Cameron–Trivedi illustration.
- **Twenty-three-instrument HC1/CR1 scalar AR method evidence (not a textbook replication):**
  the independent Base R 4.6.2 reference uses two 552-row designs, one included
  control, K_aux=25 and residual DF=527. The 95% critical chi-square(23) value
  is 35.1724616269081; corrections are 1.04743833017078 for HC1 and
  1.05703025627124 for CR1 with 92 groups of six rows. The primary HC1/CR1
  sets are [1.13685904241181, 1.25522047412454] /
  [1.15459896530081, 1.23993447983523]. The secondary HC1/CR1 sets are
  [1.16403784267163, 1.27164132871261] / [1.15656769309532, 1.25872084449875].
  Base R constructs degree-46 determinant coefficients from 47 Chebyshev nodes
  and checks them against direct determinants on a second 47-node set; candidate
  near-real cluster roots are checked against direct score matrices. Direct Wald
  crossings are bracketed and refined with `uniroot`. Six direct Wald probes per
  design/covariance are also recorded. Rust checks all four endpoint pairs
  within 3e-8, corrections, metadata, rescaling, retained state, JSON/text, and
  q=26 rejection. A synthetic degree-46 polynomial with 46 simple roots is
  rejected as numerically ambiguous; the test preserves this fail-closed
  behavior. The algebraic boundary allows up to 24 components when roots are
  numerically resolvable. Robust
  scalar AR sets support q=2..25; q26+ and other covariance/design extensions
  remain unsupported. This is synthetic method evidence, not a
  Cameron–Trivedi illustration.
- **Twenty-four-instrument HC1/CR1 scalar AR method evidence (not a textbook replication):**
  the independent Base R 4.6.2 reference uses two 576-row designs, one included
  control, K_aux=26 and residual DF=550. The 95% critical chi-square(24) value
  is 36.4150285018073; corrections are 1.04727272727273 for HC1 and
  1.05645933014354 for CR1 with 96 groups of six rows. The primary HC1 set is
  [1.15534322417397, 1.22127762729015] and its CR1 set is empty. The secondary
  HC1/CR1 sets are [1.16487608457626, 1.23983220039085] /
  [1.20319568498801, 1.21333602188021]. Base R constructs degree-48 determinant
  coefficients from 49 Chebyshev nodes and checks them against direct determinants
  on a second 49-node set; near-real cluster determinant roots are checked against
  direct score matrices. Direct Wald crossings are bracketed and refined with
  `uniroot`; six probes per design/covariance are also recorded. Rust checks all
  finite endpoints within 3e-8, corrections, metadata, rescaling, retained state,
  JSON/text and q=26 rejection. A synthetic degree-48 polynomial with 48 simple
  roots is rejected as numerically ambiguous. The algebraic boundary allows up
  to 25 components when roots are numerically resolvable. Robust scalar AR sets
  support q=2..25; q26+ and other covariance/design extensions remain
  unsupported. This is synthetic method evidence, not a Cameron–Trivedi
  illustration.
- **Twenty-five-instrument HC1/CR1 scalar AR method evidence (not a textbook replication):**
  the independent Base R 4.6.2 reference uses two 600-row designs, one included
  control, K_aux=27 and residual DF=573. The 95% critical chi-square(25) value is
  37.6524841334828; corrections are 1.04712041884817 for HC1 and
  1.05593456378797 for CR1 with 100 groups of six rows. The primary HC1/CR1 sets
  are [1.15926598977004, 1.25827034424879] / [1.17235942984971,
  1.25073689114165]. The secondary HC1/CR1 sets are [1.16543623360942,
  1.24696207939887] / [1.18223895358456, 1.22121891426662]. Base R constructs
  degree-50 determinant coefficients from 51 Chebyshev nodes and checks them
  against direct determinants on a second 51-node set; near-real cluster roots
  are checked against direct score matrices. Direct Wald crossings are bracketed
  and refined with `uniroot`; six probes per design/covariance are also recorded.
  Rust checks all finite endpoints within 3e-8, corrections, metadata, rescaling,
  retained state, JSON/text and q=26 rejection. A synthetic degree-50 polynomial
  with 50 simple roots is rejected as numerically ambiguous. The algebraic
  boundary allows up to 26 components when roots are numerically resolvable.
  Robust scalar AR sets support q=2..25; q26+ and other covariance/design
  extensions remain unsupported. This is synthetic method evidence, not a
  Cameron–Trivedi illustration.
- **Bounded projected scalar AR method:** after a nonrobust multi-endogenous 2SLS
  fit, `estat ar, ci coefficient(name) [level(95)]` profiles all other endogenous
  coefficients out of the homoskedastic joint AR region and reports the scalar
  projection. The joint region uses F(q, N-rank[W,Z]); projection therefore has
  at-least-nominal coverage, not the nominal coverage of a less-conservative
  subvector test. Profiling is analytic, with no finite grid or nuisance plug-in.
  The three-endogenous synthetic design has a bounded 95% grade interval
  [0.549119702658308, 2.050880297341690], matching independent R 4.6.1 `lm.fit`,
  `optim` and `uniroot` to 1e-10; a second non-orthogonal design with nonzero
  nuisance cross terms matches its nonsymmetric interval
  [1.381379408356060, 2.513745876229364], and a weak-nuisance design exercises the
  explicit conservative all-real fallback. On the author
  DATA66 sample the command retains N=3,010 and reports a 95% grade76 set of
  [-0.014387552440543, 0.502853235901166], matching the independent
  [`reference_ar_projected.R`](../../examples/mma04p4ivweak/reference_ar_projected.R)
  profile to 1e-10. The exact source/design are recorded above; the source data
  remain external and are not committed. Runtime tests cover retained sample,
  state and JSON metadata. Robust projection is available separately for the
  bounded two-endogenous/two-instrument slice below. This advances the weak-IV
  inference method for Table 4.5 but does not validate the entire illustration.
  Robust/cluster projection outside the bounded two-endogenous/two-instrument
  slice remains open.
- **[Subset AR extension](../../examples/mma04p4ivweak/ar_subset.md).**
  On the 3,010 CSV-precision DATA66 complete cases, the 2012 homoskedastic
  subset AR bound gives [0.040127, 0.281158] for schooling at 95%. Both
  experience coefficients remain unrestricted. The joint F projection
  above includes zero. Base R generalized eigenvalues and root searches
  verify 22 values for five nulls and four confidence sets. All source
  positions and retained indices were checked. Leaving both schooling
  and experience unrestricted fails the innovation rank check due to
  the age identity. The guide records agreement with ivmodels on DATA66
  and a separate synthetic case where its inverse conflicts with direct
  testing. These tests use an asymptotic chi-square bound. Conditional
  critical values and robust or clustered subset inference remain open.
- **Bounded HC1/CR1 projected AR method evidence (not a textbook replication):**
  [`projected_ci.td`](../../examples/robust-ar/projected_ci.td) and
  [`projected_ci_clustered.td`](../../examples/robust-ar/projected_ci_clustered.td)
  project the joint robust AR Wald region for two endogenous regressors/two
  excluded instruments onto either named coefficient. The 48-row design retains
  an intercept, `w`, `x1`, `x2`, `z1`, `z2`, and 12 four-row groups; K_aux=4,
  residual DF=44, and the asymptotic chi-square(2) critical value is
  5.99146454710798. HC1/CR1 corrections are 1.09090909090909 / 1.16528925619835.
  Independent Base R 4.6.2 auxiliary `lm.fit` Wald tests and broad-grid nuisance
  profiling with `optimize`/`uniroot` validate the four bounded 95% sets:
  HC1 x1 [0.789041366121279, 1.65982451868902], HC1 x2
  [-1.10737758826908, -0.234526183277661], CR1 x1
  [0.331931575649699, 2.27083168350681], and CR1 x2
  [-2.01629567401708, 0.208762765550004]. Tests compare direct joint-Wald probes,
  target endpoints, instrument rescaling and retained-fit behavior. Polynomial
  unit cases cover disjoint and singleton projections. The output is the closed
  conservative envelope; ambiguous roots or candidate covariance singularity
  yield a marked all-real fallback, while a covariance singular throughout the
  null plane and CR1 with fewer than three groups fail explicitly. HC1 assumes
  independent rows; CR1 assumes independent groups and many-group asymptotics,
  with no finite-sample or few-cluster guarantee. Other dimensions and covariance
  estimators remain unsupported. This method evidence does not cover the actual
  three-endogenous/three-instrument Table 4.5 design or validate that illustration.

Missing seed rows (including simulation/Bayesian, measurement error and imputation)
are **un-inventoried required work**, not exclusions. Several locators may contain
multiple analyses: split them into separately verifiable rows as they are inspected.
Do not label the whole book covered until that inventory is complete.

## MMA-COUNT: defined Poisson/NB2 portions, not whole-illustration completion

[PR #280](https://github.com/SaehwanPark/tabdat-explore-rs/pull/280) implements
[`poisson.td`](../../examples/mma20p1count/poisson.td), the Poisson coefficients
and first/second statistic columns of Table20.5 under the November2006 author
program/output; NB2 is separately validated below, not the complete table.
The author executable uses all five
years despite a stale year2 comment: 20,190 original person-years minus four
missing-education rows give 20,186 complete ASCII records. Original DTA row
positions excluded are 9746/10153/10400/10859; prepared positions are not original
or person IDs. Source checksums/converter/optional DTA audit are recorded in the
[example](../../examples/mma20p1count/README.md). All 18 variables/order and exact
counts match DTA after exclusion; predictor differences <5e-6 are ASCII export
quantization, not a tolerance for fitting different inputs.

The exact prepared float64 design is MDU on the 17 ordered source predictors
and intercept, unweighted/no offset. N=20,186; count sum=57,746; zeros=6,308;
maximum=77. Independent R4.6.1 Poisson/Fisher/score/delta reference validates
1,095 coefficient/full-covariance/normal-CI/tail/LR/Wald/diagnostic/effect
quantities and every field/position/mean/xb of every record, with the documented
1e-10 ordinary, 1e-7 accumulated-total, 1e-12 design and relative-tail tolerances.
Model-based inverse information has no N-K scaling; robust is N/(N-1), not HC1 or
Pearson scaling. Robust LR p/reference are unavailable; selected-V Wald and
coefficient inference are asymptotic chi-square/normal. Retained-X continuous
column derivatives and descriptive deviance/Pearson dispersion are native
validated extensions, not extra claimed book outputs or formal panel tests.

The actual script has runtime/CLI schema, sample, failure/retention, prediction,
output-collision and JSON/text/piped regression coverage. Repeated person-years
require clustered inference for dependence: these two reproduced columns are
**not panel-robust**. The ASCII omits original person IDs; the native Poisson
extensions below recover audited DTA IDs separately. Household/site/multiway,
Exposure integrations outside unweighted Poisson/NB2, unresolved printed Table20.6 NB2 row,
other formal NB specification tests and robust/clustered NB boundary-LR reference,
the two [p. 672 source differences](../../examples/mma20p1count/visits.md) and other
count illustrations remain required. `estimates store` supports Poisson and NB2
reporting snapshots, including NB2's full joint beta/lnalpha covariance; no count
fit restoration/persistence is claimed.

[PR #281](https://github.com/SaehwanPark/tabdat-explore-rs/pull/281) adds
[`nb2.td`](../../examples/mma20p1count/nb2.td) on the identical prepared sample:
NB2 variance mu+alpha*mu², alpha=exp(lnalpha), joint ML for beta/lnalpha. Independent
R4.6.1/MASS7.3.65 validates 1,191 quantities and every source/design/mean/index
record for both covariances. Full converged observed-information inverse includes
beta/dispersion cross terms; MASS conditional/Fisher vcov is not substituted.
Robust is full joint-score N/(N-1), not HC1. Normal beta inference, transformed
log-alpha intervals, restricted NB nuisance-dispersion refitting, robust LR
suppression and beta-only selected-V Wald are explicit. Pearson/(N-K-1) and
NB deviance at fitted alpha are descriptive native extensions, not formal tests.

The bounded implementation accepts exact loaded counts0..100000 and lnalpha
strictly(-12,12), N>K+1, full rank/positive final undamped observed curvature and
absolute scaled score/full-step<=1e-10. Boundary/Poisson-limit/nonrepresentable
fits fail; there is no clipped-alpha or implicit Poisson fallback. Original
DTA/ASCII NB2 coefficient differences <=4.38e-8 are source quantization; native
validation uses exact ASCII. Historical stopping/rounded output is not the
float64 score fixed point (HLTHP approximately0.4256563 vs converged0.42565748).
Other formal NB specification tests and robust/clustered NB boundary-LR reference,
multiway/survey methods and remaining illustration outputs stay required;
this addition does not complete the book's count workflow or panel inference.

[PR #282](https://github.com/SaehwanPark/tabdat-explore-rs/pull/282) adds the
[native original-person Poisson extension](../../examples/mma20p1count/poisson_clustered.td),
not a cluster column printed in Table20.5. Development-only `prepare_person.R`
compares every outcome/predictor/order against original DTA (exact counts,
predictor differences<5e-6 ASCII quantization) before attaching original row,
zper/person ID and study year. Four education-missing exclusions are unchanged;
G5908, group sizes1:265/2:246/3:3743/4:70/5:1584, unique person-year keys and all
five years are verified. No prepared positions are substituted for person IDs.

R4.6.1/sandwich3.1.1 `vcovCL(type='HC0',cadjust=TRUE)` matches467 synthetic and
551 empirical quantities plus every source/ID/design/mean/index field of all20,186
records. Group scores are summed BEFORE outer products, correctionG/(G-1), normal95
not G-1 t; LR reference unavailable and slope Wald guarded by G-1 rank. Converged
R weights are synchronized by fixed-point warm start, not a relaxed tolerance.
Source preparation refuses replacement and detects positional/source/key errors;
JSON/text/piped CSVs agree. Retained-X effects keep original covariance/groups,
current predictions need mean predictors only. This assumes independent PERSON
clusters; household/site/cross-person dependence, few-cluster methods, survey,
FE/RE/panel models and remaining count outputs stay required as
applicable. It is not full RAND design-based or causal inference, native DTA IO,
whole count-family or book completion.

[PR #283](https://github.com/SaehwanPark/tabdat-explore-rs/pull/283) adds the
[native NB2 original-person extension](../../examples/mma20p1count/nb2_clustered.td)
on the SAME audited20,186 rows/5,908 actual people and Table20.5 mean design,
not a printed cluster column. R4.6.1/MASS7.3.65 references535 synthetic/599
empirical quantities/all original/prepared/person/year/source/design/mean/xb
records. MASS starts only: full joint beta/lnalpha score/observed curvature is
polished and checked by normalized numerical score differentiation; each grouped
score is independently checked against grouped dnbinom log-PMF differentiation.
This is not `vcov(glm.nb)` or conditional/Fisher bread. All19x19 covariance
entries, dispersion SE/transformed CIs and retained-X delta effects match;
G/(G-1) full joint group scores, normal not G-1 t. Beta-slope Wald excludes
lnalpha and guards q>=G/rank. Clustered slope-LR references or normal-Wald
alpha=0 tests are not manufactured.

The singleton case in the535-quantity fixture matches141 shared existing
row-robust quantities exactly. References regenerate byte-identically; unchanged ordinary/total/design/
relative-tail tolerances, exact state/sample/key/failure/legacy-shape tests and
actual JSON/text/piped output agreement validate this bounded extension. Twenty
corruption probes reject missing cross covariance, row-robust substitution,
wrong correction/DF/null dispersion/fake alpha tests/symmetric intervals/tiny
tails/IDs/order/design/clipped means; prior complete Poisson/NB2/person-Poisson
empirical regressions remain passing. Person independence remains an assumption;
no household/site/multiway/survey/few-cluster guarantee, FE/RE, native DTA,
formal test in the descriptive countprob command or whole count/panel/book
completion follows. A separate bounded NB2 grouped specification test is
documented below.

[PR #284](https://github.com/SaehwanPark/tabdat-explore-rs/pull/284) adds the
[native observed/fitted count-frequency analysis](../../examples/mma20p1count/count_probabilities.td):
`estat countprob [, max(10)]` uses original retained y/fitted means/NB2 alpha,
exact0..9 plus >=10 by default. Each fitted fraction averages individual
conditional probabilities, NOT the probability at an average mean. Model-based/
row-robust/cluster covariance choices do not establish the full Poisson/NB2 law
or alter these plug-in probabilities on the same sample. This command adds no
uncertainty or formal Pearson goodness-of-fit test; the separate current-row
probability prediction and grouped NB2 test are documented below.

R4.6.1/MASS7.3.65 independently validate2090 scalar PMF/survival values across37
stress cases,95 aggregate/model quantities and every source/design/mean/xb field
of all20186 records. A separate native stats-helper probe matches444092 individual
probabilities with relative-tail tolerance; it is development evidence, not an
installed rowwise probability export. Log PMFs, direct small gamma/beta tails,
well-conditioned complements and compensated integer log-factorials avoid
underflow/cancellation without normalization/clipping or legacy inference changes.
JSON/text/piped actual scripts agree;20 corruption probes reject wrong laws,
averaging/tails/samples/counts/means/probabilities/formal-test claims.

**Printed Table20.6 remains partial/unresolved**, not literally reproduced:
the printed NB2 percentages0..2 are30.9/19.6/13.6 versus independent native/
November2006 author-program31.82679994/19.07192866/12.75571956. The authors'
program explicitly acknowledges the unknown discrepancy. At zero the difference
is0.9268 percentage points, not float64 stopping/rounding. No parameter/tolerance
tuning is used to erase it. Exact source/sample/design/law are validated against
the author-program specification; the printed row is not silently excluded or
marked complete. Remaining table/illustration/formal-test/core requirements stand.
No author data/program/book redistribution or production R/Python dependency.

### MMA-COUNT uncertainty in expected visits

[PR #661](https://github.com/SaehwanPark/tabdat-explore-rs/pull/661) adds a
[conditional mean comparison](../../examples/mma20p1count/mean_intervals.md)
on the Table 20.5 design with audited original person IDs. All 20,186
person-years are retained. Person-level sandwich inference assumes
5,908 independent groups, with G/(G−1) scaling and normal limits.
LC and IDP give two-df Wald χ² statistics of 31.263909 for Poisson and
33.284526 for NB2. Independent R score and curvature references check
36 mean coefficients, all 685 joint covariance entries, including NB2
log dispersion, both tests and 322,976 prediction fields. The maximum
scaled discrepancy was below 5.7×10⁻¹⁴. Fixed terms are separate synthetic
evidence across 36 fits. Collision and overflow failures preserve the fit
and publish no columns. These additional confidence limits leave the
printed Table 20.6 discrepancy and broader dependence assumptions open.

### MMA-COUNT positive participation and truncated counts

The [hurdle workflow](../../examples/mma20p1count/hurdle.md) is a validated
method extension on the original Table 20.5 person-years. Both fits use the
17 count regressors, a logit for any visit on logc, idp, physlm, female and
child, and separate intercepts. Four missing education values leave 20,186
ordered observations, including 13,878 positive counts and 5,908 people.
The count equation conditions on positive visits. The full joint covariance
uses observed information, independent scores or person-level score sums.
The shared logit intercept score reproduces 6,308 observed zeros.

R with pscl, an independently refined score and numerical information
checks 4,504 values including all 3,603 covariance entries across both
laws and three inference choices. The script preserves 423,990 projected
source fields and checks 363,348 current-row predictions. The synthetic
reference also checks designs without intercepts. Failure cases include
missing keys, rank loss on positive rows, separation, invalid outcomes and
unrepresentable moments. No historical target or Table 20.6 resolution is
claimed for these additional likelihoods.

### MMA-COUNT zero-inflated extension on original RAND person-years

The [two-equation workflow](../../examples/mma20p1count/zero_inflated.md)
extends the Table 20.5 design with logit inflation on logc, idp, physlm,
female and child. The count equation uses all 17 source regressors. Each
equation has its own intercept. Direct Stata input preserves all 20,190
ordered rows, with four missing education values excluded for estimation.
This retains 20,186 person-years and 5,908 original person keys. The native
models add observed-information, independent-row sandwich and person-score
sandwich uncertainty, asymptotic normal inference, descriptive `estat gof`
and current predictions for indices, means, structural probabilities, mass,
cumulative probabilities and residuals.

An independent pscl likelihood with numerical refinement, gamma-function
derivatives and Richardson information checks covers 4,502 statistics,
including all 3,603 covariance entries. All 423,990 projected inputs and
322,976 predictions are checked with missingness. Of 6,308 observed zeros,
the ZIP and ZINB2 expected totals are 6,148.95 and 6,501.52. The latter
intercept-only fit has no accepted interior solution. A separate synthetic
design tests both intercept choices and missing, invalid, separated,
boundary and prediction failures. This method extension adds no historical
table match, boundary reference test or solution for Table 20.6.

### NB2 grouped count goodness-of-fit evidence

[PR #469](https://github.com/SaehwanPark/tabdat-explore-rs/pull/469) adds the
bounded `estat countgof [, max(10)]` workflow after an unclustered, unweighted,
model-based NB2 fit without an offset. It uses the retained complete estimation
sample, fitted means and individual beta/lnalpha scores. For cells0..9 and >=10,
the Andrews statistic is `N*R²_u` from the no-intercept regression of one on
the first10 cell residuals and all likelihood scores. The chi-square degrees of
freedom are `J-1=10`, consistent with the book's §8.2.6 rule for 11 cells; the
November2006 author program instead supplies9. That source df mismatch is
preserved in reports. The reference assumes independent rows and a correctly
specified conditional NB2 distribution. Repeated person-years make the
exact-sample independent-row result method evidence, not panel-robust inference.

R4.6.2/MASS7.3.66 independently polish the exact author ASCII sample
(`N=20,186`; SHA-256
`c8b1eee8ae1f637f4d4e4c6aa6b2dcbf2b8aa98f276b9369adcb4f02a528c58a`) and
compute the auxiliary regression with Base R. The independent result is
`CGF=123.15399170935741`, `df=10`, `p=1.1576503947859055e-21`; Rust returns
`123.15399170936661` and `1.157650394780931e-21`. Across47 comparisons of
statistic/df/p-value and four per-cell quantities (observed count/fraction,
fitted fraction and expected count), maximum absolute error is `9.60654e-12`.
The independent fit also matches Rust on18 coefficients, alpha and log
likelihood (20 quantities; maximum absolute error `2.11003e-10`).
The author's Stata output gives `123.15368`,
`df=9`, `p=3.019e-22`; the roughly `0.000312` statistic difference from the
independently polished reference remains unresolved. No cause is inferred and
the tolerance was not widened. The author data remain external. Synthetic
reference, runtime retained-sample/failure checks, text/JSON CLI contracts and
the source workflow are documented in
[`count_gof.md`](../../examples/mma20p1count/count_gof.md).

[PR #470](https://github.com/SaehwanPark/tabdat-explore-rs/pull/470) extends the
same command to unweighted one-way clustered NB2 fits without offsets. It
extends the §8.2.3 joint moment/score influence function to independent clusters:
the full beta/lnalpha score and model-based observed-information bread form
cluster-summed adjusted cell moments; the uncentered covariance uses
`G/(G-1)/N`. A chi-square reference is emitted only when all `J-1` moments are
identified. The test assumes a correctly specified conditional NB2 marginal
distribution and many independent clusters. `G/(G-1)` does not give a
few-cluster guarantee. The book supplies the observation-independent
influence-function method; the cluster covariance is a documented M-test
extension, not a formula stated verbatim in the text.

R4.6.2 generates a deterministic dependent-within-cluster fixture with 480 rows
and 96 independent clusters. Shared Gamma effects induce dependence while
preserving NB2 row marginals. Base R independently calculates the joint fit,
derivative `C` (and verifies it by finite differences), cluster covariance and
test. Rust matches the coefficients, alpha, likelihood, all 16 covariance
entries, cell frequencies and test: `M=3.72571408404506`, df=4,
`p=0.444397009701926`; multiplier `96/95`.

The original-person key is retained only after `prepare_person.R` audits the
exact ASCII order against the external DTA. On the exact `N=20,186`, `G=5,908`
sample, the independent Base R reference and native script match149 quantities
(18 coefficients, alpha, likelihood, sample/correction, statistic/df/p, 100
covariance entries and 22 cell counts/fractions). Maximum absolute difference
is `2.11003e-10` in log likelihood. The cluster result is
`M=62.0783423878654`, df=10, `p=1.46222048715161e-9`; the author program does
not print a clustered GOF statistic. Person independence is an assumption and
does not establish household/site inference. See
[`cluster_count_gof.md`](../../examples/mma20p1count/cluster_count_gof.md).

### NB2 Poisson-boundary likelihood-ratio method evidence

[PR #308](https://github.com/SaehwanPark/tabdat-explore-rs/pull/308) adds the
one-sided test `H0: alpha=0 (Poisson)` against `H1: alpha>0 (NB2)` using the
full NB2 and same-design/sample/offset Poisson likelihoods. The 50:50
chi-square(0)/chi-square(1) reference is reported only with model-based
covariance, under the regular one-parameter boundary conditions described by
[Self and Liang (1987)](https://doi.org/10.1080/01621459.1987.10478472).
Robust and clustered fits report the LR statistic without that classical
reference or p-value. R4.6.1 independently fits the Poisson null with `glm.fit`
and checks its likelihood against `dpois`; the full original Table20.5 source
audit matches the test along with 1,191 NB2 quantities and all 20,186 prepared
rows. The source LR is 34,620.0220788; its float64 p-value underflows to zero,
not an exact probability. This method extension does not reconcile the authors'
unresolved printed Table20.6 NB2 row or complete the count chapter.

### Poisson NB1/NB2-direction overdispersion score evidence

`estat overdispersion` is a retained-Poisson score test of equidispersion,
`H0: Var(Y|X)=mu`, against the one-sided NB2 variance direction
`Var(Y|X)=mu+alpha*mu^2`, `alpha>0`. The restricted score is
`u_i=0.5*((y_i-mu_i)^2-y_i)` and uses the fitted mean including a fixed offset.
Model-based variance is `0.5*sum(mu_i^2)`; robust row and one-way cluster
variances use the score meat with `N/(N-1)` and `G/(G-1)`, respectively. The
signed statistic uses a one-sided asymptotic-normal tail. Robust variance still
requires a correctly specified conditional mean. Cluster inference assumes
independent groups and many-group asymptotics; the correction does not promise
few-cluster reliability. The test neither fits NB2 nor validates its full
conditional distribution, and it is distinct from the boundary likelihood-
ratio result above.

`estat overdispersion, nb1` selects the linear variance direction
`Var(Y|X)=mu+alpha*mu`, with score
`u_i=((y_i-mu_i)^2-y_i)/(2*mu_i)` and model information `N/2`. It requires
strictly positive retained means. This is a mean-variance regression test, not
NB1 maximum-likelihood estimation or a claim about the full NB1 distribution.

The independent [Base R reference and runnable example](../../examples/nb2-overdispersion-score/README.md)
fits the Poisson mean on 180 synthetic observations with an offset, then checks
both variance directions using model-based and row-robust scores on independent
gamma-Poisson rows and group-score variances on shared-gamma groups (30 groups).
Native/R score,
variance, Z and upper-tail p-values are compared in the stats fixture with
absolute tolerances `1e-8` for score/Z and `2e-7` for variance, and `2e-8`
relative tolerance for the tail. Runtime/CLI checks cover missing or wrong-family
fits, invalid aligned/weighted stats inputs, retained results after edits to
outcomes/offsets/groups, state-preserving failures and JSON/text reporting. The
cluster score variance is a bounded independent-group extension; it is not
attributed as a specific Cameron–Trivedi cluster formula. Cameron and Trivedi's
[regression-based overdispersion tests](https://faculty.econ.ucdavis.edu/faculty/cameron/research/je90.html)
motivate testing conditional mean-variance equality and relate NB score tests to
regression-based tests. This evidence is a method workflow, not a textbook
illustration or a general NB specification-test suite.

### General Wald restrictions after Poisson and NB2

[PR #453](https://github.com/SaehwanPark/tabdat-explore-rs/pull/453) adds
retained-fit affine `test` restrictions after Poisson and NB2, using the
selected model-based, independent-row robust or one-way cluster covariance and
the existing `TestResult` shape with asymptotic chi-square inference. NB2 uses
the mean block of its full joint beta/lnalpha covariance; `lnalpha` is not a
mean restriction. Few-cluster corrections and other formal NB
specification/boundary tests remain open.

The [synthetic base-R fixture](../../crates/tabdat-stats/tests/fixtures/count_wald_reference.R)
independently derives one-zero, nonzero affine and joint restrictions from the
existing Poisson/NB2 offset references. Native tests compare 18 statistic/tail
pairs across both estimators and all three covariance choices, and cover
covariance shape/order, retained-fit reuse, state-preserving failures and
JSON/text output. The [MMA §20.3 Table20.5 workflow](../../examples/mma20p1count/wald-test.md)
adds eight actual-sample results on the exact20,186-row/17-predictor cohort;
Base R4.6.2/MASS7.3.66 agrees with native statistics within8e-12 and relative
tail probabilities within4e-12. The repeated person-year sample does not add a
new cluster-inference claim. This is post-estimation method evidence, not full
Table20.5/20.6, count chapter or book completion.

### Normal-reference linear combinations after Poisson and NB2

[PR #454](https://github.com/SaehwanPark/tabdat-explore-rs/pull/454) adds
retained-fit affine `lincom` after Poisson/NB2. It uses the selected
model-based, independent-row robust or one-way cluster covariance, with
asymptotic standard-normal z inference, two-sided p-values, 95% normal intervals
and `LincomResult.df_residual: null`. NB2 uses the mean block from the full
joint beta/lnalpha covariance. Zero-SE combinations preserve the estimate and
point interval with unavailable statistic/p-value; `lnalpha` is not a mean
coefficient. No few-cluster correction or panel-independence claim is added.

The [Base R fixture](../../crates/tabdat-stats/tests/fixtures/count_lincom_reference.R)
derives one-slope, nonzero affine-contrast and two-slope-sum combinations from
the existing independently validated offset references. Native tests compare
all 18 estimate/SE/z/tail/interval cases across both estimators and three
covariance choices, including the NB2 full-joint mean block and zero-SE behavior.
The [Table20.5 cohort workflow](../../examples/mma20p1count/lincom.md) adds 12
combinations on the exact20,186-row/17-predictor source design, checked from
Base R4.6.2/MASS7.3.66 fit references; native z statistics differ by at most
9.4e-13 and all other numeric fields by at most6.3e-15. These are
post-estimation comparisons, not new printed table columns or full count-chapter
coverage. Other formal NB specification/boundary tests and richer count models
remain open.

## Additional fixed count offset evidence (not a textbook replication)

The [synthetic offset workflow](../../examples/poisson-offset/README.md) delivers
`poisson ..., offset(var)` with fixed coefficient one, joint finite sampling,
same-offset nulls, unchanged model-based/N/(N-1)/G/(G-1) covariance conventions,
current-data means/indices including offset, and retained effects/count bins.
Base R4.6.2 `glm` plus independent sandwich algebra validates 950 scalar quantities
across three designs and three covariance choices, including all means/indices,
full coefficient/covariance/normal inference, LR/Wald/diagnostics and continuous
delta effects. Native tests pin retained indices, zero-offset/shift invariance,
current-versus-retained behavior, atomic failures and JSON/text/script output.
The separate [NB2 offset workflow](../../examples/nb2-offset/README.md) validates
1,094 R4.6.2/MASS7.3.66 quantities across three designs/three covariance choices:
full beta/lnalpha observed information/grouped joint scores, all means/indices,
coefficient/dispersion/normal inference, NB null alpha/likelihood refitted with
the SAME offsets, LR/Wald/diagnostics and continuous delta effects. Base R numerical
score/curvature checks distinguish this from conditional GLM/Fisher covariance.
Native tests protect exact samples, offset/intercept shifts, provenance and
current-versus-retained/state/file contracts through the actual JSON/text script.
## Additional fixed count exposure evidence (not a textbook replication)

The [`exposure(var)` contract and runnable workflow](../../examples/mma20p1count/exposure.md)
install positive finite raw exposures for Poisson and NB2, separate exposure
provenance from raw offsets, preserve the existing model/covariance/retained-fit
contracts, and return NULL for invalid current-row exposure predictions. Base R
4.6.2 `glm` and MASS 7.3.66 plus independently calculated row/cluster covariance
validate 1,900 Poisson and 2,188 joint NB2 quantities across three designs and
three covariance choices. The joint NB2 score and curvature are numerically
checked at and near its optimum. Runtime/CLI tests cover exact samples,
missing/nonfinite and nonpositive exposure behavior, mean/index/PMF/CDF
predictions, retained margins, named reports and JSON/text output. This is
synthetic method evidence; it does not change the no-exposure Table20.5 design,
validate a new book illustration, cover exposure in random-effects/panel/weighted
commands, or resolve the printed Table20.6 discrepancy.

## Additional IV method evidence (not a textbook replication)

The [MMA-IV-SIM GMM extension](../../examples/mma04linear/gmm.md)
uses a 2SLS pilot on z and z³. The HC0 estimate of the structural slope is
0.510574 (SE 0.009875), with J(1) = 0.096513. Independent R 4.6.2 projection
and whitening check the full covariance, normal and joint inference, J, score,
row order and all 10,000 predictions. Exactly identified fits reject `estat
overid` while keeping the model. The extension adds no printed cells to Table 4.4.

The [MMA-IV-SIM control-function extension](../../examples/mma04linear/control_function.md)
uses all 10,000 saved rows with z, z³ or both as excluded instruments.
Structural slopes agree with 2SLS. Base R two-stage QR and centered differences
check 376 statistics including 172 joint covariance cells and 60,000 augmented
predictions and residuals. The synthetic 120-row design additionally tests
one-way clusters, both intercept policies, rank and key failures. The stacked
uncertainty deliberately differs from the older conditional OLS calculation.
This adds no printed cells to Table 4.4. Nonlinear stages, multiple endogenous
variables and weak-identification inference for this residual test remain open.

The external AER `ivreg` CigarettesSW example is specified and reproduced in
[`examples/cigarettes_iv/`](../../examples/cigarettes_iv/README.md). The script
selects all 48 states observed in 1995, orders state codes, and fits log packs on
log real price (endogenous) and log real per-capita income with an intercept;
excluded instruments are real sales-tax difference and real cigarette tax.
The README records source URL, CSV checksum and exact numerical/sample contract.
Independent R 4.6.1 QR fits yield coefficients (9.8949555411551628,
0.2804048250834234,-1.2774241334272722), Sargan N*R²=0.3326221419365246,
chi-square DF=1, p=0.5641191400175745; native replay matches within 1e-12 absolute
tolerance. The statistic is N*(u'P_Z u)/(u'u), not an N-K-corrected variant.

`estat overid` uses retained structural residuals/design without refitting or
mutating state. Numerical tests additionally validate two-endogenous,
three-/four-instrument, intercept/no-intercept fixtures and independent chi-square
tails; runtime/CLI cases cover exact retained indices, current-data changes,
just-identification, undefined variance and stop-before-export.
Inference is homoskedastic, correctly specified maintained model, conventional
strong-identification asymptotics. Failure to reject does not prove instrument
validity. The [two-step GMM extension](../../examples/cigarettes_iv/gmm.td)
uses these 48 states and then 96 observations across two waves, with income
and an additional year control in the pooled fit. An independent R reference
checks the J statistics (0.334736 and 0.061916 with one df), fixed-weight
sandwiches, Wald tests and predictions. The [derivation](../../examples/mma04linear/gmm.md)
explains the shared value with each matching pilot score. Independent-row robust parent
fits now use a separate Wooldridge residualized-instrument score, not Sargan:
[`robust_overid.td`](../../examples/cigarettes_iv/robust_overid.td) uses the same
48-state design and structural residuals. With L=4, K=3 and q=1, independent base
R4.6.1 SVD/lm.fit gives chi-square(1)=0.3347358817061415 and
p=0.5628836468492445; native values match at 1e-12 absolute, along with all ordered
state identities/240 prepared cells and the pinned source hash. The score OPG is
uncorrected (factor1), not parent HC1. It projects the full instrument space off
Xhat=P_Z X, uses exactly q=L-K complement directions and regresses ones on their
products with structural residuals, without an intercept. Five independent R
synthetic designs validate q1/q2, mixed first stages, single/multiple endogenous,
intercept/no-intercept/no-control cases and native instrument-coordinate/unit
invariance at 1e-11 absolute. See the
[reference and checker](../../examples/cigarettes_iv/README.md#independent-row-robust-overidentification-score).
Retained state/failure and CLI/script tests cover rank/DF/undefined-score failures
without silently lowering q or running later file effects. A one-way clustered
extension groups the same residualized-instrument scores and uses their CR0
outer-product covariance with factor 1 (no parent CR1 multiplier), requiring
G>q and full covariance rank. A separate base-R 4.6.2 SVD reference covers 40
rows, 10 groups, shared group shocks, q=1/q=2, multiple endogenous regressors
and a no-control design. It returns q=1 statistic/p=0.5767918743903001 /
0.4475725583094755; q=2 with multiple endogenous regressors
0.9078062533814221 / 0.6351442587920135; and q=2 without controls
2.94293227537329 / 0.2295886297663257. Native statistic/tails match within
1e-11. See the [independent reference](../../crates/tabdat-stats/tests/fixtures/robust_overid_score_reference.R)
and [contract tests](../../crates/tabdat-stats/tests/robust_overid_score.rs). The
chi-square(q) reference assumes independent many-group asymptotics and provides
no few-cluster guarantee. Cluster variable/group count remain attached to the
retained result after current-data changes. These score tests are not Hansen J,
weak-IV or survey inference. This remains method evidence only, not a completed
textbook illustration.

The same exact sample/design additionally supports joint homoskedastic
`estat endogenous`, using the independent
[`reference_endogenous.R`](../../examples/cigarettes_iv/reference_endogenous.R).
Restricted/innovation-augmented OLS RSS are 1.578794093504594 and
1.475890440962176; Wu–Hausman F(1,44)=3.067816272944078, p=0.08682504624130956.
Native F/tail match at 1e-12 absolute tolerance with the same pinned state IDs.
The R script distinguishes an unimplemented HC0 contrast F=3.823467179945732,
not an alternate target for the classical test. Tests additionally cover five
R synthetic just-/overidentified, multiple-/single-endogenous, control/no-control,
intercept/no-intercept designs, unit invariance, null/rank/DF/degenerate-variance
cases and retained state/reporting. All m declared endogenous regressors are
jointly tested with N-K-m denominator DF, conditional on valid instruments and
the maintained model; no 2SLS refit or current-data rescan occurs. The conventional
F is not weak-IV-robust coefficient inference; exact finite-sample F additionally
requires conditional normality. The separate
[`robust_endogenous.td`](../../examples/cigarettes_iv/robust_endogenous.td)
now adds HC1 augmented-OLS joint innovation Wald inference: independent base
R4.6.1 gives chi-square(1)=3.504844914950468, p=0.06118957434570806 and correction
48/44, matched at 1e-12 absolute alongside every ordered state ID/240 prepared
cells by the [replay checker](../../examples/cigarettes_iv/check_robust_endogenous.py).
One-way clustered parent fits use grouped auxiliary scores and
G/(G-1)*(N-1)/(N-Kaux), with Kaux=K+m, not parent IV K. Five independent base-R
synthetic designs validate ten HC1/CR1 statistic/tail pairs (1e-11 absolute),
unit invariance, intercept/no-control variants and joint one/two-endogenous
just-/overidentified designs. Result metadata distinguishes correction DF from
the asymptotic chi-square(m) reference; singular Wald covariance is an error.
The command retains exact fit sample/group IDs across current edits without
mutating model/data. These conventional joint tests require valid instruments,
the maintained linear model and strong identification; clustered inference
needs independent growing groups, not a few-cluster guarantee. Robust score/GMM
C and subset tests, and any other inference required by exact illustrations,
remain unfinished, not excluded. **This is method evidence only: no Cameron–Trivedi illustration
row changes status or becomes validated because this external example works.**

## Additional clustered binary method evidence (not a textbook replication)

The [Bangladesh contraception example](../../examples/contraception_cluster/README.md)
uses the external `mlmRev::Contraception` CSV: N=1,934 women, 759 events, 60
districts; pooled unweighted logit/probit on an intercept and provided centered
age, clustered by district. Source checksum, preparation, scripts and independent
R4.6.1 numerical/prediction evidence are recorded there. All 1,934 person/group/
outcome/design/prediction records and 50 covariance/coefficient/delta-AME/Wald
quantities match (the omnibus extension is in PR #274); eight synthetic clustered family/design references validate
full covariance/normal inference. Singleton/relabeling, missing clusters,
wide-ID preservation, retained state and CLI failures have native coverage.
[PR #273](https://github.com/SaehwanPark/tabdat-explore-rs/pull/273) adds this
G/(G-1) cluster-score sandwich with converged observed-information bread.
Inference is asymptotic normal with independent clusters, not G-1 t or a
small-cluster coverage guarantee. LR p/reference are unavailable. This does
not fit a random-effects model, supply survey/design-based inference, or
validate any book illustration; the chapter-24 linear/Poisson requirements
and remaining binary work stay explicit.

## How to turn a seed into an implementation contract

Before implementing the chosen illustration, record alongside its test/fixture:

1. **Identity:** edition, chapter/page/table or figure, author program URL/name and
   relevant commands; retain source version/hash when available.
2. **Data:** origin, access/redistribution terms, ingestion/conversion steps,
   schema, labels, ordering and inspectable preparation script. If original data
   cannot be redistributed, document acquisition and keep a small synthetic
   regression fixture; that fixture alone does not validate the original example.
3. **Statistical contract:** outcome, design/reference levels, instruments or
   panel/survey structure, exact sample/exclusion rules, weights, estimand,
   parameterization, covariance corrections, degrees of freedom and diagnostics.
4. **Reference:** independent software/version, capture script or retained output,
   coefficients/covariance/inference/predictions/effects and justified tolerances.
   Compare samples/design before interpreting numerical disagreements.
5. **User workflow:** executable TabDat script, terminal and structured reporting
   appropriate to the slice, result export/plots when required by the illustration,
   and important invalid-input/convergence/state failure cases.
6. **Evidence/status:** links to implementation, tests and artifacts; explicitly
   list options/results still missing. Record files/tests/deviations at handoff.

Do not create a large document suite for each command: an inspectable script,
fixture/reference metadata and focused tests can carry this contract. Use existing
crate boundaries and fixture conventions; no new harness is required.

### Status and completion rules

- **Planned:** no complete executable replication; parser support does not advance it.
- **In progress:** bounded scope is specified and work exists, but required results
  or evidence are incomplete. Enumerate the remainder.
- **Blocked:** record a specific data, identification, numerical or interface blocker
  and the next action; do not invent missing reference semantics.
- **Validated:** the specified illustration executes end to end, with exact
  sample/design checks, independent numerical comparisons and required
  interpretation/reporting evidence linked. This validates only the named scope.

Splitting a partial replication into a validated narrow row plus planned remaining
rows is acceptable; hiding the remainder is not. Any exclusion from the empirical
book target requires an explicit product-scope decision and rationale. Prefer an
equivalent Rust-native analysis over source-language syntax parity. No runtime
Python/R dependency is permitted; development-only reference capture is allowed.

## Sources

- [Authors' book supplement][supplement]: programs, data and output.
- [Authors' chapter outline][outline] and part summaries: method-family scope.
- [Authors' empirical dataset index][data]: seed locators and file leads above.

[outline]: https://cameron.econ.ucdavis.edu/mmabook/mmaoutline.html
[data]: https://cameron.econ.ucdavis.edu/mmabook/mmadata.html
[supplement]: https://cameron.econ.ucdavis.edu/mmabook/mma.html

### MMA-PANEL unbalanced Gaussian ML sensitivity evidence

The [explicit MOM sensitivity cohort](../../examples/mma21p1panel/README.md)
retains4,738 rows/532 people with T_g5–10, preserving source order/identity.
Native ML uses each retained T_g, re-estimates the variance-weighted null, and
reports joint beta/log(sigma_e²)/log(sigma_u²) observed information. R4.6.1 /
nlme3.1.169 and numerical Hessians validated65 reported quantities and52,118
exported cells; 531 synthetic comparisons cover singleton, shifted/interleaved
and boundary cases. Existing balanced/interior and boundary evidence remains.
Runtime failure/sample-state and text/JSON/export tests protect the full workflow.
Absolute1e-9/nonzero-tail relative1e-8 tolerances are unchanged. This is method
and changed-sample sensitivity evidence, not a new published Table21.2 row.
Updated balanced/unbalanced R references add 65 component-uncertainty comparisons
across positive-interior and zero-boundary fits; the full synthetic fixtures now
contain 531 scalar comparisons. Positive interior components use
delta-method SEs and exponentiated log-Wald intervals from joint observed information;
the zero unit-variance component has no regular interval. The full-source audit
compares65 reported quantities, including10 component-uncertainty values and both
unit-variance LR values, plus52,118 exported cells across4,738 rows. Robust ML
inference and panel diagnostics remain required; no whole-table/family
completion or global optimizer guarantee is implied.

### MMA-COUNT current-row probability method extension

Bounded `predict ..., pmf(k)`/`cdf(k)` for integer0..100000 or the current numeric
cutoff variable adds conditional PMF/CDF values on current predictors/offsets
under Poisson/NB2 laws. Missing cutoffs return NULL; negative, fractional or
greater-than100000 values fail atomically. Above99, a prediction may add at most
10,000,000 cutoff increments across rows with usable model inputs. This is a method
extension of the existing Table20.5 mean-model specifications, not new printed
coverage. The [complete synthetic workflow](../../examples/count-probability/README.md)
validates308 base-R helper probabilities,432 fixed-cutoff and144 row-specific
offset-fit probabilities, including changed predictors/offsets, reversed order
and three covariance choices. CLI exports match across text/JSON and covariance
choices. Raw state/sample/labels, missing/overflow/zero-mean limits and atomic
failures, including the expanded-work guard, are covered; no distributional
guarantee follows from robust covariance. Pointwise current-row PMF/CDF delta SEs
and logit-Wald intervals use the covariance selected by the retained fit
(including joint beta/lnalpha for NB2); discrete equal-tail future-count
intervals condition on the fitted mean and NB2 alpha without parameter
uncertainty. Base-R finite differences, R quantile/coverage references and
runtime covariance/offset/exposure controls are recorded in the
[workflow](../../examples/count-probability/README.md). Formal calibration and printed
Table20.6 NB2 reconciliation remain unresolved. Current-row response, unscaled
Pearson and deviance residuals are separately validated for Poisson/NB2 against
a 36-row base-R `glm`/MASS `glm.nb` reference with changed current outcomes,
predictors, offsets/exposures and model/robust/cluster covariance. The
[synthetic count-residual workflow](../../examples/count-residuals/README.md)
records exact formulas and independent R output. Runtime and CLI contracts cover
NULL inputs, zero-mean boundaries, covariance invariance, invalid count domains,
collisions, empty data and failure atomicity. Residuals do not apply Pearson
scale corrections, studentization or leverage, and do not establish formal
goodness-of-fit. This is method evidence, not another textbook illustration.
Underlying count-fit contracts are preserved.

### MMA-PANEL p719 classical FE–RE Hausman comparison

[Native bounded workflow and reproduction](../../examples/mma21p1panel/classical_hausman.md):
5,320 MOM rows/532 people, lnhr on intercept and lnwg, balanced nonclustered
Swamy–Arora RE and same-owned-sample FE. Independent R/plm checks12 estimates,
variance differences, sample counts and chi-square inference, and58,520
original/design/prediction cells. Chi-square(1)=13.7259113889, p=0.0002115161044;
the author log prints13.73 and0.0002. A synthetic plm fixture and failure/state
checks cover unsupported or invalid cases; negative and cancellation-dominated
covariance differences fail rather than being repaired. This is model-based,
requires RE efficiency under the null and is not robust to within-person
correlation; default Swamy–Arora multivariate/unbalanced, ML and clustered native comparisons remain
unimplemented. Neither the overall panel illustration nor the book inventory is
complete.

### MMA-PANEL p719 robust auxiliary Hausman comparison

The [complete composed workflow](../../examples/mma21p1panel/README.md) validates
§21.4.3 p719 / March2005 mma21p2panmanual.do block7 on all5,320 MOM rows/532 people.
Joint-finite means, balanced Swamy–Arora theta and the auxiliary within-wage
restriction use existing SQL/OLS cluster covariance (K3) and native F(1,531)
inference. H=t²=1.649507405254, F p=0.199586037144; the asymptotic chi-square
tail is distinguished. Conventional covariance subtraction is not used under
within-person dependence. Independent R/plm/sandwich checks39 quantities and
95,760 raw/design/prediction cells at unchanged tolerances; separate float32
input matches8 selected author-printed facts. Small interleaved/excluded-unit
fixtures, sample/rank/theta guards and export failure/identity checks complete
the workflow. This composed comparison is separate from the bounded classical
native `estat hausman` above; neither supplies arbitrary model selection,
general Hausman testing, bootstrap or full panel coverage.

### MMA-MISSING-LINEAR supplied-imputation marginal pooling

[Bounded pooling](../../examples/mma27p1milinear/rubin_pooling.md) validates
large-complete-DF Rubin within/between/total variance and scalar t inference
against R on ten rounded per-imputation marginal estimates/SEs from the case1 SAS
log (48 fields, max absolute3.35e-10; all30 displayed source pairs bound). Exact
zero-between normal limits and small-DF synthetic controls are also tested.
A [Barnard–Rubin sensitivity report](../../examples/mma27p1milinear/barnard_rubin_pooling.md)
uses the common residual DF 997 shown for each regression to compute adjusted
Student-t inference (45 fields, maximum absolute difference `6.82e-13` from
Base R). The author MIANALYZE call omits EDF. A separate two-imputation
control checks below-one DF with a finite heavy-tailed interval and the
zero-between-variance limit. Completed imputed datasets are unpublished.
The [native case-1 chain](../../examples/mma27p1milinear/normal_mi.md) generates
ten completed datasets from the 1,000 observed rows over 9,501 joint-normal
sweeps. Independent Base R checks 10,000 completed row identities and copies
of observed values, 60 per-fit numerical fields (max `1.27e-14`) and 45
pooled fields (max `1.82e-12`). A short-chain replay independently checks
all three missingness patterns. General convergence diagnostics, additional
models and joint inference remain open.

### MMA-PANEL AR1-working Gaussian GEE companion

[Source-specific composition](../../examples/mma21p1panel/ar1_gee.md) validates
all5,320 MOM source/prediction rows and4,788 keyed annual pairs, legacy Pearson
AR1 rho/RSS-N scale, full working and G/(G-1) person-sandwich covariances,
normal inference and532 unit scores. R gee4.13.30 and independent dense10x10
matrix/score iteration check17 fit and26 inference quantities/all5,320x13
source/prediction and532x6 score cells;25 author facts match printed precision.
Positive/negative/zero-correlation controls, actual singular rho=±1, key/rank/IO,
injected convergence and unit-variance failure and retained pooled OLS are tested.
The historical bootstrap command omits `t(year)`; its execution semantics
remain open. The period-standardized
unstructured extension below is executable, but its formula/output differ from
the source's current Stata definition; exact parity, historical bootstrap reporting and
remaining book inventory stay open.

The [native AR(1) `xtgee` workflow](../../examples/mma21p1panel/native_ar1_gee.md)
retains the marginal fit for current-row prediction and separately stores both
covariance reports. Dense Base R 4.6.2 validates all 5,320 source/prediction
rows, 100 correlation entries, both full covariance matrices and 28 inference
quantities. The native sandwich sums the outer products of 532 independent R
unit influences without the historical-comparison G/(G−1) multiplier. Two
interleaved 32-person controls exercise positive and negative rho. Runtime
checks cover exact integer times, keyed order, duplicates, missing rows and
fit-state preservation. The [explicit-time B500 bootstrap](../../examples/mma21p1panel/ar1_gee_bootstrap.md)
refits coefficients, Pearson scale and rho under distinct-copy sampling.
It independently checks all 500 refits, 266,000 ordered indices and all
original predictions. The historical time-option omission and draw
semantics remain open.

The [native four-fit comparison](../../examples/mma21p1panel/gee_comparison.md)
validates eight named working/raw-entity-sandwich covariance reports in
the two P4 coefficient-table orders. It checks all 5,320 source rows and
both prediction columns from each fit against independent Base R references.
The full historical table and bootstrap output remain separate requirements.

### MMA-PANEL exchangeable-working GEE companion

[Source-specific composition](../../examples/mma21p1panel/exchangeable_p4.md)
reuses the original balanced MOM legacy-Pearson Gaussian PA workflow and adds
its G/(G-1) person-sandwich matrix, normal p/95 and slope chi-square report.
R gee4.13.30/dense score reference validates all5,320x13 source/prediction cells,
532x6 score cells,19 P4 fit and26 inference fields;25 P4 author facts match
printed precision. Positive/negative rho controls, prerequisite/input/guard and
six export-collision tests preserve original four exports and retained OLS state.
Unresolved-zero-score and exhausted-iteration tests inject the relevant failure;
they are not observed original-sample failures. Bootstrap source reports72 of
500 requested replications; AR1 bootstrap, exact Stata unstructured
formula/output parity, historical bootstrap reporting and remaining book inventory remain
required.

The [native exchangeable B500 adaptation](../../examples/mma21p1panel/exchangeable_gee_bootstrap.md)
refits each distinct-copy whole-person draw. It reports empirical covariance,
percentile intervals and per-draw coefficients, scale, rho and observation
counts. The 72-of-500 historical log discrepancy remains open.

### MMA-PANEL independent-working Gaussian GEE companion

[Source-pinned GLS inventory](../../examples/mma21p1panel/gls_inventory.md) and
[bounded workflow/evidence](../../examples/mma21p1panel/independent_gee.md):
5,320 original person-years/532 complete people, lnhr on intercept/lnwg;
RSS/N working and G/(G-1) person-score full covariance, normal coefficient/
slope-chi-square inference. Base-R QR/score reference checks18 fit and26 inference
fields, all5,320x13 source/prediction cells and532x6 person-score cells; two
32-person controls, failure/no-clobber and retained-OLS-state tests apply.
Independent source hashing binds42,560 raw cells; text/JSON exports match.
A separate float32-input hypothesis matches24 author-log facts without replacing
canonical raw-double tolerances. Author independent/exchangeable bootstrap logs
request500 but report72 per coefficient; unstructured bootstrap is commented
out and its final matrix listing fails. Other GLS blocks, historical source
precision/bootstrap parity and whole Chapter21/book coverage remain open.

The separate [native independent `xtgee` workflow](../../examples/mma21p1panel/native_independent_gee.md)
retains actual Gaussian identity-link GEE state on the same5,320 rows/532 people.
Base-R4.6.2 QR/group-score checks cover the full working/raw-sandwich matrices,
28 inference values, all5,320 source-ordered predictions and42,560 original
source cells. The native raw sandwich has no finite correction; with the same
sample and scores it is the P4 composition's `G/(G-1)` covariance multiplied by
`(G-1)/G`. It does not claim exact Stata output parity. Unbalanced groups and
singletons, parser/wire compatibility, named covariance reports, predictions
and atomic rank/zero-scale failures have focused contracts. The period-
standardized unstructured variant below remains a separate estimator and
evidence item.

### MMA-PANEL paired Gaussian bootstrap matrices

**P4-IND-BOOT, P4-EXCH-BOOT, P4-AR1-BOOT and P4-REPORT, MMA §21.5.5.**
[Three native SE listings](../../examples/mma21p1panel/gee_bootstrap_matrices.md)
use the same 532 complete persons × 10 years, intercept and log wage design,
seed 10001 and first-seen person order. Each replicate keeps distinct copies.
Independent working uses pooled OLS. Exchangeable and explicit-year AR(1)
refit correlation and scale. Python verifies the seeded stream and R checks
all 1,500 ordered coefficient pairs, B−1 covariance, biases and type-7 limits.
The six original estimates agree with the bootstrap log. No logged matrix
SE agrees. The source reports 72, 72 and 500 usable replicates. A two-block
KISS32 sensitivity with a hypothetical maximum of four copies reproduces
the count 72 but fails all four associated SEs. The unstructured bootstrap
was commented out and its listing failed with `r(111)`. An invalid sample or
destination leaves the active fit and registry unchanged.

### MMA-PANEL four Gaussian working structures with adjusted reports

**P4-LOAD and P4-REPORT, MMA §21.5.5.** [Run the two comparisons](../../examples/mma21p1panel/gee_p4.md)
on 532 complete persons × 10 years. Use `sandwich(adjusted)` to multiply
the full unit-score covariance by 532/531. The working choice, slopes and
marginal predictions stay fixed. Independent, exchangeable, AR(1) and pooled
unstructured adjusted wage SEs are 0.029268, 0.051543, 0.037176 and 0.050134.
The last score gives 1983 zero weight. R checks eight full matrices, normal
inference and Wald tests, plus 42,560 prediction cells. Both tables match
40 printed numbers and 56 blanks. Source summaries match 40 fields and
detailed reports match 116 of 120. A separate binary32 input QR calculation
reconciles two independent slope entries and two interval endpoints.
Incomplete keys or source fields fail before estimation. The final logged
unstructured update and the historical resampling issues remain separate.

### MMA-PANEL pooled unstructured sensitivity

**P4-UNSTRUCT, MMA §21.5.5.** [Pooled positive pivots](../../examples/mma21p1panel/pooled_pivot.md)
use the complete 532 × 10 MOM panel for scale RSS/N and residual moments.
The initial moment matrix is indefinite. Positive diagonal pivot selection
leaves 1983 with zero score weight at convergence. The estimated slope is
0.091002334, with working SE 0.013771169 and raw unit SE 0.050087300.
Multiplying the sandwich covariance by 532/531 gives SE 0.050134441.
The working and corrected comparisons match 30 detailed log entries.
Four of eight updates agree directly and binary32 reconciles both initial
updates. The last updates round to 4.229e−7 versus 4.230e−7. Historical
pivot handling remains unconfirmed. A dense R calculation checks score
and covariance matrices, normal and Wald inference and 11,280 prediction
values on the original and interleaved synthetic samples. The latter
selects six score periods. A collapsed pivot set fails with state preserved.
The standard errors condition on the selected periods.

### MMA-PANEL period-standardized unstructured Gaussian GEE variant

The bounded native [`xtgee corr(unstructured)` workflow](../../examples/mma21p1panel/unstructured_gee.md)
fits all5,320 original MOM person-years/532 people/10 years, retains a distinct
Gaussian GEE state, and provides current-row marginal predictions and explicit
working/sandwich named reports. The selected working matrix standardizes each
residual cross-moment by its two period-specific residual scales. It requires a
balanced complete sample, a positive-definite matrix and convergence; there is
no clipping or projection. The uncorrected panel sandwich uses multiplier1.0.

A separate Base R4.6.2 implementation checks the native selected formula on the
source data:100 working-correlation entries,8 full covariance entries,24
coefficient-inference quantities and31,920 source-ordered prediction values.
The source SHA256 is
`2fe194d6113e5790a008adcac1ca168be5531924b40349a810a6683aef800d77`. T=2/T=10,
physical row permutation, incomplete/duplicate periods, singular correlation
and retained-state failures have focused tests. This is a native/reference
calculation cross-check, **not independent validation of the estimator against
Stata or a converged statistical-package fit**.

The native MOM slope0.0910990841, working SE0.0134302714 and uncorrected
person-sandwich SE0.0393844960 differ from the author-log0.0910023,
0.0137712 and0.0501344. The current Stata manual's pooled residual-square
denominator is a different formula; its direct moment matrix is not positive
definite at the initial pooled-OLS coefficient on this source. `gee`4.13-30 and
`geepack`1.3.13 under R4.6.2 did not give a converged fit for that calculation on
MOM. Exact Stata parity, independent external validation of this selected
product variant, the commented-out unstructured bootstrap, full mixed
reporting and whole Chapter21/book coverage remain open. The author header's
Table21.6 versus executable Table21.7 discrepancy is preserved.

### MMA-PANEL combined residual snapshot and summary

The [bounded joint residual workflow](../../examples/mma21p1panel/residual_summary.md)
fits pooled, within FE and balanced RE on all 5,320 source rows. It uses
`predict ..., e` after both FE and RE, reports 55 overall/year summaries
and retains final RE prediction state. Independent QR/full-dummy QR/plm checks64 fit fields and all
5,320x30 cells/summaries. A separate plausible float32 path matches53 author
counts and211 of212 printed numeric facts; the near-zero overall RE mean differs
by8.38e-14 and its exact last historical digit remains unexplained. Source-keyed
long form is equivalent for checked sample/results, not generic DTA identity.
External FD `mom` identity and full chapter/book coverage remain open.

### MMA-PANEL 1979 cross-sectional regression

The [bounded 1979 workflow](../../examples/mma21p1panel/cross_section_1979.md)
selects one row for each of532 complete people, fits intercept OLS with classical
N−2 covariance/t inference and slope F test, retains state and exports source/
prediction rows. Independent R QR checks29 fields and all532x11 cells; a separate
plausible float32 storage path matches12 printed author fit facts without widening
the canonical raw-double tolerance. The external FD `mom` binary identity and
full chapter/book coverage remain open.

### MMA-PANEL individual log-hours lag correlation examples

The [bounded within-person workflow](../../examples/mma21p1panel/individual_autocorrelation.md)
uses nine adjacent annual pairs per person, independently checks4,788x12 source/
lag cells and all532 R `cor`/table cells, and matches the two author-log examples
at printed precision. Per-person centering avoids cancellation for near-constant
series; population SD>1e-12 is an explicit resolution bound. It is descriptive,
not a serial-correlation test. Full chapter/book coverage remains open.

### MMA-PANEL annual first-difference correlation matrices

The [bounded annual-FD composition](../../examples/mma21p1panel/fd_residual_correlations.md)
uses4,788 explicitly adjacent within-person pairs, intercept OLS, three9x9
across-person matrices and retained slope lincom. Independent R QR/`cor` checks
25 classical/lincom fields, all4,788x17 pair/prediction cells and243 matrix cells;
108 author-log correlations match to four decimals. A separate plausible float32
path matches12 printed author fit facts, while raw-double R tolerance remains
fixed. The historical external `mom` binary identity/order remains unknown;
only checked sample/outputs have a justified source-derived equivalent. The
workflow requires population SD>1e-12 per differenced year/series and is
descriptive, not a serial-correlation test or covariance correction.

### MMA-PANEL observed-level year-pair matrices

The [bounded observed-level workflow](../../examples/mma21p1panel/level_correlations.md)
reports200 Pearson cells for lnhr and lnwg across the same532 complete people.
Independent R `cor` checks every5,320 source row and all200 table/export cells;
90 author-log off-diagonals match at printed four-decimal precision. The output
is descriptive, not an inferential serial-correlation test. The external FD
`mom` binary identity remains open.

### MMA-PANEL RE idiosyncratic residual correlation matrix

The [native prediction workflow](../../examples/mma21p1panel/random_effects_residual_correlations.md)
fits Swamy–Arora RE-GLS on 5,320 MOM rows and 532 people. It predicts
`theta`, `u`, `xbu` and `e` alongside population xb and residuals.
Each unit effect uses its original mean population residual times
T sigma_u²/(sigma_e²+T sigma_u²). Independent R/plm `ranef` checks 30 RE
fields, all 5,320 by 24 exported cells and 100 correlations of `e`.
All 45 printed off-diagonals agree to four decimals. Correlations describe
cross-year dependence. The external FD `mom` binary identity remains open.

Separate [dense R tests](../../crates/tabdat-stats/tests/fixtures/random_effects_unit_predictions.R)
check 48 random intercepts and 48 weights on unequal-count GLS and ML
designs including singletons, shifted interleaving and zero unit variance.
The runtime checks key types, missing and excluded IDs, current edits,
covariance invariance and failure atomicity. No unit intervals are supplied.

### MMA-PANEL Table21.4 within-FE residual correlation matrix

The [bounded source workflow](../../examples/mma21p1panel/within_residual_correlations.md)
fits classical within lnhr~lnwg on all5,320 MOM rows/532 complete people and
reports all100 year-pair Pearson correlations of conditional FE residuals across
people. Independent full-dummy R QR/cor checks25 normalized-covariance/fit/
inference fields, all5,320x13 source/prediction cells and100 matrix/table cells;
all45 author-log off-diagonals agree to four decimals. The [source inventory](../../examples/mma21p1panel/residual_inventory.md)
separates RE, FD, level and individual-series checks from the unresolved
external `mom` reload. Descriptive correlation is neither a formal
test nor a covariance correction; this does not complete the chapter.

### MMA-PANEL Table21.3 pooled residual correlation matrix

The [bounded source workflow](../../examples/mma21p1panel/pooled_residual_correlations.md)
fits pooled lnhr~lnwg on the original5,320 MOM rows/532 complete people and
reports all100 year-pair Pearson correlations of residuals across people. R QR/
cor checks25 fit/inference fields and all5,320x11 source/prediction cells and100
matrix/table cells; all45 author-log off-diagonals agree to four decimals. The
[source inventory](../../examples/mma21p1panel/residual_inventory.md) keeps FE/RE,
FD, level and individual-series correlations open, including the source's external
`mom` reload. Descriptive correlation is neither a formal test nor a covariance
correction; this does not complete the residual program or chapter.

### MMA-PANEL fixed-ML-theta auxiliary bootstrap

The [bounded P2-ML-BOOT workflow](../../examples/mma21p1panel/manual_ml_bootstrap.md)
freezes ML theta/person means on all5,320 MOM rows/532 complete people/T10 and
runs500 seeded whole-person quasi-OLS pairs refits. Independent R likelihood/QR
and Python indices check22 aggregate fields and all5,320x22 source/design/
prediction cells; two16-person controls cover interior/theta0 and exact native
control RNG indices. Native CLI does not expose individual refit coefficients.
This is not the separate component-refitting ML bootstrap, historical Stata stream
or a complete mixed report/chapter.

### MMA-PANEL fixed-ML-theta auxiliary covariance comparison

The [bounded P2-ML-IID/CL workflow](../../examples/mma21p1panel/manual_ml_covariance.md)
freezes native balanced Gaussian ML theta on all5,320 MOM rows/532 people/T10,
then compares ordinary and person-CR1 quasi OLS with both coefficient intervals.
Independent R profile/QR and direct covariance likelihood check66 fields and all
5,320x22 source/design/prediction cells;16-person interior and theta0 controls
cover score-equation component reconstruction and constrained boundary. Native ML
observed-information/normal inference is not auxiliary IID/t inference. Fixed-ML
bootstrap, source-labelled GLS-HC1 anomaly/full mixed report and chapter coverage
remain open.

### MMA-PANEL ordinary auxiliary Hausman comparison

The [bounded P2-HM-IID workflow](../../examples/mma21p1panel/iid_hausman.md)
uses the joint-finite balanced MOM sample (5,320 rows/532 people/T10), one
Swamy–Arora theta and ordinary K3 quasi/within OLS. The contrast is within-minus-
Between, not direct FE-minus-RE or covariance subtraction. Independent R/plm/QR
checks39 fields and5,320x18 source/design/prediction cells; two16-person controls
cover positive theta and theta0/null contrast. H=13.69034469972815; the working
F(1,5317) p=0.00021773807753413903 differs from the asymptotic chi-square(1)
p=0.00021555989719666303. Assumptions and lack of exact finite-sample guarantee
are explicit. This does not complete the combined diagnostic report, fixed-ML
comparisons or chapter coverage.

### MMA-PANEL Between seeded pairs-bootstrap method evidence

The separate [first-program B500 workflow](../../examples/mma21p1panel/between_bootstrap_b500.md)
now addresses C21-P1-BE-BOOT lines183–185 with500 native mean-record pairs refits,
18 independent R summaries/all532 ordered mean/design/prediction rows and exact
original raw inputs. A16-person control, JSON/text parity, seven forgery checks,
first-draw rank failure and file preservation are covered. It retains the manual
B200 script/default reference below; historical Stata RNG/repeated-ID/all-interval
parity and full first-program reporting remain unclaimed.

The [complete workflow](../../examples/mma21p1panel/README.md) extends the
Between-bootstrap block of March2005 mma21p2panmanual.do: equal-weight means on
all5,320 jointly finite MOM observations/532 people, then resample532 independent
mean-response/design records per replicate, B200/explicit native seed10001.
An independent Python xoshiro/SplitMix64/index oracle and base-R lm/cov/quantile
check18 scalar summaries and4,256 mean/design/prediction cells; all original
loaded cells are pinned separately. Synthetic references add1,440 exact sample
indices and76 R coefficient/covariance/SE/bias/type7-interval quantities across
multiple, no-intercept and shifted designs. This is native reproducible method
evidence, not the author's unspecified Stata draw stream or a printed bootstrap
SE replication. It does not add raw person-year/cluster/FE/RE bootstrap or complete
Chapters11–13. Any failed replicate aborts without redraw/discard. Bootstrap
reports do not replace retained fits or supply analytic test p-values.

### MMA-PANEL manual centered-FE auxiliary covariance comparison

The [complete bounded workflow](../../examples/mma21p1panel/manual_fe_covariance.md)
addresses P2-FE-IID/CL/HC1, March2005 manual source240–245/254–255. On all5,320
MOM rows/532 complete people it compares centered OLS IID, row-HC1 and person-CR1
full covariance, slope t/p/95 intervals and named reports, keeping the canonical
absorbed FE baseline separate. Generic residual DF5318 is distinguished from
cluster inference531 and canonical FE4787. Independent raw-mean/full dummy and
auxiliary R4.6.2 QR checks68 fields/79,800 source/mean/prediction cells (47,880
raw/key cells exact), exact registry sample/cluster labels and copied covariance.
Slope SEs are0.017903155989/0.060094202615/0.084970599060. Working IID/HC1 is not
claimed valid canonical FE inference; CR1 assumes independent people/adequate
asymptotics. Centered-intercept t/p floating artifacts are explicitly not
interpreted or validated. Three actual-script tests include independent160-row
interleaved references, vanishing scores, key/sample/rank/file failures and
source preservation; text/JSON prediction bytes match and owned cluster inference
survives reports/prediction columns. Ten forged outputs are rejected, including
an incomplete export trace with an old CSV still present. No new
primitive, clipping, singular joint test, historical printed-SE parity or complete
mixed canonical/auxiliary snapshot table is claimed; remaining panel/book work
stays required.

### MMA-PANEL within-transformed whole-person pairs-bootstrap evidence

The [bounded workflow](../../examples/mma21p1panel/README.md) implements block4
of March2005 mma21p2panmanual.do: all5,320 jointly finite MOM rows/532 people,
joint-case within-person lnhr/lnwg deviations, transformed OLS with intercept,
B500/explicit native seed10001, resampling532 complete people per replication.
Independent Python group draws and R lm/cov/type7 check18 bootstrap quantities
and47,880 source/transform/prediction cells, with original loaded source pinned.
Synthetic balanced/unbalanced/no-intercept/shifted designs add640 exact group
indices and285 numerical/size quantities. Native text/JSON exports are identical.
The native stream differs from historical Stata; no printed SE equality is
claimed. Fixed-transform OLS resampling is installed, not automatic FE/RE refits,
RE nuisance-component bootstrap or FE intercept inference. The transformed
intercept is numerical zero. No few-cluster or nominal-coverage guarantee;
any bad replication aborts without redraw/discard and prior fit/data stay intact.

### MMA-PANEL manual fixed-GLS-theta auxiliary covariance comparison

The [bounded workflow](../../examples/mma21p1panel/manual_gls_covariance.md) addresses
P2-GLS-IID/CL/HC1 source264–269/278–279, keeping original Swamy–Arora components/
theta fixed across quasi OLS IID/row-HC1/person-CR1 covariance. It validates both
coefficients/intervals, full matrices and exact named sample/cluster provenance;
native population normal inference/intercept scale is separate from auxiliary
t(5318)/cluster t(531). R4.6.2/plm2.6.7 raw mean/QR/score references check120
original quantities and122,360 source/component/population/quasi prediction cells
(47,880 raw/key cells exact); two independent160-row interior/theta0 controls
add240 fields/7360 cells. Original theta0.5847092377438329; slope SEs are
0.013631220624/0.042689677760/0.051401584845. Signed negative raw_u is preserved,
truncated only for admissible component/theta construction, not clipped to fix
covariance discrepancies. Three actual-script tests cover both controls, late
owned inference, text parity, seven invalid key/sample/component-design cases,
file/source preservation and no full-joint inversion requirement. Thirteen forged
numerical/provenance/source/partial-export/boundary traces are rejected. Coarse exact
dyadic controls avoid the reproduced R decimal-parser ULP trap without weakening
raw equality/tolerances. Not component refitting, ML information, exact nominal
coverage, historical printed-SE parity, native RE snapshots or complete mixed
reporting; source GLS-under-ML-HC1 labels and required panel/book gaps stay open.

### MMA-PANEL fixed-theta RE-GLS whole-person bootstrap evidence

The [bounded workflow](../../examples/mma21p1panel/README.md) implements block5
of March2005 mma21p2panmanual.do: all5,320 MOM rows/532 people, guarded balanced
joint cases, Swamy–Arora theta estimated once, ordinary transformed OLS with
intercept, whole-person B500/native seed10001 bootstrap. The transformed intercept
is (1-theta)*population alpha. R/plm independently checks theta and original
parameter scaling, then independent group draws and R lm/cov/type7 validate18
bootstrap quantities plus theta,95,760 identity/design/prediction cells and all
original loaded rows. Text/JSON exports are identical. Synthetic interleaved
24-row evidence adds18 bootstrap quantities/432 cells and failure/export cases.
This conditions on fixed theta, not native RE variance-component re-estimation
or unconditional nuisance inference, historical Stata RNG/printed-SE parity,
few-cluster accuracy or a nominal-coverage guarantee.

### Robust joint Anderson–Rubin method extension

The [synthetic workflow](../../examples/robust-ar/README.md) validates retained
unweighted 2SLS joint nulls with auxiliary HC1/one-way CR1 Wald chi-square(q),
using unrestricted adjusted-outcome residuals, K_aux corrections and the entire
excluded-instrument block. Base R4.6.1 supplies six cases across controlled,
no-intercept and no-exogenous-control designs, with two endogenous coefficients,
three excluded instruments, explicit missingness and a separate fixed-adjusted-outcome zero-relevance check. Exact
source identities, N/K/G, corrections, statistics and tails are tested; unit/order
invariance, unchanged state and rank-limited failures are covered. The 12-group
fixture establishes arithmetic only, not few-cluster reliability. This is method
evidence advancing required IV inference, not a new textbook illustration,
robust confidence sets, robust endogenous-subvector inference, HAC or survey support.

### MMA-PANEL interior full joint unit-score ML method evidence

The [native extension](../../examples/mma21p1panel/README.md#interior-gaussian-ml-unit-score-inference)
uses the exact Table21.2 lnhr~1+lnwg design on all5,320 original MOM rows/532
people, with full joint beta/log-variance unit-score sandwich covariance and
G/(G-1). Independent R4.6.1/nlme3.1.169, dense marginal unit derivatives and
numerical joint Hessians validate53 scalar quantities and58,520 exported
source/prediction cells; all original values/IDs/order are checked against the
pinned source. Text/JSON exports are byte-identical. Four synthetic designs add292
comparisons, with exact finite-case identity, balanced/unequal counts, shifts,
interleaving and a boundary restricted null. Full-model boundaries are rejected.

Selected covariance propagates to normal coefficient/log-variance intervals and
rank-aware slope Wald chi-square inference. Both model-based LR references are
withheld. This is robust method evidence on the existing illustration's mean
design, not a newly validated printed uncertainty column, latent-variance claim,
full panel milestone, non-unit/multiway/survey inference or few-cluster guarantee.
Boundary robust ML and non-unit clusters remain unsupported; any extension must
be selected against an exact illustration. General restrictions, broader
panel diagnostics and remaining illustration outputs stay open.


### MMA-QREG original Stata precision and ordered refits

The [Stata workflow](../../examples/mma04p2qreg/original_dta.md) verifies
all nine stored fields and the one-based source position on 5,999 records
against an independent reader. The 5,006 complete cases include two valid
zeros on the log medical expenditure scale. The analysis includes classical
and HC1 OLS, three conditional quantiles with IID spacing covariance,
predictions, a 19-quantile pairs bootstrap and both SVGs.

The independent R replay on 200 shared 5,006-row samples agrees on 7,600
ordered coefficient draws, 1,672 summaries and covariance entries, 200
paired differences, 15,018 predictions, and the plotted geometry.
At the printed precision 102 log numbers agree, including all six
individual quantile coefficients and 35 of 38 joint coefficients. The
.75 intercept and both .85 terms fall outside the last place. All six
historical analytic SEs and all 38 bootstrap SEs differ. The squared
.75 minus .25 slope statistic is 53.98493 with the native stream versus
55.14 in the log. This preserves the historical discrepancy and the
distinct sampling conventions. The separate synthetic cluster checks
cover uneven sizes, repeated groups, table collisions and failed fits.

### MMA-QREG analytical uncertainty with commune keys

The [commune comparison](../../examples/mma04p2qreg/sandwich.md) extends
§4.6.4 with the directly loaded `vietnam_ex1.dta` from Chapter 24.
All six common variables match the Chapter 4 binary file in value, order
and missingness. The Chapter 4 file lacks the commune variable. The sample
uses 5,006 complete cases from 5,999 rows and 194 communes of size 1–39.

At seven quantiles, default IID spacing, independent-score HC0 and commune
CR0 use the same design, check loss and point fit. The latter two use
Hall–Sheather probability bandwidths, a raw-MAD uniform-kernel Jacobian
and normal tails without small-sample scaling. An independent quantreg
simplex and direct matrix reference verifies 560 quantities, 41,993 fitted
values and 5,006 residuals. At .1 the slope is 0.151201, with SEs
0.048037, 0.072834 and 0.104394 respectively. The commune interval includes
zero. The evidence covers sensitivity to within-commune dependence.
It does not resolve historical SEs, few-cluster inference, survey design,
cross-quantile tests or simultaneous coverage. Single groups and singular
local designs fail explicitly. See also the independent
[unequal-group fixture](../../crates/tabdat-stats/tests/fixtures/quantile-sandwich/reference.R).

### MMA-QREG profile and joint tests within a conditional quantile

The [profile extension](../../examples/mma04p2qreg/inference.md) adds
farm status and household size to log total expenditure on the same
5,006 cases. Three quantiles and three analytic covariance choices pass
324 coefficient, covariance and restriction checks against quantreg
and direct R calculations. For all 5,999 source rows, 71,988 predicted
values, SEs and pointwise 90% bounds use the commune covariance.
At the median the difference between a five-person farm household
and a four-person nonfarm household with equal total expenditure is
0.15702 log points, SE 0.07378. At .75 the two-df joint test has p
0.03856 using independent scores and 0.12222 under commune clustering.
Redundant restrictions and output conflicts fail without changing the fit.
The extension supplies no joint covariance across quantiles and leaves
the historical Stata discrepancies open.

### MMA-QREG joint IID pairs-bootstrap method evidence

The [joint household script](../../examples/mma04p2qreg/bootstrap.md) advances
mma04p2qreg.do block 3 / Figure 4.1's underlying joint fit: original 5,006 complete
ASCII records, nineteen quantiles .05, .10, …, .95, intercept/log total expenditure,
B=200 and explicit native seed=10101. Each IID row resample is shared across all
quantiles. Full joint covariance uses B-1, with marginal R-type7 percentile95
intervals and no simultaneous-coverage claim. The read-only report preserves
the retained median fit and source/design/current-row prediction workflow.

An independent Python xoshiro/SplitMix64 index oracle and R 4.6.1/quantreg 6.1 `br`
fits validate 1,672 quantities and 25,030 cohort/retained-median prediction cells;
all 5,999 raw records and source order are pinned. The original audit uses the
optimized native binary. Synthetic cases add477 joint-bootstrap quantities and
27 near-active coefficient/covariance/normal-inference checks at unchanged
1e-8 absolute / relative1e-7 tiny-tail tolerances. A reproduced near-active LP
failure now refines the same problem once at stricter solver precision without
weakening certificates, redrawing or discarding a sample. Failure/work limits,
exact fits without replicate sparsity, sample/state and native-script guards
are covered. This is IID method evidence, not survey-design inference or the
historical Stata RNG/SE column. The bounded .25/.75 slope contrast now has an
independent common-draw normal-inference reference. The native pointwise Figure4.1
workflow is documented and audited below. The single-quantile analytic
cluster covariance is covered above. Survey inference remains open.

### MMA-QREG retained quantiles and the slope test

The [joint model](../../examples/mma04p2qreg/joint.md) follows lines
93–98 of the author program on the original DTA. Retain the 5,006
complete records, 19 equations and 200 paired row resamples. The
75th-minus-25th slope contrast is 0.33823 with paired SE 0.04603.
The approximate Wald F(1, 5004) is 53.98493. The two-restriction
comparison including the median gives F(2, 5004) = 28.13935.
At log total expenditure 9.3 the fitted interquartile spread is
2.00834 log points with SE 0.03487.

All retained indices and 7,600 refit coefficients agree with an independent
draw generator and R 4.6.2 quantreg 6.1. The checker covers 61,678 joint
summaries, test quantities and profile cells including missingness.
The synthetic uneven-cluster check covers 1,261 values with G−1
reference df. Redundant restrictions, unresolved contrast variation and
missing equation names fail. Historical F = 55.14, standard errors,
three joint point estimates and the historical draw stream remain
unreconciled. This evidence establishes neither simultaneous coverage
nor a survey design correction.

### MMA-QREG Figure 4.1 pointwise slope bands and rendering

The original [March 2005 author program](https://cameron.econ.ucdavis.edu/mmabook/mma04p2qreg.do)
fits nineteen conditional quantiles .05 through .95, obtains a common IID
pairs-bootstrap covariance with B=200/seed=10101, and plots each slope with
`estimate ± 1.96 × SE` plus the same-sample OLS slope. Its bands are pointwise
normal approximations; neither the program's joint fit nor its plotted bands
guarantee simultaneous coverage.

The native [`qregplot` workflow](../../examples/mma04p2qreg/figure_4_1.md)
uses the original 5,999-row/5,006-complete-case ASCII source, the certified
quantile LP, common IID row draws, the B−1 covariance diagonal and same-sample
OLS. R 4.6.2/quantreg 6.1 `rq(method="br")` fits and base-R OLS use an independent
Python xoshiro/SplitMix64 common-index oracle for the 200 resamples. The reference
checks all 19 point estimates, bootstrap SEs and fixed-1.96 endpoints plus OLS;
maximum absolute difference is below 1e-8. The SVG audit checks series order,
axis ranges, all 58 raw vertices and every corresponding screen coordinate at
1e-8 tolerance. The original source SHA256 is
`eb1b422fa29a096e608ff5f8912ee1b9fcecc749d227fbfd37b19d3b18db8b0b`.
The optimized source run completed in 82.50s with 61,390,848-byte peak RSS locally.
The companion independent joint-bootstrap audit pins all 5,999 records and exact
source identities, verifies all 5,006 retained cohort rows (including valid
log-outcome zeros) and 25,030 prediction/design cells. Stata 8 RNG/SE parity,
survey-design inference and WMF/pixel parity are not claimed.

### MMA-QREG finite-grid simultaneous slope bands

The [sup-t extension](../../examples/mma04p2qreg/bands.md) uses the
Chapter 24 binary file with commune IDs on the same 5,006 households.
IID row resampling at the 19 original quantiles gives a 95% critical
value of 2.89881. Restricting the family to .05, .1, .25, .5, .75,
.9 and .95 gives 2.78725. Resampling the 194 whole communes at those
seven quantiles gives 2.75256. The .1 slope SE increases from 0.07882
to 0.10298. Use the common original coefficient as the center for
each quantile and the paired bootstrap SD as its scale.

R 4.6.2 and quantreg 6.1 simplex checks cover all three critical
values, coefficients, SEs, endpoints, OLS references, all 200 realized
cluster draw sizes and 204 rendered vertices. The synthetic control
adds a missing group key, the pointwise cluster variant and prediction
state checks. Zero or unresolved variation prevents calibration.
Coverage targets one coefficient over the chosen grid. No continuous
band, full survey correction or historical Stata resample claim follows.

### MMA-QREG synthetic whole-cluster pairs-bootstrap method evidence

The separate [synthetic workflow](../../examples/cluster-quantile-bootstrap/README.md)
checks the defined whole-cluster pairs method; it is not a reanalysis of the
Vietnam household survey. Its 103 generated rows retain 100 observations in
first-appearance order across 20 clusters (sizes 4,5,6,5 repeated), dropping
one missing outcome, one missing predictor and one missing cluster key. Eighty
fixed shared cluster draws produce replicate N from 93 to 108. An independent
R 4.6.1 `quantreg` 6.1 `rq(method="br")` reference checks all 54 coefficient
summary values, all 81 entries of the joint covariance, and six sample/draw
metadata values at absolute tolerance 2e-8. A separate two-quantile run checks
six slope-contrast estimate/inference values against the same R draws. Rust
tests also verify the RNG draw schedule, determinism,
three-cluster/work limits, runtime sample handling, JSON/text contracts and
preservation of the retained fit. This is whole-cluster pairs resampling under
independent-cluster/many-cluster assumptions; it is not few-cluster or
survey-design inference and is distinct from the Hagemann wild-gradient method
exposed by R quantreg's cluster bootstrap option. For single-quantile
analytic covariance see the [commune comparison](../../examples/mma04p2qreg/sandwich.md).
Survey inference remains open.
