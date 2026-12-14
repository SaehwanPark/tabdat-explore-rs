# TabDat Explore Rust: outcome-oriented roadmap

## Destination and current baseline

TabDat is a small, terminal-first Rust application for dependable exploratory
data analysis and graduate-level econometrics. The long-term analytical target is
the empirical work in Cameron and Trivedi, *Microeconometrics: Methods and
Applications* (MMA, 2005). This is a product commitment, not a claim that the
book or its syntax is currently supported. Equivalent native workflows are
preferred to copying Stata or Python internals.

[SPEC.md](../SPEC.md) is the current capability map. The
[coverage ledger](reference/microeconometrics-coverage.md) is the source of truth
for illustration-level status and numerical evidence. The examples directory
contains executable workflows and their local contracts. The roadmap sets
priority and acceptance direction. It does not duplicate delivery logs.

The installed baseline is a usable data-preparation, EDA and regression core.
It includes local eager CSV, Parquet and [fixed-width Stata data exchange](reference/command-results.md#saving-stata-files), scripts, terminal and JSON output,
bounded linear, IV, panel, binary, count and selected nonlinear workflows, and
reference-checked textbook slices. Parser acceptance, executable behavior,
independent numerical evidence and release readiness remain separate claims.
Remote/lazy input, broader Stata storage support, broad survey estimation,
exact survival tie methods, general posterior sampling and many textbook
illustrations remain open.

Maintain three distinct milestones:

1. **Dependable core** — usable data preparation and linear-analysis workflows.
2. **Graduate core** — representative cross-section, IV, panel and nonlinear
   analyses with diagnostics, interpretation and reproducible reporting.
3. **Textbook empirical coverage** — validated workflows for the book's empirical
   illustrations, including their samples, designs, inference and post-estimation.

The first milestone does not satisfy the second, and the second does not imply
complete textbook coverage. Missing methods remain required work when a selected
analysis needs them.

## How to select work

Choose a small, complete **load/prepare → specify → fit → diagnose/interpret →
report/reproduce** slice. Implement parsing, execution, validation and reporting
together. A parser entry, native prototype or coefficient-only estimator is not
a delivered workflow.

- Define the sample, design, parameterization, covariance and degrees of freedom,
  prediction cohort, failure behavior and independent reference before coding.
- Prefer a concrete data/analysis need over broad syntax or a generic estimator
  framework. Reuse existing crates and boundaries.
- Keep exact source, method and inference distinctions visible. Do not silently
  convert a source discrepancy into tolerance or whole-family support.
- Update the ledger and SPEC only when supported behavior or evidence changes.
  Keep detailed gates beside the example, test or ledger entry.

## Priority 1: foundations that unblock real analyses

Deliver these with the estimator that needs them.

| Outcome | Required behavior and acceptance direction |
| --- | --- |
| Reliable model design | Explicit factor levels and references, interactions and transformations, stable parameter names/order, prediction-design rules and collinearity policy. Bounded `regress`, `logit` and `probit` [two-way factor and continuous products](../examples/factor-interactions/README.md) are installed; binary product-rule AMEs retain their source values and selected covariance. Numeric `generate` composes `ln`, base-ten `log`, `sqrt` and `exp` with [arithmetic and comparisons](../crates/tabdat-reporting/src/help/topics/generate.md). Higher-order interactions and broader cross-estimator factor and effect semantics remain. |
| Deliberate samples and weights | Report exclusions and retain selected-cohort versus current-data prediction semantics. Distinguish analytic, frequency, probability and design weights. [Table-scoped survey designs, domain means and totals](../examples/nhanes-survey/README.md), [survey linear regression](../examples/nhanes-survey/regression.md), [binary regression](../examples/nhanes-survey/binary.md) and [Poisson](../examples/nhanes-survey/poisson.md) use probability weights, strata and nested PSUs with Taylor variance. WLS, diagonal GLS and one-way clustering keep their separate conventions. |
| Interpretable results | [Six-year patent elasticities](../examples/mma23p1pannonlin/distributed_lags.md) use joint model covariance and distinguish cumulative effects from lag exclusions. [Linear predictor SEs and pointwise t intervals](../examples/mma09p1np/linear.md) use the retained design and fit-specific degrees of freedom. Preserve model-appropriate diagnostics, covariance corrections, inference degrees of freedom, coefficient uncertainty and defined prediction/effect uncertainty. |
| Analytical graphics | [Terminal and SVG survival curves with pointwise limits](../examples/mma17p4duration/graphs.md), [Category counts and shares](../examples/mma15p1mnl/bar.md), [chain diagnostics](../examples/mma13p2bayesgibbs/diagnostics.md), [one to four standalone SVG lines](../examples/mma-curves/README.md), scatter plots with supplied or fitted line overlays, count/density histograms with [discrete bins and Epanechnikov overlays](../examples/mma24p2poiscluster/individual_histogram.md) and source-validated quantile-slope plots are installed. Add further fitted/residual and model-specific plots when a selected workflow has a defined output and geometry contract. |
| Reusable reporting | [Patent elasticities](../examples/mma23p1pannonlin/patent_table.md) align eight covariance reports, 2,500 whole-firm refits and four lag fits. Retain named estimates, covariance, sample provenance and model metadata without silent refits or invented restoration guarantees. Preserve stable JSON contracts. [MMA Tables 4.3 and 4.4](../examples/mma04linear/README.md) exercise named OLS, WLS, diagonal GLS and 2SLS comparisons including effective weights and instrument roles. [Patents](../examples/mma23p1pannonlin/pooled_poisson.md#named-comparison) and [pharmacy visits](../examples/mma24p2poiscluster/README.md#named-pooled-comparison) compare named model, row-robust and cluster-robust Poisson fits. Their [panel comparisons](../examples/mma23p1pannonlin/mixed_poisson.md) also retain distinct FE/RE samples, joint RE variance parameters and selected Poisson GEE uncertainty. [Poisson bootstrap ratios](../examples/mma24p2poiscluster/individual_bootstrap_ratios.md) link displayed values to the original coefficient order. |
| Reproducible data access | Keep local preparation and persistence tested. The [patent archive](../examples/mma23p1pannonlin/patent_archive.md) checks source precision, variable labels and five annual lags across `save` and `use`. The [RAND two-part comparison](../examples/mma16p3selection/twopart.md) reads fixed-width DTA directly and checks listwise correlation and sample covariance on ordered year-2 records. The [Vietnam archive checks](../examples/mma24p1olscluster/native_sources.md) verify case order, labels, text exports and two clustered models after reloading. The [Vietnam distributions](../examples/mma24p2poiscluster/individual_distributions.md) preserve source keys, variable-specific samples, quantile conventions and visit counts. Add a reproducible source conversion or native reader when an identified illustration requires it, with explicit type, label and missingness losses. |

Ordinary finite summaries must remain distinct from SQL NULL missingness. Data,
state and output failures must preserve the promised pre-failure state.

## Priority 2: graduate econometrics core

The default order is IV → binary outcomes → count outcomes → linear panels →
quantile/resampling. A concrete dependency or correctness defect can change the
order. Each row describes a bounded end-to-end outcome, not every option.

| Workflow | Minimum complete outcome |
| --- | --- |
| **IV/2SLS and GMM** | Exogenous/endogenous/instrument design, exact sample and rank checks, classical and appropriate robust/cluster inference, first-stage diagnostics, endogeneity and overidentification tests where identified, and weak-instrument-robust inference where required. [Two-step IV GMM](../examples/mma04linear/gmm.md) uses a 2SLS pilot with row or cluster scores, included controls, fixed-weight Hansen J, structural inference and named comparisons with 2SLS. [Five hours equations](../examples/mma22p1panel/hours.md) report both weight conventions for the no-intercept clustered design. The joint Wald test checks numerical symmetry on the correlation scale before factorization. [One-step and iterated 3SLS](../examples/klein-reg3/README.md) use common instruments with equation-specific first stages and structural predictions. [Linear residual inclusion](../examples/mma04linear/control_function.md) provides an alternative for one endogenous regressor with stacked system, row or cluster covariance, first-stage and residual tests and augmented predictions. [Table 4.5](../examples/mma04p4ivweak/table_4_5.md) covers four named DATA66 reports with signed model SS, three first stages and the manual Shea calculation. [`estat firststage`](../examples/mma04p4ivweak/first_stage.md) reports covariance-specific F and a classical Cragg–Donald root when defined. Bounded homoskedastic tests/sets include the DATA66 `grade76` AR projection with other endogenous coefficients unrestricted; HC1/one-way CR0 Wooldridge overidentification scores, HC1/CR1 scalar AR sets for one endogenous regressor and one to twenty-five excluded instruments, and closed robust AR projection for exactly two endogenous regressors/two excluded instruments are also installed. [Subset AR](../examples/mma04p4ivweak/ar_subset.md) tests named endogenous slopes under joint homoskedasticity and inverts one slope with an asymptotic chi-square bound. Broader robust projection, robust subset tests and conditional critical values remain. Conventional first-stage F does not certify validity. |
| **Logit/probit** | [Survey probability-weighted fits with adjusted tests and current probabilities](../examples/nhanes-survey/binary.md). Domain and separation/convergence failures, model-based/robust/cluster inference, two-way categorical and continuous interactions with retained probability/index predictions, current-row probability delta SEs and link-scale intervals under the selected covariance, delta-method average probability contrasts, continuous product-rule average marginal effects, numeric 0/1 probability changes for original sources in additive and two-way interaction designs, and retained-fit Wald tests of general linear restrictions. [The §14.2 Bayesian logit extension](../examples/mma14p1binary/bayes.md) distinguishes posterior probabilities and simulated outcomes. The source-specific §14.7.5 maximum-score workflow supports one-predictor point estimation and classification without inference. [Fractional logit and probit](../examples/mma24p2poiscluster/fractional.md) retain both endpoints and support clustered inference and conditional shares. [Exactly identified IV probit](../examples/mma04linear/iv_probit.md) distinguishes structural and conditional event probabilities with a continuous endogenous variable, a single excluded instrument and joint covariance. Higher-order interactions, overidentified or discrete-endogenous binary models, weighted fractional inference and remaining illustration outputs stay open. |
| **Poisson/NB2** | [RAND sample and tail checks](../examples/mma20p1count/visits.md). [Pointwise mean and index inference on the RAND design](../examples/mma20p1count/mean_intervals.md). [Survey Poisson with fitted mean uncertainty](../examples/nhanes-survey/poisson.md). Count-domain checks, offsets/exposure, explicit variance parameterization, model-specific diagnostics, conditional means/effects and covariance conventions, retained-fit Wald tests and linear combinations of mean coefficients, Poisson NB1- and NB2-direction score tests with selected model/row/cluster score variance, bounded model-based unclustered plus one-way cluster-robust NB2 grouped score-adjusted goodness-of-fit tests, and current-row PMF/CDF predictions with pointwise delta-method SEs and logit-Wald intervals under the retained covariance plus discrete equal-tail future-count intervals under fitted means/law and raw response, Pearson and deviance residuals on current Poisson/NB2 rows. Distinguish Poisson QMLE from distributional claims. |
| **Linear panels** | [One export of six model, sandwich and bootstrap comparisons](../examples/mma21p1panel/compact.md), [per-table panel declarations and ordered within/between transforms](../examples/mma21p1panel/declared.md), explicit unit/time keys, gaps and duplicates, [keyed lags, leads and changes](../examples/mma21p1panel/calendar.md), pooled/within/Between/FD/RE fits, [native Between with separate source and fit counts](../examples/mma21p1panel/native_between.md), [retained linear RE predictions and idiosyncratic residuals](../examples/mma21p1panel/random_effects_residual_correlations.md), [MOM sample and covariance comparisons](../examples/mma21p1panel/comparisons.md), [manual panel transformations and paired auxiliary contrasts](../examples/mma21p1panel/manual_comparisons.md), [ordered OLS draws and four manual bootstrap matrices](../examples/mma21p1panel/manual_bootstrap_matrices.md), [named comparisons and variance decompositions](../examples/mma23p1pannonlin/linear_panel.md#named-comparison), [within fit statistics and Gaussian ML SD uncertainty](../examples/mma24p1olscluster/household_comparisons.md), [population contrasts, joint tests and pointwise profile limits](../examples/mma24p1olscluster/profiles.md). Read-only [`xtdes`](commands/xtdes.md) and [`xtsum`](commands/xtsum.md) take explicit keys independently of the declaration. [Named unit-clustered FE and RE reports](../examples/mma21p1panel/clustered_reports.md) keep the selected covariance and separate residual and inference df. Broader model comparisons and diagnostics remain open. |
| **Quantile regression** | Conditional quantiles, current-row predictions, [IID, robust and one-way cluster uncertainty](../examples/mma04p2qreg/sandwich.md), [single-quantile `lincom`, `test` and pointwise profile limits](../examples/mma04p2qreg/inference.md), [retained `sqreg` with cross-quantile restrictions and equation predictions](../examples/mma04p2qreg/joint.md), a bounded whole-cluster pairs bootstrap, [ordered IID and cluster coefficient draws](../examples/mma04p2qreg/original_dta.md), `qregplot` for the MMA Figure 4.1 pointwise fixed-1.96 bands with a same-sample OLS reference, and [simultaneous finite-grid bands with row or group resampling](../examples/mma04p2qreg/bands.md). Continuous-process bands, effects and quantile treatment effects remain. |
| **Seeded resampling** | Explicit seed/stream, IID and cluster units, B−1 uncertainty, percentile conventions and failure policy. Current OLS, quantile, selected Poisson and Gaussian AR(1)/exchangeable GEE pairs bootstraps, plus panel compositions, are bounded workflows. The [matching resampling audit](../examples/mma25p2matching/bootstrap.md) separates refitted logits from fixed strata. [CPS comparisons](../examples/mma25p3extra/cps_bootstrap.md) check predictor order with common draws. The [six MOM matrices](../examples/mma21p1panel/bootstrap_matrices.md) align distinct person copies across all refits. The [four patent matrices](../examples/mma23p1pannonlin/bootstrap_matrices.md) preserve the eligible groups, copied panel identities and usable replication counts. The [three household lists](../examples/mma24p1olscluster/household_bootstrap_ratios.md) check descriptive ratios with separate historical and native draws. |

Graduate-core acceptance requires representative, independently checked workflows
across these families with interpretation and reporting. One passing parser test
or one estimator coefficient vector does not establish that milestone.

The [worker training lab](../examples/graduate/README.md) demonstrates the
graduate-core workflow on included synthetic data. It connects all six rows
through one script, comparisons of stored results, four data exports and a
chart. The [offline test](../tests/graduate_workflow.rs) uses 207 independent
numeric controls. The guide also checks the predictions and all paired
quantile draws against a fresh reference calculation. The individual rows
above link to evidence on observed data and describe the broader scope.

## Priority 3: applied microeconometrics target

Use the ledger for exact source, sample and evidence. The following summaries state
the next outcome without repeating the ledger's detailed delivery records.

| Area | Installed bounded baseline | Required next outcomes |
| --- | --- | --- |
| Choice | [Scaled choice derivatives and finite changes](../examples/mma15p1mnl/substitution.md), [current probabilities, standard errors and pointwise limits for MNL and conditional choice](../examples/mma15p1mnl/probability_limits.md), MNL with [one-outcome Hausman–McFadden diagnostics](../examples/mma15p1mnl/iia.md) and a [LIMDEP classification and delta-method audit](../examples/mma15p1mnl/limdep.md), balanced conditional logit with own and cross derivatives and delta inference, and restricted normalized/non-normalized nested choice with source audits. Native [ordered logit](../examples/ordered-logit/README.md) with joint inference, category predictions, average derivatives, numeric 0-to-1 contrasts and a [joint proportional-odds score test](../examples/ordered-logit/doctor-visits/README.md) | Broader availability and choice sets, richer models, broader effects uncertainty and remaining illustrations |
| Censoring and selection | [Theoretical conditional means](../examples/mma16p1tobit/figure.md), [Gaussian Tobit and two-step reports](../examples/mma16p1tobit/comparisons.md), [iteratively trimmed lower-censored median](../examples/mma16p1tobit/clad.md) with paired resampling, lower-truncated Gaussian ML, [joint IID Gaussian Heckman ML with analytic curvature and two-step report panels](../examples/mma16p3selection/reports.md) with declared inference/effects and [original-scale conditional and all-row means](../examples/mma16p3selection/levels.md), [condition indices and manual second stages](../examples/mma16p3selection/diagnostics.md), [RAND variance and normality checks](../examples/mma16p3selection/residuals.md) | Richer truncation/censoring, general two-part and selection workflows, and remaining illustrations |
| Survival | [Censors between failures](../examples/mma17p2kmextra/intervals.md), [Exact conditional Cox ties and score tests](../examples/mma17p4duration/exactp.md), [Efron sensitivity analysis and martingale residuals](../examples/mma17p4duration/efron.md), [Stratified Cox regression with within-group comparisons](../examples/mma17p4duration/strata.md), [Cox time interaction score tests](../examples/mma17p4duration/ph.md), [Conditional hazard comparisons and joint restrictions](../examples/mma17p4duration/ui_contrasts.md), [Hazard ratios for Table 17.9](../examples/mma17p4duration/hazard_ratios.md), [Exponential PH regression and clustered inference](../examples/mma17p4duration/native_exponential.md), [Pooled and stratified survival comparisons](../examples/mma17p4duration/tests.md), [Survival and cumulative hazard plots with aligned risk counts](../examples/mma17p4duration/graphs.md), [Per-subject histories, incidence rates and survival quartiles](../examples/mma17p2kmextra/summary.md), [MMA Tables 17.6 and 17.7 and unadjusted UI comparisons](../examples/mma17p4duration/tables.md), [Grouped unadjusted curves, risk tables and generated scores](../examples/mma17p2kmextra/sts.md), [Table-specific survival declarations, all-event and censored fits](../examples/mma17p2kmextra/declared.md), [Cox risk intervals, clustered inference and conditional predictions](../examples/heart-cox/README.md), [Strike baseline comparison, failure jumps and pointwise confidence limits](../examples/mma17p1km/baseline.md), KM/NA compositions, bounded exponential, Weibull, Gompertz and Cox/Breslow source workflows, [four exponential and Weibull heterogeneity specifications](../examples/mma18p1heterogeneity/duration_models.md), and [three-cause exponential fits with and without unshared mixing](../examples/mma19p1comprisks/exponential_risks.md), ordinary Weibull, Weibull with unshared inverse-Gaussian frailty, and Cox fits with zero-covariate Cox/Breslow cumulative hazards and Kalbfleisch–Prentice survivors, and Aalen–Johansen competing incidence with pointwise standard errors | Time scaling and origin rules, multiple strata keys, exact marginal likelihood for grouped continuous times, broader parametric and competing-risk designs, shared or other frailty models and richer diagnostics |
| Counts | [Survey Poisson with domain-specific prediction](../examples/nhanes-survey/poisson.md), [hurdle Poisson and NB2 with participation and positive means](../examples/mma20p1count/hurdle.md), [ZIP and ZINB2 with joint inference, fit diagnostics and eight current-row predictions](../examples/mma20p1count/zero_inflated.md), [Poisson/NB2 mean and log-mean confidence limits](../examples/mma20p1count/mean_intervals.md), fixed offsets and a bounded `exposure(var)` option, effects, probability bins, pointwise current-row PMF/CDF delta-method SEs and logit-Wald intervals under the retained covariance, discrete equal-tail future-count intervals under fitted means/law, raw response/Pearson/deviance residuals on current Poisson/NB2 rows, Poisson NB1- and NB2-direction score tests, unclustered and one-way cluster-robust NB2 grouped GOF tests, and selected person/cluster workflows | Household/site/multiway/panel inference, broader survey count models, broader mixture models, other formal NB tests and unresolved Table 20.6 output |
| Linear and nonlinear panels | [Conditional fixed-effects logit with unit-level inference](../examples/mma21p1panel/panel_logit.md), session declarations or explicit keys for linear panels, IV/GMM composition, balanced Hausman–Taylor panel IV, one- and two-step Arellano–Bond difference and Blundell–Bond system GMM with residual serial tests, independent/exchangeable/AR(1) and period-standardized Gaussian identity-link GEE, [pooled unstructured sensitivity](../examples/mma21p1panel/pooled_pivot.md), [group-adjusted panel comparison](../examples/mma21p1panel/gee_p4.md), [working and group-sandwich profiles, contrasts and joint tests](../examples/mma21p1panel/gee_intervals.md), [three paired bootstrap matrices](../examples/mma21p1panel/gee_bootstrap_matrices.md), [score-period changes over 500 unstructured refits](../examples/mma21p1panel/pooled_gls.md), [independent Gaussian log-link GEE](../examples/mma23p1pannonlin/gee_comparison.md), and selected Poisson FE/RE/GEE workflows with named reporting | Date calendars and inline lag operators, exact Stata unstructured-moment parity, broader GEE/FE/RE inference, model comparisons and instrument-control diagnostics |
| Treatment and clustered samples | [NSW experiment](../examples/mma25p3extra/README.md), [cross-fitted partial-linear treatment adjustment](../examples/mma25p3extra/dml.md), [CPS](../examples/mma25p3extra/cps.md) and [NSW/PSID earnings and overlap](../examples/mma25p1treatment/earnings.md), [five training comparisons](../examples/mma25p1treatment/training.md), [two-way fixed-effects DID](../examples/mma25p1treatment/did.md), [paired OR, IPW and AIPW with independent-unit influences and bootstrap](../examples/mma25p1treatment/drdid.md), overlap diagnostics, [adaptive score balance](../examples/mma25p2matching/README.md), [eight score designs and two support rules](../examples/mma25p2matching/distribution.md), IPW, [matched outcomes and reuse](../examples/mma25p2matching/matching.md), [full and restricted stratification](../examples/mma25p2matching/printed.md), [nearest fallback and tie selection](../examples/mma25p2matching/study.md), [household GLS and commune diagnostics](../examples/mma24p1olscluster/household_models.md), individual clustered workflows, [Vietnam definitions across three DTA files](../examples/mma24p1olscluster/summary.md), [pharmacy counts](../examples/mma24p2poiscluster/visits.md) and [Poisson fits on either side of a sample change](../examples/mma24p2poiscluster/visit_models.md), [one-stage design-based summaries](../examples/nhanes-survey/README.md) and survey [linear](../examples/nhanes-survey/regression.md), [binary](../examples/nhanes-survey/binary.md) and [Poisson](../examples/nhanes-survey/poisson.md) regressions | General estimands, matching uncertainty, additional survey families, finite population corrections and remaining treatment/Chapter 24 analyses |
| Nonparametric and missing data | [Relative efficiency under repeated imputation](../examples/mma27p1milinear/efficiency.md), [fixed cubic splines with robust curvature tests and pointwise limits](../examples/mma09p1np/spline.md), [local regression and HC1 on new grids](../examples/mma09p1np/local.md), bounded KDE, [LOWESS tie sensitivity across six figures](../examples/lowess-ties/README.md), [complete, listwise and single-fill OLS and logit](../examples/mma27p1milinear/replay.md), and [four joint-normal imputation spacings](../examples/mma27p1milinear/spacing.md) with OLS or logit, marginal pooling, full covariance and the two-slope D1 test and optional Gaussian-chain diagnostics on the Chapter 27 inputs | General smoothing/uncertainty, exact historical tie order, additional missingness models, other MCMC outputs and broader joint inference |
| GMM, measurement error and Bayesian methods | [One-step SUR with joint tests and equation predictions](../examples/mma13p2bayesgibbs/sureg/README.md), [iterated SUR and profile diagnostics](../examples/mma13p2bayesgibbs/sureg/iterated.md), [three-stage least squares and iterated weights](../examples/klein-reg3/README.md), selected IV/GMM, explicit-formula NLS and [profiled Gaussian joint inference](../examples/mma05p2nls/gaussian.md), seeded Table 26.1 [two power-model variance-ratio grids](../examples/mma26p1melogit/power.md), logit attenuation and [one known-error correction](../examples/mma26p1melogit/correction.md), Chapter 12 normal integration, Gumbel-normal simulated estimators and random-variate diagrams, the normal posterior calculation in Figure 13.1, [empirical Bayes ridge with conditional slope uncertainty](../examples/mma16p3selection/bayes.md), [Gaussian chains and posterior prediction](../examples/mma13p2bayesgibbs/separate.md), [logit slice sampling](../examples/mma14p1binary/bayes.md), [posterior diagnostic SVGs](../examples/mma13p2bayesgibbs/diagnostics.md), [joint posterior contrasts and paired future responses](../examples/mma13p2bayesgibbs/joint/README.md) and [two-equation SUR Gibbs sensitivity across 12 settings](../examples/mma13p2bayesgibbs/sensitivity.md) | General systems/dynamic GMM, estimated measurement laws and additional corrections, broader simulation and Bayesian estimation and diagnostics |

Each bounded workflow must keep its assumptions and unresolved source differences
visible. No row is a claim of chapter or book completion.

## Priority 4: textbook empirical coverage

The [companion-program index](reference/mma-program-inventory.md) covers the
59 public analysis programs. The [figure and table register](reference/mma-illustrations.md)
indexes all 145 numbered items in the first edition. Use
`python3 tools/check_mma_inventory.py --open` for unresolved calculations.
Continue identifying worked examples outside the numbered lists and checking
remaining outputs against the original designs. For example,
[Figure 12.1](../examples/mma12p3draws/halton.md) checks 100 printed
Halton locations and specifies the three comparison streams.
For every selected illustration,
record the edition and locator, source and provenance, preparation, estimation
sample, design and estimand, inference/reference, post-estimation outputs,
failure case, executable entry point and independent evidence. Mark it planned,
in progress, blocked or validated. An exclusion requires an explicit product-scope
decision.

The remaining families include flexible and semiparametric regression, general
optimization and systems, dynamic panels, mixtures and unobserved heterogeneity,
further two-part counts, frailty and multiple-event survival, simulation,
Bayesian/MCMC methods, measurement error and the remaining missing-data work.
The [coverage ledger](reference/microeconometrics-coverage.md) and the linked
example inventories are authoritative for which bounded slices already exist.

## Supporting work and optional breadth

- Protect ordered script effects, source-classified errors, output-failure stopping
  and stable structured results. Add language features when a real replication
  requires them.
- [Multiline SQL](../README.md#multiline-queries) shares command grouping across
  scripts, the editor and piped lines. Ctrl-C cancels pending terminal input.
  Improve completion and editing when real analyses expose friction.
- Use the [performance harness](performance/core-workflow.md) for measurements.
  Packaging, licensing and platform claims require named-platform evidence.
- [Fixed-penalty linear models](../examples/mma16p3selection/regularized.md)
  cover Lasso, Ridge, elastic net and selected OLS refits on one RAND
  sample. [Cross-validation](../examples/mma16p3selection/cv.md) holds
  out the last site throughout tuning, reports validation errors and
  scores the selected full fits there. Group and time folds remain open.
- MCP transport, remote/lazy engines, spatial modeling and extra
  integrations are optional until a required analysis demonstrates a need.
  ReadStat, libgretl and plotting adapters are implementation choices.

## Next bounded actions

The Table 20.6 discrepancy audit is complete as a bounded investigation. The
official October 2005 program and the year-2-only NB2 fit did not explain the
printed row; PR [#478](https://github.com/SaehwanPark/tabdat-explore-rs/pull/478)
records the evidence and keeps the conflict explicit in the count ledger. Resume
that investigation only if new primary-source evidence becomes available; do not
tune estimates or tolerances.

Current-row Poisson/NB2 PMF and CDF predictions support pointwise delta-method
SEs and two-sided logit-Wald intervals through `predict target, pmf(k) se`,
`predict target, cdf(k) se`, and their `interval [level(95)]` forms, including
current-cutoff variants. They use the retained covariance, including joint
beta/lnalpha covariance for NB2, and treat current predictors and fixed
offsets/exposure as known. The interval endpoints append atomically alongside
the point estimate. Log probabilities, complements and transformed delta SEs
preserve underflowed probabilities. Zero means and zero transformed variance
yield degenerate intervals; invalid levels, arithmetic, cutoffs or work limits
fail without publishing partial columns. Forty-four independent base-R
finite-difference endpoint cases and runtime/CLI contracts are recorded in the
count workflow and coverage ledger. These are pointwise parameter-uncertainty
intervals, not simultaneous bands, future-count prediction intervals or a
distributional-law guarantee; separate intervals need not sum to one or be
monotone across cutoffs.

`predict target, mu interval` gives pointwise confidence limits on a
conditional mean. With ordinary `poisson` or `nbreg`, exponentiate the
normal limits from `xb interval` and use `mu se` for a delta standard
error. The [RAND example](../examples/mma20p1count/mean_intervals.md)
compares both means under one-way person clustering.

Current-row future-count intervals are installed with
`predict target, n interval [level(95)]`. The point column remains the
conditional mean; lower and upper columns contain discrete equal-tail counts
under the fitted Poisson/NB2 law. Their endpoints use direct log-tail
comparisons, so the upper target remains distinguishable when `1-tail` rounds
to one. Current predictors and fixed offsets/exposure are held fixed, and the
retained covariance does not widen these outcome-variation intervals. Quantiles
are bounded to 0..100000, all three columns publish atomically, and cumulative
CDF-prefix work is capped at 10,000,000 terms across usable current rows.
Eighty-seven independent base-R `qpois`/`qnbinom` endpoint cases record both
neighboring tail probabilities and attained coverage; runtime tests cover
covariance invariance, offsets/exposure, missing rows, collisions, support/work
limits and empty data. This discrete predictive interval is separate from the
pointwise parameter-uncertainty interval for an individual PMF or CDF.

Raw current-row Poisson/NB2 response, unscaled Pearson and deviance residuals
are installed through `predict target, residuals`, `predict target, pearson` or
`predict target, deviance`. They use
current outcomes, predictors and fixed offset/exposure with retained mean
coefficients and NB2 alpha; covariance selection does not change them. Pearson
uses `(y-mu)/sqrt(mu)` for Poisson and `(y-mu)/sqrt(mu+alpha*mu^2)` for NB2.
Deviance is the signed square root of the family unit deviance. Missing/nonfinite
inputs or undefined residuals yield NULL; present outcomes outside the exact
family domain fail atomically. These are not scale-adjusted, studentized or
leverage diagnostics. A 36-row independent base-R `glm`/`MASS::glm.nb` fixture
compares current outcomes, predictors and offsets/exposures under three
covariance choices. Runtime/CLI tests cover missingness, zero-mean boundaries,
covariance invariance, collisions, empty data and invalid current counts. This
is synthetic method evidence and does not complete a textbook illustration or
formal goodness-of-fit test.

The q=24 robust scalar AR reference remains part of regression coverage. The
current scalar slice supports one endogenous regressor and HC1/one-way CR1 for
q=2..25, retaining included-exogenous nuisance treatment, the fitted
sample/groups and existing covariance corrections. The q=25 extension adds two
independent 600-row Base R designs, degree-50 determinants checked at 51
Chebyshev nodes, direct-Wald boundary brackets and probes, and q=26 rejection.
Degree 50 gives algebraic limits of 50 roots/26 components; an ill-conditioned
maximally rooted synthetic polynomial is explicitly rejected rather than
admitted. The first-stage JSON availability flag, help, examples, command-results
contract and coverage ledger report q<=25. Keep q>=26 and other
endogenous/covariance dimensions unsupported; these synthetic method checks do
not claim a Cameron–Trivedi illustration.

Do not turn the entire textbook inventory into a prerequisite for one bounded
analysis. Preserve the assumptions and unresolved source differences in the ledger.

## Delivery record and historical detail

The [coverage ledger](reference/microeconometrics-coverage.md) records current
method and illustration status. Example READMEs and linked evidence record exact
commands, numerical gates and limitations. Historical delivery logs remain in
`_workspace/` and the archived delivery ledger for provenance, but they are not a
current backlog. The immutable [previous roadmap snapshot](https://github.com/SaehwanPark/tabdat-explore-rs/blob/133cfc0/docs/TABDAT_RUST_PORT_ROADMAP.md)
preserves the former detailed roadmap when that history is needed.

Verification and development follow [AGENTS.md](../AGENTS.md) and the
[local testing guide](../CONTRIBUTING.md#impact-scoped-testing).
