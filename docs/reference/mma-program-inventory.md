# MMA companion programs and evidence

This index maps the [authors’ public list](https://cameron.econ.ucdavis.edu/mmabook/mmaprograms.html)
for *Microeconometrics: Methods and Applications* (2005) to TabDat workflows.
It covers **59 unique linked programs**. One program can contain several
empirical exercises, and one illustration can have multiple source programs.
The [replication ledger](microeconometrics-coverage.md) records which individual
claims have passed independent checks. A link to a related example only identifies
where to start. The scope column and linked notes describe the boundaries.

The source snapshot has SHA-256
`d9f01aa7013e38ecf715b59a63f70f6de0b2a3c8cacbb80c2e47f3343fb11728`.
Count unique relative links matching `mma*.do`, `mma*.lim` or `mma*.sas`, excluding
duplicate links, logs, archives, data and local file URLs. Entries in the first
column link directly to those programs. Section and page references identify
the analysis, using the ledger and source headers where the web index differs.
In particular the index has different subsection labels for the Chapter 8 tests,
the scalar scoring example and the simulated location example. Chapter 24’s
second row inherits the section from the first. A supplement can be useful even
when the authors explicitly describe it as additional material outside the book.

For each linked workflow, check the original data and sample, design and
estimand, covariance and reference distribution, predictions, diagnostics,
failure cases and reproduction steps in the linked notes. The ledger ID is
searchable in the replication ledger. Unlinked items still require primary
evidence. This list does not inventory every figure, exercise or table in the
printed book.

## Linear and nonlinear estimation, Chapters 4–6

| Program | Section · pages | Input | Evidence | Scope and gaps |
| --- | --- | --- | --- | --- |
| [`mma04p1wls.do`](https://cameron.econ.ucdavis.edu/mmabook/mma04p1wls.do) | 4.5.3 · 84–85 | 100 simulated | [MMA-WLS](../../examples/mma04linear/README.md) | Six weighted and unweighted fits and signed transformation |
| [`mma04p2qreg.do`](https://cameron.econ.ucdavis.edu/mmabook/mma04p2qreg.do) | 4.6.4 · 88–90 | Vietnam qreg0902 | [MMA-QREG](../../examples/mma04p2qreg/README.md) | [Original DTA](../../examples/mma04p2qreg/original_dta.md), both figures and 7,600 paired coefficient checks. [Commune covariance extension](../../examples/mma04p2qreg/sandwich.md). Historical SEs, three joint coefficients and the historical slope statistic remain open |
| [`mma04p3iv.do`](https://cameron.econ.ucdavis.edu/mmabook/mma04p3iv.do) | 4.8.8 · 102–103 | 10000 simulated | [MMA-IV-SIM](../../examples/mma04linear/README.md) | Instrument roles, manual second stage, pair plots and conventional versus HC1 inference. Separate [residual-inclusion](../../examples/mma04linear/control_function.md) and [MMA-IV-PROBIT](../../examples/mma04linear/iv_probit.md) extensions |
| [`mma04p4ivweak.do`](https://cameron.econ.ucdavis.edu/mmabook/mma04p4ivweak.do) | 4.9.6 · 110–112 | DATA66 | [MMA-IV](../../examples/mma04p4ivweak/README.md) | [Table 4.5](../../examples/mma04p4ivweak/table_4_5.md), variance test, three first stages, manual Shea and separate projected AR. [B extension](../../examples/mma04p4ivweak/first_stage.md) checks the singular original and a reparameterization. B/E lack source results |
| [`mma05p1mle.do`](https://cameron.econ.ucdavis.edu/mmabook/mma05p1mle.do) | 5.9.2–3 · 159–163 | mma05data | [MMA-EXP-OLS-MLE](../../examples/mma05p1mle/README.md) | OLS and exponential rate likelihood, coefficient and uncertainty checks |
| [`mma05p2nls.do`](https://cameron.econ.ucdavis.edu/mmabook/mma05p2nls.do) | 5.9.2–3 · 159–163 | mma05data | [MMA-NLS](../../examples/mma05p2nls/README.md) | Unweighted, fixed-weight and feasible nonlinear fits for Table 5.7 |
| [`mma05p3nlsbyml.do`](https://cameron.econ.ucdavis.edu/mmabook/mma05p3nlsbyml.do) | 5.9.2–3 · 159–163 | mma05data | [MMA-NLS-GAUSSIAN](../../examples/mma05p2nls/gaussian.md) | Gaussian mean and scale, joint observed and sandwich covariance, named comparison and 64 printed cells. Table 5.7 uses ordinary NLS standard errors |
| [`mma05p4margeffects.do`](https://cameron.econ.ucdavis.edu/mmabook/mma05p4margeffects.do) | 5.9.4 · 162–163 | mma05data | [MMA-EXP-EFFECTS](../../examples/mma05p4margeffects/README.md) | Exponential mean derivatives, discrete changes and evaluation at the mean |
| [`mma06p1nl2sls.lim`](https://cameron.econ.ucdavis.edu/mmabook/mma06p1nl2sls.lim) | 6.5.4 · 198–199 | mma06p1nl2sls | [MMA-IV-NL2SLS](../../examples/mma06p1nl2sls/README.md) | Table 6.4 nonlinear IV comparison, through-origin design |
| [`mma06p2twostage.do`](https://cameron.econ.ucdavis.edu/mmabook/mma06p2twostage.do) | 6.5.4 · 198–199 | mma06p1nl2sls | [MMA-IV-NL2SLS](../../examples/mma06p1nl2sls/README.md) | Same sample, manual stages and residual conventions |

## Testing, smoothing and resampling, Chapters 7–11

| Program | Section · pages | Input | Evidence | Scope and gaps |
| --- | --- | --- | --- | --- |
| [`mma07p1mltests.do`](https://cameron.econ.ucdavis.edu/mmabook/mma07p1mltests.do) | 7.4 · 241–243 | mma07p1mltests | [MMA-TEST-POISSON](../../examples/mma07p1mltests/README.md) | Four Poisson likelihood test cases |
| [`mma07p2power.do`](https://cameron.econ.ucdavis.edu/mmabook/mma07p2power.do) | 7.6.3 · 248–249 | analytic grid | [MMA-TEST-WALD-POWER](../../examples/mma07p2power/README.md) | One-df Wald power curves |
| [`mma07p3montecarlo.do`](https://cameron.econ.ucdavis.edu/mmabook/mma07p3montecarlo.do) | 7.7.1–5 · 250–254 | simulation | [MMA-TEST-PROBIT-MC](../../examples/mma07p3montecarlo/README.md) | Wald size and power, seeded design and Monte Carlo uncertainty |
| [`mma07p4boot.do`](https://cameron.econ.ucdavis.edu/mmabook/mma07p4boot.do) | 7.8 · 254–256 | mma07p4boot | [MMA-TEST-PROBIT-BOOT](../../examples/mma07p4boot/README.md) | Probit pairs bootstrap, studentization and BCa |
| [`mma08p1cmtests.do`](https://cameron.econ.ucdavis.edu/mmabook/mma08p1cmtests.do) | 8.2.6 · 269–271 | mma08p1cmtests | [MMA-TEST-POISSON-MOMENTS](../../examples/mma08p1cmtests/README.md) | Five Poisson moment tests |
| [`mma08p2nonnested.do`](https://cameron.econ.ucdavis.edu/mmabook/mma08p2nonnested.do) | 8.5.3 · 283–284 | mma08p2nonnested | [MMA-TEST-POISSON-VUONG](../../examples/mma08p2nonnested/README.md) | Overlapping Poisson comparisons |
| [`mma08p3diagnostics.do`](https://cameron.econ.ucdavis.edu/mmabook/mma08p3diagnostics.do) | 8.7.3 · 290–291 | mma08p3diagnostics | [MMA-DIAG-POISSON](../../examples/mma08p3diagnostics/README.md) | Two Poisson diagnostic specifications |
| [`mma09p1np.do`](https://cameron.econ.ucdavis.edu/mmabook/mma09p1np.do) | 9.2–9.3 · 295–300 | PSID psidf3050 | [MMA-NONPARAM](../../examples/mma09p1np/README.md) | Density and LOWESS, plus a [linear reference curve with uncertainty](../../examples/mma09p1np/linear.md) and [fixed spline profiles](../../examples/mma09p1np/spline.md). [Local polynomial fits](../../examples/mma09p1np/local.md) cover additional regression (6). Historical tie handling remains open |
| [`mma09p2npmore.do`](https://cameron.econ.ucdavis.edu/mmabook/mma09p2npmore.do) | 9.4–9.5 · 307–319 | mma09p2npmore | [MMA-NONPARAM-REGRESSION](../../examples/mma09p2npmore/README.md) | Regression and finite differences in Figures 9.5–9.7 |
| [`mma09p3kernels.do`](https://cameron.econ.ucdavis.edu/mmabook/mma09p3kernels.do) | 9.3.3 · 300 | 251 grid points | [MMA-KERNEL-SHAPES](../../examples/mma-curves/README.md#kernel-functions) | Supplement with ten kernel shapes and three line graphs |
| [`mma10p1gradient.do`](https://cameron.econ.ucdavis.edu/mmabook/mma10p1gradient.do) | 10.2.4 · 338–339 | analytic iterations | [MMA-OPT-SCORING](../../examples/mma10p1gradient/README.md) | Six scoring updates against a closed-form solution |
| [`mma11p1boot.do`](https://cameron.econ.ucdavis.edu/mmabook/mma11p1boot.do) | 11.3 · 366–368 | mma11p1boot | [MMA-BOOT-EXP](../../examples/mma11p1boot/README.md) | Studentized exponential pairs bootstrap and plot |

## Simulation, Bayesian methods and choice, Chapters 12–15

| Program | Section · pages | Input | Evidence | Scope and gaps |
| --- | --- | --- | --- | --- |
| [`mma12p1integration.do`](https://cameron.econ.ucdavis.edu/mmabook/mma12p1integration.do) | 12.3.3 · 391–392 | normal integrals | [MMA-SIM-INTEGRATION](../../examples/mma12p1integration/README.md) | Midpoint and Monte Carlo integration |
| [`mma12p2mslmsm.do`](https://cameron.econ.ucdavis.edu/mmabook/mma12p2mslmsm.do) | 12.4.5, 12.5.5 · 397–398, 402–404 | mma12p2mslmsm | [MMA-SIM-LOCATION](../../examples/mma12p2mslmsm/README.md) | Gumbel-normal location by simulated likelihood and moments |
| [`mma12p3draws.do`](https://cameron.econ.ucdavis.edu/mmabook/mma12p3draws.do) | 12.8.2 · 412–415 | generated grids | [MMA-SIM-DRAWS](../../examples/mma12p3draws/README.md) | Inverse transform and accept-reject diagrams |
| [`mma13p1bayesthm.do`](https://cameron.econ.ucdavis.edu/mmabook/mma13p1bayesthm.do) | 13.2.2 · 424 | normal prior and data summary | [MMA-BAYES-NORMAL](../../examples/mma13p1bayesthm/README.md) | Conjugate posterior and density graph |
| [`mma13p2bayesgibbs.sas`](https://cameron.econ.ucdavis.edu/mmabook/mma13p2bayesgibbs.sas) | 13.6 · 452–454 | generated system | [MMA-BAYES-SUR](../../examples/mma13p2bayesgibbs/README.md), [joint CLI and prediction](../../examples/mma13p2bayesgibbs/joint/README.md), [frequentist comparison](../../examples/mma13p2bayesgibbs/sureg/README.md), [MMA-BAYES-SEPARATE](../../examples/mma13p2bayesgibbs/separate.md) | [All 12 combinations of Table 13.3 source settings](../../examples/mma13p2bayesgibbs/sensitivity.md), separate Gaussian fits and [chain diagnostics](../../examples/mma13p2bayesgibbs/diagnostics.md) for the first design. The book used a clock seed. |
| [`mma14p1binary.do`](https://cameron.econ.ucdavis.edu/mmabook/mma14p1binary.do) | 14.2 · 464–466 | Nldata fishing | [MMA-BINARY](../../examples/mma14p1binary/README.md), [MMA-BINARY-BAYES](../../examples/mma14p1binary/bayes.md) | Linear probability, logit and probit, plus Bayesian logit on the same sample |
| [`mma14p2maxscore.lim`](https://cameron.econ.ucdavis.edu/mmabook/mma14p2maxscore.lim) | 14.7.5 · 486 | mma14p1binary | [MMA-MAXSCORE](../../examples/mma14p1binary/README.md) | One-slope maximum score and classifications |
| [`mma15p1mnl.do`](https://cameron.econ.ucdavis.edu/mmabook/mma15p1mnl.do) | 15.2.1–3 · 491–495 | Nldata fishing | [MMA-CHOICE](../../examples/mma15p1mnl/README.md) | Table 15.1, [observed and classified counts](../../examples/mma15p1mnl/bar.md) and main Table 15.2 fits, effects and diagnostics |
| [`mma15p2gev.do`](https://cameron.econ.ucdavis.edu/mmabook/mma15p2gev.do) | 15.6.3 · 511 | Nldata fishing | [MMA-NESTED](../../examples/mma15p1mnl/README.md) | Two nests under an explicit likelihood convention. Wider specifications remain open |
| [`mma15p3mnl.lim`](https://cameron.econ.ucdavis.edu/mmabook/mma15p3mnl.lim) | 15.2.2 · 491–495 | Nldata fishing | [MMA-CHOICE-LIMDEP](../../examples/mma15p1mnl/limdep.md) | Zero-based MNL and classification. Four Newton updates recover the printed points. Eight historical effect SEs differ from numerical delta inference |
| [`mma15p4gev.lim`](https://cameron.econ.ucdavis.edu/mmabook/mma15p4gev.lim) | 15.2, 15.6 · 491–495, 511 | mma15p4gev | [MMA-NESTED](../../examples/mma15p1mnl/README.md) | Long-form conditional and nested comparison. Parameter conventions differ |

## Limited outcomes and duration, Chapters 16–19

| Program | Section · pages | Input | Evidence | Scope and gaps |
| --- | --- | --- | --- | --- |
| [`mma16p1tobit.do`](https://cameron.econ.ucdavis.edu/mmabook/mma16p1tobit.do) | 16.2.1 · 530–531, 565 | mma16p1tobit | [MMA-TOBIT](../../examples/mma16p1tobit/README.md) | [Figure 16.1 and the original simulation](../../examples/mma16p1tobit/figure.md), [MMA-CENSORED-REPORTS](../../examples/mma16p1tobit/comparisons.md) with all four author tables and [MMA-CLAD](../../examples/mma16p1tobit/clad.md). The 159-row sensitivity recovers the printed point after binary32 storage. Historical bootstrap fields differ |
| [`mma16p2mills.do`](https://cameron.econ.ucdavis.edu/mmabook/mma16p2mills.do) | 16.3.4 · 540 | 100 grid points | [MMA-MILLS](../../examples/mma-curves/README.md#inverse-mills-ratio) | Corrected lower-tail inverse Mills ratio, density and CDF |
| [`mma16p3selection.do`](https://cameron.econ.ucdavis.edu/mmabook/mma16p3selection.do) | 16.6 · 553–556, 565 | RAND mma16p3selection | [MMA-SELECTION](../../examples/mma16p3selection/README.md) | [MMA-RAND-REPORTS](../../examples/mma16p3selection/reports.md) with both Table 16.1 panels, two-part and joint selection fits. [MMA-RAND-TWO-PART](../../examples/mma16p3selection/twopart.md) reads original DTA for both two-part dollar panels. [MMA-RAND-LEVELS](../../examples/mma16p3selection/levels.md) checks joint and two-step retransformation with four discrepant ML extrema. [MMA-RAND-DESIGN](../../examples/mma16p3selection/diagnostics.md) checks collinearity and the manual second stages with nine R confidence endpoints differing. [MMA-RAND-RESIDUALS](../../examples/mma16p3selection/residuals.md) checks the sample summaries, residual variance and normality. [MMA-RAND-RIDGE](../../examples/mma16p3selection/bayes.md) adds empirical Bayes sensitivity for positive spending. [MMA-RAND-PENALTY](../../examples/mma16p3selection/regularized.md) reuses the same design for fixed penalties and refits. [MMA-RAND-CV](../../examples/mma16p3selection/cv.md) reserves the last site for evaluation. Two joint statistics were blank in the log |
| [`mma17p1km.do`](https://cameron.econ.ucdavis.edu/mmabook/mma17p1km.do) | 17.2, 17.5.1 · 574–575, 581–583 | strkdur | [MMA-DURATION](../../examples/mma17p1km/README.md) | [`stset dur`](../../examples/mma17p2kmextra/declared.md), [`sts list` and generated columns](../../examples/mma17p2kmextra/sts.md), [Cox baseline comparisons and pointwise limits](../../examples/mma17p1km/baseline.md), [Figure 17.1 and cumulative hazard plot](../../examples/mma17p4duration/graphs.md) |
| [`mma17p2kmextra.do`](https://cameron.econ.ucdavis.edu/mmabook/mma17p2kmextra.do) | 17.5.1 · 581–582 | 80 artificial spells | [MMA-DURATION-CENSOR](../../examples/mma17p2kmextra/README.md) | [`stsum` and `stdes`](../../examples/mma17p2kmextra/summary.md), [`stset duration, fail(failed=1)`](../../examples/mma17p2kmextra/declared.md), [`sts list` and `sts list, na`](../../examples/mma17p2kmextra/sts.md) with censoring and ties |
| [`mma17p3weib.do`](https://cameron.econ.ucdavis.edu/mmabook/mma17p3weib.do) | 17.6.1 · 584–586 | 800 grid points | [MMA-WEIBULL-CURVES](../../examples/mma-curves/README.md#weibull-curves) | Weibull density, survival, hazard and cumulative hazard |
| [`mma17p4duration.do`](https://cameron.econ.ucdavis.edu/mmabook/mma17p4duration.do) | 17.11 · 603–608 | ema1996 | [MMA-DURATION-WEIBULL](../../examples/mma17p4duration/README.md) | [MMA-DURATION-TABLES](../../examples/mma17p4duration/tables.md), [Figures 17.3–17.6](../../examples/mma17p4duration/graphs.md), [additional survival tests](../../examples/mma17p4duration/tests.md), [`stdes`](../../examples/mma17p2kmextra/summary.md), [exponential](../../examples/mma17p4duration/native_exponential.md), Weibull, Gompertz and Cox regressions |
| [`mma18p1heterogeneity.do`](https://cameron.econ.ucdavis.edu/mmabook/mma18p1heterogeneity.do) | 18.8 · 632–636 | ema1996 | [MMA-HAZARDS](../../examples/mma18p1heterogeneity/README.md) | Cox–Snell diagnostics and selected frailty analyses |
| [`mma19p1comprisks.do`](https://cameron.econ.ucdavis.edu/mmabook/mma19p1comprisks.do) | 19.5 · 658–662 | ema1996 | [MMA-HAZARDS](../../examples/mma19p1comprisks/README.md) | Cause-specific hazards and cumulative incidence |

## Counts, panels and clustering, Chapters 20–24

| Program | Section · pages | Input | Evidence | Scope and gaps |
| --- | --- | --- | --- | --- |
| [`mma20p1count.do`](https://cameron.econ.ucdavis.edu/mmabook/mma20p1count.do) | 20.3, 20.7 · 671–674, 690–692 | RAND mma20p1count | [MMA-COUNT](../../examples/mma20p1count/README.md) | Poisson and NB2 fits. [ZIP and ZINB2](../../examples/mma20p1count/zero_inflated.md) and [hurdle](../../examples/mma20p1count/hurdle.md) extensions on the original person-years. Table 20.6 remains unresolved |
| [`mma21p1panfeandre.do`](https://cameron.econ.ucdavis.edu/mmabook/mma21p1panfeandre.do) | 21.3 · 709–714 | PSID MOM | [MMA-PANEL](../../examples/mma21p1panel/inventory.md) | [Exact annual changes](../../examples/mma21p1panel/calendar.md), pooled, fixed and random effects, [three comparison tables](../../examples/mma21p1panel/comparisons.md) and [six paired matrices](../../examples/mma21p1panel/bootstrap_matrices.md) |
| [`mma21p2panmanual.do`](https://cameron.econ.ucdavis.edu/mmabook/mma21p2panmanual.do) | 21.3.2, 21.3.4 · 710, 719 | PSID MOM | [MMA-PANEL](../../examples/mma21p1panel/manual_inventory.md) | [Declared keys, within and between transformations](../../examples/mma21p1panel/declared.md). [Four manual panel comparisons and two diagnostics](../../examples/mma21p1panel/manual_comparisons.md), including the [native Between comparison](../../examples/mma21p1panel/native_between.md) and [four fixed-design matrices](../../examples/mma21p1panel/manual_bootstrap_matrices.md) |
| [`mma21p3panresiduals.do`](https://cameron.econ.ucdavis.edu/mmabook/mma21p3panresiduals.do) | 21.3.4 · 713–715 | PSID MOM | [MMA-PANEL](../../examples/mma21p1panel/residual_inventory.md) | [Native FE and RE idiosyncratic residuals](../../examples/mma21p1panel/residual_summary.md), [RE year correlations](../../examples/mma21p1panel/random_effects_residual_correlations.md) and serial dependence analyses |
| [`mma21p4pangls.do`](https://cameron.econ.ucdavis.edu/mmabook/mma21p4pangls.do) | 21.5.5 · 725 | PSID MOM | [MMA-PANEL](../../examples/mma21p1panel/gls_inventory.md) | [Eight working and adjusted reports](../../examples/mma21p1panel/gee_p4.md) with [unstructured sensitivity](../../examples/mma21p1panel/pooled_pivot.md) and [three bootstrap listings](../../examples/mma21p1panel/gee_bootstrap_matrices.md). Logged SE differences and absent fourth matrix documented |
| [`mma22p1pangmm.do`](https://cameron.econ.ucdavis.edu/mmabook/mma22p1pangmm.do) | 22.3 · 754–756 | PSID MOMprecise | [MMA-PANEL-GMM](../../examples/mma22p1panel/README.md) | First-difference IV and panel GMM designs |
| [`mma23p1pannonlin.do`](https://cameron.econ.ucdavis.edu/mmabook/mma23p1pannonlin.do) | 23.3 · 792–795 | patr7079 | [MMA-NLPANEL](../../examples/mma23p1pannonlin/inventory.md) | [Five annual lags](../../examples/mma21p1panel/calendar.md#chapter-23-patent-history), [named linear panel reports](../../examples/mma23p1pannonlin/linear_panel.md#named-comparison), [MMA-POOLED-REPORTS](../../examples/mma23p1pannonlin/pooled_poisson.md#named-comparison), [MMA-PANEL-POISSON-REPORTS](../../examples/mma23p1pannonlin/mixed_poisson.md), [MMA-LOG-GEE](../../examples/mma23p1pannonlin/gee_comparison.md) and [MMA-PATENT-BOOT-MATRICES](../../examples/mma23p1pannonlin/bootstrap_matrices.md) |
| [`mma24p1olscluster.do`](https://cameron.econ.ucdavis.edu/mmabook/mma24p1olscluster.do) | 24.7 · 848–853 | Vietnam ex1 | [MMA-SURVEY](../../examples/mma24p1olscluster/inventory.md) | [MMA-HOUSEHOLD-REPORTS](../../examples/mma24p1olscluster/household_comparisons.md) and [MMA-HOUSEHOLD-BOOT-RATIOS](../../examples/mma24p1olscluster/household_bootstrap_ratios.md) for pooled OLS, FE and feasible RE GLS |
| [`mma24p2poiscluster.do`](https://cameron.econ.ucdavis.edu/mmabook/mma24p2poiscluster.do) | 24.7 · 848–853 | Vietnam ex2 | [MMA-SURVEY](../../examples/mma24p2poiscluster/README.md) | [MMA-VIETNAM-FRACTIONAL](../../examples/mma24p2poiscluster/fractional.md) (method extension), [MMA-VIETNAM-DISTRIBUTIONS](../../examples/mma24p2poiscluster/individual_distributions.md), [visit histogram](../../examples/mma24p2poiscluster/individual_histogram.md), [MMA-VIETNAM-BOOT-RATIOS](../../examples/mma24p2poiscluster/individual_bootstrap_ratios.md), [MMA-POOLED-REPORTS](../../examples/mma24p2poiscluster/README.md#named-pooled-comparison) and [MMA-PANEL-POISSON-REPORTS](../../examples/mma23p1pannonlin/mixed_poisson.md) |

## Treatment, measurement error and missingness, Chapters 25–27

| Program | Section · pages | Input | Evidence | Scope and gaps |
| --- | --- | --- | --- | --- |
| [`mma25p1treatment.do`](https://cameron.econ.ucdavis.edu/mmabook/mma25p1treatment.do) | 25.8.1–4 · 889–893 | nswpsid | [MMA-TREATMENT](../../examples/mma25p1treatment/README.md) | Earnings comparisons, adjustment and [two-way differences in differences](../../examples/mma25p1treatment/did.md) with a [paired adjustment extension](../../examples/mma25p1treatment/drdid.md) |
| [`mma25p2matching.do`](https://cameron.econ.ucdavis.edu/mmabook/mma25p2matching.do) | 25.8.5 · 893–896 | nswpsid | [MMA-PSBALANCE](../../examples/mma25p2matching/README.md), [MMA-PSMATCH](../../examples/mma25p2matching/matching.md), [MMA-PSBOOT](../../examples/mma25p2matching/bootstrap.md) | Table 25.5 distributions and flags, Table 25.6 method variants, two radius weighting rules, fixed-weight diagnostics and seeded descriptive spreads. Historical logit differences, exact 2005 draws and valid matching inference remain open |
| [`mma25p3extra.do`](https://cameron.econ.ucdavis.edu/mmabook/mma25p3extra.do) | 25.8 · 889–896 | NSW experiment and CPS | [MMA-NSW-EXPERIMENT](../../examples/mma25p3extra/README.md), [MMA-NSW-DML](../../examples/mma25p3extra/dml.md), [MMA-CPS](../../examples/mma25p3extra/cps.md), [MMA-CPS-BOOT](../../examples/mma25p3extra/cps_bootstrap.md) | Experimental OLS benchmark, CPS assignment, balance, matched contrasts and descriptive resampling. Exact historical streams and valid matching inference remain open |
| [`mma26p1melogit.do`](https://cameron.econ.ucdavis.edu/mmabook/mma26p1melogit.do) | 26.5 · 919 | simulated mismeasurement | [MMA-ME-LOGIT](../../examples/mma26p1melogit/README.md) | Corrected Table 26.1 logit attenuation and [MMA-ME-CORRECTION](../../examples/mma26p1melogit/correction.md) on one replication |
| [`mma27p1milinear.do`](https://cameron.econ.ucdavis.edu/mmabook/mma27p1milinear.do) | 27.8.1 · 936–937 | mma27linear1–4 | [MMA-MISSING-LINEAR](../../examples/mma27p1milinear/README.md) | Complete cases, single fill and pooled linear estimates |
| [`mma27p2milinear.sas`](https://cameron.econ.ucdavis.edu/mmabook/mma27p2milinear.sas) | 27.8.1 · 936–937 | mma27linear1–4 | [MMA-MISSING-LINEAR](../../examples/mma27p1milinear/normal_mi.md) | Joint-normal chains and pooling. SAS random streams differ |
| [`mma27p3milogit.do`](https://cameron.econ.ucdavis.edu/mmabook/mma27p3milogit.do) | 27.8.2 · 937–939 | mma27logit1–4 | [MMA-MISSING-LOGIT](../../examples/mma27p3milogit/baseline.md) | Logit complete cases and mean fill |
| [`mma27p4milogit.sas`](https://cameron.econ.ucdavis.edu/mmabook/mma27p4milogit.sas) | 27.8.2 · 937–939 | mma27logit1–4 | [MMA-MISSING-LOGIT](../../examples/mma27p3milogit/README.md) | Joint-normal imputation with logit, covariance and joint inference |
