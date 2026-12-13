# TabDat Explore Rust: product and capability specification

## Purpose and scope

TabDat is a terminal-first, Rust-native tool for dependable exploration and
**graduate-level microeconometric analysis**. A usable workflow goes from loading
and preparing data through specification, fitting, diagnostics, interpretation,
and reproducible reporting. Statistically equivalent native workflows matter
more than Stata syntax or output parity; production does not depend on Python or R.

The existing long-term minimum target remains the empirical analyses in Cameron
and Trivedi, *Microeconometrics: Methods and Applications* (2005), abbreviated
**MMA** below. The chapter map adds an applied guide using the same authors'
*Microeconometrics Using Stata*, **second edition (2022), volumes I and II**,
abbreviated **MUS2**. The request for chapter alignment did not specify an edition;
this map uses the current two-volume edition. Its numbering is different from MMA
and from the 2010 revised edition. [Authors' MUS2 contents][mus2-contents];
[publisher's edition information][mus2-publisher].

Neither book is covered completely. The MUS2 map is a feature-oriented starting
point, **not an inventory or validation of its individual illustrations**. MMA
examples linked below provide evidence for related methods, not proof of MUS2
chapter replication. Read the [roadmap](docs/TABDAT_RUST_PORT_ROADMAP.md) for
priorities and the [MMA coverage ledger](docs/reference/microeconometrics-coverage.md)
for example-specific scope, references and unresolved discrepancies. Use the
[program index](docs/reference/mma-program-inventory.md) to locate a source workflow.

## How to read the map

- **Required** describes representative software outcomes for the chapter, not
  a promise to copy every Stata command or derivation. An exact illustration,
  sample, estimand, reference and failure case must be chosen before development.
- **Available** means an executable, bounded capability relevant to the topic;
  a linked composition may use scripts/SQL rather than a general command. It is
  not a claim of full coverage or of a validated MUS2 example.
- **Pending / revisit** identifies missing outcomes and a practical trigger, not
  a scheduled release. Deferred work remains required when it is needed for the
  target analyses. Revisit shared foundations alongside the first analysis that
  needs them; do not wait for a whole chapter to be inventoried.
- Parser acceptance, executable behavior, independent numerical evidence and
  release readiness are different things. Source and tests are authoritative.
  The [previous detailed capability snapshot][previous-spec] preserves the
  pre-rewrite command-level limits and evidence; it is historical, not live.

## Shared product baseline

| Workflow | Available now | Important boundaries / next need |
| --- | --- | --- |
| Session and automation | Persistent terminal session, batch commands, scripts, help and bounded JSON/text results; macros and conditional script flow | No general Stata-language parity, persistent history, in-flight cancellation guarantee or MCP transport. Script `seed` records context; bootstrap has its own explicit seed. |
| Data | Local eager CSV, Parquet and fixed-width Stata input, inspection, finite summaries, missingness, tabulation, key checks, bounded arithmetic `generate` and numeric-comparison indicator columns, joins, reshape, SQL, save/export | DTA runtime and broad remote/lazy input are not installed. Define sample, NULL/finite, ordering, type and label semantics per command. |
| Analysis and reporting | Bounded linear and nonlinear estimators, post-estimation, current-data predictions, selected immutable named reports, SVG line graphs, scatter/line overlays, count/density histograms with unit bins and optional kernel overlays, and pointwise quantile-slope plots | [Two-way factor interactions](examples/factor-interactions/README.md) and continuous products are installed for OLS, logit and probit. Binary interaction AMEs use product-rule derivatives; binary 0/1 discrete changes rebuild affected products and use the retained covariance. Higher-order interactions, broader transformations/diagnostics and reusable comparisons remain needed; named reports are not restorable fits. |
| Reliability | Explicit supported data/state and statistical contracts, reproducible bounded bootstrap streams and independent reference evidence for selected workflows | Supported surface only: do not infer generalized capability, platform support or release certification from a parser or a single example. |

## MUS2 chapter feature map

Each row names the chapter's analytical need, the related installed baseline,
and a concrete reason to return to the gap. **All chapters are partial or
pending**, even when a related MMA example has independent evidence.

### Volume I: Cross-Sectional and Panel Regression Methods

| Chapter | Required software features | Available / satisfied in part | Pending / revisit when |
| --- | --- | --- | --- |
| 1. Stata basics | Interactive work, scripts, help, variables, reusable results and automation | Terminal, help, batch/scripts, macros, conditional flow and selected reports | General loops, programmable routines and result manipulation are not established; revisit with the first reproducible analysis needing them, without requiring Stata syntax. |
| 2. Data management and graphics | Import, clean, join, reshape, summarize and graph data | Bounded local data preparation, [percentiles, shape, extremes and visit frequencies](examples/mma24p2poiscluster/individual_distributions.md), key checks, [one to four line series](examples/mma-curves/README.md), SVG scatter/overlays, [count and density histogram](examples/mma09p1np/histogram.md), [discrete bins and kernel overlays](examples/mma24p2poiscluster/individual_histogram.md) and the source-validated MMA Figure 4.1 quantile-slope plot | Native DTA, more graph families and broader data semantics remain; revisit with each source dataset and required figure. |
| 3. Linear regression basics | OLS, robust inference, diagnostics, prediction and sampling weights | OLS, HC1/one-way cluster covariance, tests, VIF, prediction, bounded one-way factor design (`i.var`, `ib(level).var`) and two-way products (`i.group##c.x`, `i.group##i.year`, `c.x#c.z`) | Higher-order interactions, broader transformations, specification diagnostics and survey weights remain; revisit with a selected weighted or diagnostic illustration. |
| 4. Linear regression extensions | Prediction, margins/effects, decompositions and difference-in-differences | OLS predictions and [MMA treatment comparison](examples/mma25p1treatment/README.md), including a bounded difference-in-differences composition | General predictive margins, decomposition and causal-design inference remain; revisit when a specified target and comparison require them. |
| 5. Simulation | Seeded random draws, simulation loops, Monte Carlo summaries and integration | Explicit seeded bootstrap streams, [normal midpoint and Monte Carlo integration](examples/mma12p1integration/README.md), [inverse transformation and accept-reject diagrams](examples/mma12p3draws/README.md), [simulated likelihood and moments for the Gumbel-normal location model](examples/mma12p2mslmsm/README.md), and a [six-scenario logit measurement-error simulation](examples/mma26p1melogit/README.md) with paired Monte Carlo standard errors | General simulation and integration workflows remain open. |
| 6. Linear regression with correlated errors | GLS/FGLS, clustered and mixed models, systems and survey design | Bounded positive-weight WLS/inverse-diagonal-variance GLS with [named reports and retained weights](examples/mma04linear/README.md), cluster inference, FE/RE and independent/exchangeable/AR(1)/period-standardized unstructured Gaussian GEE; [MMA household comparison](examples/mma24p1olscluster/README.md) | General covariance GLS, systems and survey strata/weights remain; revisit with an identified correlated-error or survey illustration. |
| 7. Linear instrumental-variables regression | 2SLS, identification, weak-IV inference, endogeneity and overidentification diagnostics; systems | Bounded 2SLS with [named structural reports and instrument roles](examples/mma04linear/README.md), first-stage diagnostics, selected endogeneity tests, homoskedastic Sargan and HC1/one-way CR0 Wooldridge score overidentification tests; homoskedastic projected scalar AR for the DATA66 `grade76` coefficient with experience coefficients unrestricted ([MMA IV work](examples/mma04p4ivweak/README.md)); HC1/CR1 scalar AR sets for one endogenous regressor with one to twenty-five excluded instruments and closed robust AR projections for two endogenous regressors/two excluded instruments ([synthetic method evidence](examples/robust-ar/README.md)); [Table 6.4 through-origin IV and generated-regressor comparison](examples/mma06p1nl2sls/README.md); [MMA IV/panel work](examples/mma22p1panel/README.md) | Robust AR sets with twenty-six or more excluded instruments, robust projection outside the two-endogenous/two-instrument slice, broader endogenous-subvector inference and systems remain; revisit for a specific weak-IV or systems design. Conventional first-stage diagnostics do not establish instrument validity. |
| 8. Linear panel-data models: Basics | Panel keys, pooled/within/between/FD/RE fits, comparisons and predictions | Read-only explicit-key [`xtdes`](docs/commands/xtdes.md) structure/pattern diagnostics and [`xtsum`](docs/commands/xtsum.md) summaries, explicit-key [equal-unit Between with classical or HC1 inference](examples/mma21p1panel/native_between.md), FE, RE-GLS/ML, [named OLS/FE/RE comparison](examples/mma23p1pannonlin/linear_panel.md#named-comparison), bounded independent/exchangeable/AR(1) Gaussian GEE, period-standardized unstructured Gaussian GEE, and SQL/OLS between/FD compositions; [MMA panel workflow](examples/mma21p1panel/README.md) with [eleven named fits and keyed predictions](examples/mma21p1panel/comparisons.md) and [paired B500 matrices](examples/mma21p1panel/bootstrap_matrices.md) | Persistent panel declaration, exact Stata unstructured-moment parity, broader panel comparisons and diagnostics remain; revisit with a panel needing those semantics. The period-standardized and raw-independent GEE covariance conventions are documented separately from source compositions. |
| 9. Linear panel-data models: Extensions | Panel IV, dynamic panels, instrument controls and long-panel inference | Bounded first-difference 2SLS and clustered two-step GMM [composition/workflow](examples/mma22p1panel/README.md), and explicit-key [Arellano–Bond difference GMM](examples/arellano-bond/README.md) with retained differences, explicit covariate timing, common period effects, clustered/Windmeijer inference, overidentification and AR(1)/AR(2) serial tests, and [Blundell–Bond system GMM](examples/arellano-bond/system_gmm.md) with retained level equations and Hansen inference, and balanced [Hausman–Taylor panel IV](examples/hausman-taylor/README.md) with explicit unit-effect assumptions, model-based covariance and Sargan inference | General panel IV and long-panel methods remain; revisit with a specified dynamic or long-panel illustration and identification checks. |
| 10. Introduction to nonlinear regression | Binary models, NLS, predicted means and effects | Bounded logit/probit with factor and continuous two-way products and product-rule delta effects, numeric 0/1 average probability changes for original sources in additive and two-way interaction designs, factor-level probability contrasts; [explicit-formula NLS](examples/mma05p2nls/README.md) and [Gaussian joint inference](examples/mma05p2nls/gaussian.md) | Higher-order interactions, broader discrete contrasts and NLS inference remain; revisit with a nonlinear design requiring them. |
| 11. Tests of hypotheses and model specification | Wald/LR/score tests, specification, multiple testing and power | Linear restrictions and selected model-specific LR/Wald/score tests, including [the four Poisson likelihood-test cases](examples/mma07p1mltests/README.md), [asymptotic Wald power curves](examples/mma07p2power/README.md), [probit Wald size and power simulation](examples/mma07p3montecarlo/README.md), [Poisson conditional moment tests](examples/mma08p1cmtests/README.md), [overlapping Poisson model comparison](examples/mma08p2nonnested/README.md), retained-fit Wald restrictions and covariance-aware `lincom` after logit/probit and Poisson/NB2, with stated covariance/reference conventions | Further model-specific LR/LM and specification tests, other general nonlinear restrictions, multiple testing, power and randomization tests remain; revisit with a specific model and valid reference distribution. |
| 12. Bootstrap methods | Reproducible pairs/cluster resampling, uncertainty, alternative schemes and jackknife | Bounded OLS, joint IID and whole-cluster quantile pairs, [studentized exponential regression](examples/mma11p1boot/README.md), [probit pairs with BCa and studentization](examples/mma07p4boot/README.md), and selected Poisson and Gaussian AR(1)/exchangeable GEE pairs bootstraps with explicit seeds, [four whole-firm SE matrices](examples/mma23p1pannonlin/bootstrap_matrices.md), [household OLS, FE and RE ratios](examples/mma24p1olscluster/household_bootstrap_ratios.md) and additional source-specific panel compositions | Wild, studentized, residual/parametric and general-estimator bootstrap and jackknife remain; revisit when an illustration specifies resampling unit and failure policy. |
| 13. Nonlinear regression methods | Nonlinear fits, covariance choices, predictions, margins and diagnostics | NLS, binary and count models with bounded inference and predictions; [MMA count workflow](examples/mma20p1count/README.md) | General nonlinear effects, diagnostics and covariance options remain; revisit with the next model-specific end-to-end analysis. |
| 14. Flexible regression: Finite mixtures and nonparametric | Mixtures, splines, local and partially parametric regression | [Figure 9.1 histogram](examples/mma09p1np/histogram.md), bounded [KDE composition](examples/mma09p1np/README.md), [Figure 9.4 kernel comparison](examples/mma09p1np/kernels.md), [PSID neighborhood regressions](examples/mma09p1np/neighborhoods.md) and ordered-row [LOWESS](examples/mma09p1np/lowess.md); [Figures 9.5-9.7 running means, LOWESS and finite differences](examples/mma09p2npmore/README.md) | General mixtures, splines and nonparametric regression remain; revisit with a selected illustration and bandwidth/identification and uncertainty contract. |
| 15. Quantile regression | Conditional quantiles, uncertainty, comparisons and quantile treatment effects | Bounded `qreg`, joint IID/whole-cluster pairs bootstrap with one two-quantile contrast, and the source-validated pointwise Figure 4.1 slope bands; [MMA household workflow](examples/mma04p2qreg/README.md), [synthetic clustered method](examples/cluster-quantile-bootstrap/README.md) | Analytic clustered covariance, general restrictions, simultaneous-coverage bands, effects and quantile treatment effects remain; revisit with a defined estimand and reference. |

### Volume II: Nonlinear Models and Causal Inference Methods

| Chapter | Required software features | Available / satisfied in part | Pending / revisit when |
| --- | --- | --- | --- |
| 16. Nonlinear optimization methods | Reliable optimization, derivative/identification checks, custom likelihood and GMM | Estimator-specific bounded optimizers, NLS, restricted clustered linear GMM, and the [six-round scoring illustration](examples/mma10p1gradient/README.md) | General user-defined likelihood/nonlinear GMM is not installed; revisit with a concrete estimator, convergence and numerical-reference contract. |
| 17. Binary outcome models | Binary fits, predictions, effects, clustered inference and endogenous/fractional extensions | Logit/probit with model-based, robust or one-way cluster inference, `i.var`/`ib(level).var` factor terms and two-way interactions, product-rule average derivatives, retained-level predictions and factor probability contrasts with delta uncertainty, current-row probability delta SEs and link-scale intervals under the selected covariance, numeric 0/1 discrete probability changes for original sources in additive and two-way interaction designs, bounded one-predictor maximum-score point/classification for §14.7.5 with no inference, retained-fit Wald restrictions, grouped Hosmer–Lemeshow calibration after unweighted model-based fits and retained-sample classification at a probability cutoff; [MMA binary example](examples/mma14p1binary/README.md), [factor-design and contrast evidence](examples/binary-factor-design/README.md), [probability uncertainty evidence](examples/binary-probability-inference/README.md), [additive discrete-change evidence](examples/binary-discrete-change/README.md), [interaction discrete-change evidence](examples/binary-interaction-discrete-change/README.md), [continuous interaction method evidence](examples/continuous-interaction/README.md), [grouped GOF evidence](examples/binary-hosmer-lemeshow/README.md), [classification evidence](examples/binary-classification/README.md) | Higher-order interactions, endogenous and fractional models, other specification diagnostics and remaining illustration outputs remain; revisit with an identified binary illustration. |
| 18. Multinomial models | Multinomial, conditional, nested and ordered choice, effects and diagnostics | Bounded MNL with average and at-means delta effects, [a LIMDEP classification and inference audit](examples/mma15p1mnl/limdep.md) and [one-outcome Hausman–McFadden diagnostics](examples/mma15p1mnl/iia.md), balanced conditional logit with own- and cross-alternative delta effects, two restricted nested-logit modes, and [proportional-odds ordered logit](examples/ordered-logit/README.md) with joint inference, category predictions, average derivatives and numeric 0-to-1 changes and a [joint proportional-odds score test](examples/ordered-logit/doctor-visits/README.md); [MMA fishing workflows](examples/mma15p1mnl/README.md) | Multinomial probit, random-parameter choice, broader choice sets and effect uncertainty remain; revisit with a specified choice design. |
| 19. Tobit and selection models | Censoring, truncation, selection, missingness and attrition workflows | Bounded lower Gaussian Tobit/truncation, RAND default joint IID Gaussian Heckman ML and explicit two-step; [RAND §16.6 workflow](examples/mma16p3selection/README.md), [Heckman two-step evidence](examples/mma16p1tobit/heckman.md), missingness inspection, complete-case and single-fill comparisons for [OLS](examples/mma27p1milinear/README.md) and [logit](examples/mma27p3milogit/baseline.md) and bounded [joint-normal multiple imputation](examples/mma27p1milinear/normal_mi.md) | General selection, general two-part, broader missing-data models, CLAD and attrition inference remain; revisit with explicit selection/missingness assumptions. |
| 20. Count-data models | Poisson/NB, offsets, diagnostics, mixtures, endogeneity and clustered inference | Poisson/NB2, fixed offsets and `exposure(var)`, selected robust/cluster inference, [named pooled Poisson reports](examples/mma24p2poiscluster/README.md#named-pooled-comparison), [whole-commune bootstrap ratios](examples/mma24p2poiscluster/individual_bootstrap_ratios.md), retained-fit Wald restrictions and covariance-aware `lincom`, Poisson NB1- and NB2-direction score tests with model/row/cluster score variance, unclustered and one-way cluster-robust score-adjusted NB2 grouped goodness-of-fit tests, current-row PMF/CDF pointwise delta-method SEs and logit-Wald intervals under the retained covariance, discrete equal-tail future-count intervals conditional on fitted means/law, raw response/Pearson/deviance residuals on current Poisson/NB2 rows, immutable named reports and probability bins; [Table 8.3 Poisson fit measures and residual diagnostics](examples/mma08p3diagnostics/README.md); [MMA count workflow](examples/mma20p1count/README.md) | Household/site/multiway/survey/panel inference, other formal NB specification tests and robust/clustered boundary-LR reference, hurdle/zero-inflated/mixture and endogenous count models remain; revisit with a chosen count design and diagnostic/reference. |
| 21. Survival analysis for duration data | Survival curves, censoring, hazard models and time-varying/clustered data | Bounded KM/NA compositions and native Weibull, Gompertz and Cox fits; [MMA duration workflow](examples/mma17p4duration/README.md), [Cox–Snell residual diagnostics](examples/mma18p1heterogeneity/README.md) and [competing-risk exponential, Weibull and Cox fits](examples/mma19p1comprisks/README.md), including [unshared Weibull inverse-Gaussian frailty](examples/mma19p1comprisks/weibull_frailty.md) and Cox/Breslow hazards and Kalbfleisch–Prentice survivors; [Aalen–Johansen competing incidence](examples/mma19p1comprisks/cif.md) with pointwise uncertainty | General survival declarations, delayed entry, time-varying covariates and clustered inference remain; revisit with exact event, censoring and risk-set semantics. |
| 22. Nonlinear panel models | Binary, censored and count panels, GEE and endogenous extensions | Reusable read-only [`xtdes`](docs/commands/xtdes.md) structure diagnostics and [`xtsum`](docs/commands/xtsum.md) for explicit keys and variable-specific unbalanced samples; bounded Poisson conditional FE, gamma/normal RE and exchangeable GEE with [named comparisons](examples/mma23p1pannonlin/mixed_poisson.md) and [independent Gaussian log-link GEE](examples/mma23p1pannonlin/gee_comparison.md); [MMA patents workflow](examples/mma23p1pannonlin/inventory.md) and [household within and Gaussian ML summaries](examples/mma24p1olscluster/household_comparisons.md) | Binary/Tobit/quantile panels, persistent panel declarations, broader model diagnostics/GEE and endogeneity remain; revisit with a specified panel likelihood, sample and inference. |
| 23. Parametric models for heterogeneity and endogeneity | Mixtures, nonlinear mixed effects, structural equations and selection/endogeneity | Bounded Poisson random effects and Heckman two-step address specific forms, not a general framework | Mixtures, structural equations and general joint/endogenous models remain; revisit with an identified model and independently checked likelihood. |
| 24. Randomized control trials and exogenous treatment effects | Explicit treatment estimands, randomized comparisons, adjustment, uncertainty and balance | Bounded [MMA treatment comparison](examples/mma25p1treatment/README.md) includes regression and selected weighting/diagnostic compositions | General RCT/treatment commands, multilevel and quantile effects remain; revisit with the design, estimand and randomization/inference assumptions. |
| 25. Endogenous treatment effects | IV/LATE, selection, difference-in-differences, synthetic control and regression discontinuity | Bounded 2SLS, read-only [`psbalance`](docs/commands/psbalance.md) diagnostics and [`psmatch`](docs/commands/psmatch.md) descriptive comparisons on supplied scores, [IID matching resampling](examples/mma25p2matching/bootstrap.md) with refitted logit or fixed strata, [NSW experimental benchmark](examples/mma25p3extra/README.md), [CPS comparisons](examples/mma25p3extra/cps.md) and [resampling](examples/mma25p3extra/cps_bootstrap.md), source-specific difference-in-differences and observational treatment compositions | General causal estimators and design-specific uncertainty remain; revisit with a specified identification strategy, overlap and sensitivity checks. |
| 26. Spatial regression | Spatial keys/weights, dependence diagnostics, spatial models and inference | No spatial-specific executable workflow established; generic data/OLS only | Revisit with a specific spatial illustration, weight-matrix provenance and independent reference; ordinary cluster SEs are not spatial modeling. |
| 27. Semiparametric regression | Kernel/series, partial-linear, single-index and additive models | Bounded ordered-row LOWESS and source-specific KDE; not general semiparametric estimation | Revisit with a specific estimator, smoothing/identification and valid uncertainty requirements. |
| 28. Machine learning for prediction and inference | Validation splits, regularization, prediction evaluation and inference after learning | Basic model prediction only; no general ML workflow established | Revisit with a specified predictive or inferential illustration, leakage controls, tuning and uncertainty; prediction alone is not causal inference. |
| 29. Bayesian methods: Basics | Priors, likelihood, posterior summaries, prediction and model comparison | [Normal mean with known variance and a normal prior](examples/mma13p1bayesthm/README.md), including posterior parameters and Figure 13.1 | Broader posterior estimation, predictive distributions and model comparison remain. |
| 30. Bayesian methods: Markov chain Monte Carlo algorithms | Seeded chains, posterior sampling, convergence/Monte Carlo diagnostics and multiple imputation | [Two-equation SUR Gibbs sampling](examples/mma13p2bayesgibbs/README.md) and [eight published cases](examples/mma27p1milinear/imputation_cases.md) of joint-normal data augmentation with completed-data [OLS](examples/mma27p1milinear/normal_mi.md) or [logit](examples/mma27p3milogit/README.md) and [original Rubin](examples/mma27p1milinear/rubin_pooling.md) or [Barnard–Rubin](examples/mma27p1milinear/barnard_rubin_pooling.md) marginal pooling, plus [full pooled covariance and two-slope D1](examples/mma27p1milinear/joint_inference.md), and [chain diagnostics](examples/mma27p1milinear/chain_diagnostics.md) with trace, split R-hat and ESS | General posterior estimation, other MCMC outputs, broader joint inference and other missing-data illustrations remain. |

The MUS2 Volume I appendices cover Stata programming, Mata and optimization. They
inform reusable scripting, matrix and numerical needs, but do not require embedding
Stata or Mata. Revisit a missing primitive when a selected analysis needs it.

The MUS2 map does not replace MMA-specific requirements absent from this chapter
list, such as measurement-error corrections, richer multiple-hazard analyses and
other textbook illustrations. These remain required under the existing MMA target;
revisit each with a concrete illustration and reference in the MMA ledger.

## Correctness and acceptance

For every advertised workflow, make the input types, missingness and sample,
ordering, model/design and parameterization, covariance corrections, degrees of
freedom, inference and retained state explicit where applicable. Failures must
preserve data and files as promised. Scripts and random streams need documented
reproducibility semantics; stable machine contracts require compatibility or an
explicit versioned change. Numerical changes need independent reference checks
and explained tolerances, not silently widened ones.

The next useful core release is an interactive, dependable EDA and linear workflow,
not textbook completion. Graduate-core acceptance requires representative
end-to-end, independently validated cross-section, IV, panel and nonlinear
analyses, with interpretation and reporting. MMA textbook acceptance additionally
requires an inventory of its empirical illustrations and linked reproducible
references, with explicit scope decisions for exclusions. MUS2 chapter completion
would likewise require an illustration-level inventory and evidence; this map
alone is not that evidence.

## Further detail

- [Roadmap](docs/TABDAT_RUST_PORT_ROADMAP.md): priorities and remaining outcomes.
- [MMA coverage ledger](docs/reference/microeconometrics-coverage.md): detailed
  examples, independent references, conventions and outstanding discrepancies.
- [Documentation index](docs/README.md): user guides and command/result contracts.
- [Architecture](ARCHITECTURE.md): module boundaries and deferred integrations.
- [Migration authority](docs/migration/README.md): compatibility decisions and evidence.
- [Historical detailed capability snapshot][previous-spec]: pre-rewrite limits and
  evidence; verify against current source/tests before relying on it.

Keep this specification navigable: update the affected summary and map when a
capability changes; keep detailed numerical evidence beside the workflow or in
the coverage ledger rather than appending a new section for every PR.

[mus2-contents]: https://cameron.econ.ucdavis.edu/mus2/mus2_contents.pdf
[mus2-publisher]: https://www.stata.com/bookstore/microeconometrics-stata/
[previous-spec]: https://github.com/SaehwanPark/tabdat-explore-rs/blob/61761c7/SPEC.md
