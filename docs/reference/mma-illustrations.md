# MMA figures and tables

Use this register to find a numbered illustration from Cameron and Trivedi,
*Microeconometrics: Methods and Applications* (2005). Pages refer to the
printed edition. **All 43 figures and 102 tables** in the
[Cambridge front matter, pp. xv–xix](https://assets.cambridge.org/97805218/48053/frontmatter/9780521848053_frontmatter.pdf#page=15)
have one row each, including five appendix tables. All figure numbers and
pages also match the [authors' figure index](https://cameron.econ.ucdavis.edu/mmabook/mmafigures.html).
It links files for 42 of the 43 entries.

Read this alongside the [59 companion programs](mma-program-inventory.md)
and [replication ledger](microeconometrics-coverage.md). The numbers and
pages identify the original work. The descriptions state TabDat's narrower
evidence or the next check. Several illustrations use one program. Some
worked examples, exercises and sensitivity analyses have no table or
figure number, so the numbered lists alone cannot establish book coverage.

- **Validated** means the specific calculation or adaptation described here
  has linked independent evidence. Follow the link for its sample, design,
  inference, failure tests and numerical limits. Historical streams, rendering
  and printed rounding can differ.
- **In progress** identifies a linked implementation with an unresolved
  portion of the illustration or a specific source difference.
- **Planned** identifies a numerical check without sufficient evidence.
  A related script can provide the inputs.
- **Blocked** identifies a specific unresolved input or specification.
- **Context** marks a definition, taxonomy, conceptual schematic, reference
  formula or literature comparison. It confers no analytical coverage and
  excludes no illustration from review. Reclassify it if a numerical
  replication is identified.

## Find and verify entries

```sh
python3 tools/check_mma_inventory.py
python3 tools/check_mma_inventory.py --chapter 25
python3 tools/check_mma_inventory.py --open
```

The [checker](../../tools/check_mma_inventory.py) validates the unique
locator/page pairs, allowed statuses and local evidence links offline. It
does not determine whether an estimator is correct. When evidence changes,
update the corresponding row and the ledger. The locator digest stays fixed
unless the edition or the source list changes.

To repeat the publisher cross-check from the repository root, use
`pdftotext` from Poppler with layout preservation.

```sh
set -eu
work=$(mktemp -d)
curl -fsSL https://assets.cambridge.org/97805218/48053/frontmatter/9780521848053_frontmatter.pdf \
  -o "$work/front.pdf"
pdftotext -layout "$work/front.pdf" "$work/front.txt"
python3 tools/check_mma_inventory.py --publisher "$work/front.txt"
```

The checked publisher PDF has SHA-256
`cceff706ee1094959efa96246063eadf3a3451e8d84c23c330115de734059d4b`.
The authors' HTML figure list has SHA-256
`fbf8ac1338e9ca08ec8a5368fb1fb047e23c52041e6643de87831505acb2243e`.
The checker compares the extracted pairs so layout metadata can change
without changing any locator.

## 1–6 · Designs and estimators

| Locator | Page | Status | Analysis, evidence and gaps |
| --- | ---: | --- | --- |
| Table 1.1 | 11 | Context | Organization of the text. |
| Table 1.2 | 15 | Context | Suggested teaching sequence. |
| Table 1.3 | 17 | Context | Terminology and abbreviations. |
| Figure 3.1 | 50 | Context | Diagram of randomized assignment. Record the design before fitting outcomes. |
| Table 3.1 | 51 | Context | Catalog of randomized studies. Individual study replications would need their own data and protocols. |
| Table 3.2 | 54 | Context | Catalog of naturally occurring experiments. Check identification separately for any selected study. |
| Table 4.1 | 67 | Context | How the prediction target depends on the loss. |
| Table 4.2 | 83 | Context | Reference formulas for linear fits and uncertainty. |
| Table 4.3 | 84 | Validated | Compare weighted and unweighted regressions under known heteroskedasticity. [Evidence](../../examples/mma04linear/README.md) |
| Figure 4.1 | 89 | Validated | Trace the household expenditure slope over quantiles using the original DTA and common paired draws. [Evidence](../../examples/mma04p2qreg/original_dta.md) |
| Figure 4.2 | 90 | Validated | Compare predicted household quantiles over the same covariate range. [Evidence](../../examples/mma04p2qreg/original_dta.md) |
| Table 4.4 | 103 | Validated | Check simulated IV, the two-stage construction and robust uncertainty. [Evidence](../../examples/mma04linear/README.md) |
| Table 4.5 | 111 | Validated | Compare schooling returns and diagnostics at the author program's storage precision. [Evidence](../../examples/mma04p4ivweak/table_4_5.md) |
| Table 5.1 | 121 | Context | Large-sample conditions for extremum estimates. |
| Table 5.2 | 122 | Context | Three evaluation designs for response derivatives. See the separate numerical demonstration. [Example](../../examples/mma05p4margeffects/README.md) |
| Table 5.3 | 140 | Context | Likelihood reference families. |
| Table 5.4 | 148 | Context | Examples of exponential-family parameterizations. |
| Table 5.5 | 151 | Context | Catalog of nonlinear conditional means. |
| Table 5.6 | 156 | Context | Nonlinear weighting and covariance formulas. |
| Table 5.7 | 161 | Validated | Compare five fits on the same 10,000 generated observations under working and sandwich uncertainty. [Evidence](../../examples/mma05table57/README.md) |
| Table 6.1 | 172 | Context | Examples of identifying moment conditions. |
| Table 6.2 | 186 | Context | Linear IV weighting and efficiency formulas. |
| Table 6.3 | 195 | Context | Nonlinear IV weighting and efficiency formulas. |
| Table 6.4 | 199 | Validated | Use all 200 archived observations and the supplied squared variables in the through-origin specification. [Evidence](../../examples/mma06p1nl2sls/README.md) |

## 7–13 · Tests, smoothing and simulation

| Locator | Page | Status | Analysis, evidence and gaps |
| --- | ---: | --- | --- |
| Table 7.1 | 242 | Validated | Compare four likelihood-based Poisson test cases. [Evidence](../../examples/mma07p1mltests/README.md) |
| Figure 7.1 | 249 | Validated | Vary the alternative in the single-restriction Wald test and check all three power curves. [Evidence](../../examples/mma07p2power/README.md) |
| Figure 7.2 | 253 | Validated | Compare simulated probit pivots under the null with a standard normal density. [Evidence](../../examples/mma07p3montecarlo/README.md) |
| Table 7.2 | 253 | Validated | Audit simulated size and rejection frequencies including the failure policy. [Evidence](../../examples/mma07p3montecarlo/README.md) |
| Table 8.1 | 270 | Validated | Evaluate five Poisson moment restrictions on a common sample. [Evidence](../../examples/mma08p1cmtests/README.md) |
| Table 8.2 | 284 | Validated | Account for overlap between the candidate Poisson specifications. [Evidence](../../examples/mma08p2nonnested/README.md) |
| Table 8.3 | 291 | Validated | Compare fit measures for two count regressions on the same 100 rows. [Evidence](../../examples/mma08p3diagnostics/README.md) |
| Figure 9.1 | 296 | Validated | Verify bin membership and heights for the PSID wage sample. [Evidence](../../examples/mma09p1np/histogram.md) |
| Figure 9.2 | 296 | Validated | Compare smoothing bandwidths on the log wage grid. [Evidence](../../examples/mma09p1np/README.md) |
| Figure 9.3 | 297 | Validated | Measure three pointwise tie ranges on 177 observations. The narrow span has 145 endpoint differences under stable order. The historical sort is unidentified. [Evidence](../../examples/lowess-ties/README.md) |
| Figure 9.4 | 300 | Validated | Compare four density kernels at common PSID evaluation points. [Evidence](../../examples/mma09p1np/kernels.md) |
| Table 9.1 | 300 | Context | Kernel definitions. The linked supplement evaluates ten shapes. [Example](../../examples/mma-curves/README.md) |
| Figure 9.5 | 309 | Validated | Check both running means and their truncated endpoint windows on 100 generated rows. [Evidence](../../examples/mma09p2npmore/README.md) |
| Figure 9.6 | 310 | Validated | Compare tricube local fits with the fitted cubic on the same grid. [Evidence](../../examples/mma09p2npmore/README.md) |
| Figure 9.7 | 317 | Validated | Verify backward differences and the missing first derivative. [Evidence](../../examples/mma09p2npmore/README.md) |
| Table 9.2 | 323 | Context | Examples of models with an unknown function and finite-dimensional parameters. |
| Table 10.1 | 339 | Validated | Audit six updates on the exponential mean scale against the closed form. [Evidence](../../examples/mma10p1gradient/README.md) |
| Table 10.2 | 350 | Context | Optimization troubleshooting checklist. |
| Table 11.1 | 367 | Validated | Compare resampling inference on a duration slope over 999 pairs draws. [Evidence](../../examples/mma11p1boot/README.md) |
| Figure 11.1 | 368 | Validated | Check the shape of the resampled exponential regression pivot. [Evidence](../../examples/mma11p1boot/README.md) |
| Table 11.2 | 369 | Context | Resampling notation. |
| Table 12.1 | 392 | Validated | Check normal expectations by quadrature and seeded simulation. [Evidence](../../examples/mma12p1integration/README.md) |
| Table 12.2 | 398 | Validated | Assess simulated likelihood for the generated location model. [Evidence](../../examples/mma12p2mslmsm/README.md) |
| Table 12.3 | 404 | Validated | Compare the corresponding simulated-moments calculation. [Evidence](../../examples/mma12p2mslmsm/README.md) |
| Figure 12.1 | 411 | Validated | [All 100 Halton locations](../../examples/mma12p3draws/halton.md) agree at print resolution. Compare three explicitly seeded samples. Historical pseudorandom stream unknown. |
| Figure 12.2 | 413 | Validated | Follow a fixed uniform draw to the exponential quantile and check the CDF. [Evidence](../../examples/mma12p3draws/README.md) |
| Figure 12.3 | 414 | Validated | Verify the candidate density and acceptance envelope on the source grid. [Evidence](../../examples/mma12p3draws/README.md) |
| Figure 13.1 | 424 | Validated | Overlay prior, data likelihood and posterior for the normal mean. [Evidence](../../examples/mma13p1bayesthm/README.md) |
| Table 13.1 | 425 | Context | Elements of Bayesian inference. |
| Table 13.2 | 428 | Context | Prior and posterior families under conjugacy. |
| Table 13.3 | 454 | Validated | Cross sample size, chain length and prior variance using the native random stream. The book used a clock seed. [Evidence](../../examples/mma13p2bayesgibbs/sensitivity.md) |
| Table 13.4 | 457 | Context | Qualitative strength of evidence from model odds. |

## 14–16 · Choice and selection

| Locator | Page | Status | Analysis, evidence and gaps |
| --- | ---: | --- | --- |
| Table 14.1 | 464 | Validated | Verify 60 descriptive statistics on the full and two mode-specific samples. [Evidence](../../examples/mma14p1binary/README.md) |
| Table 14.2 | 465 | Validated | Compare probability models and linear benchmarks under both covariance conventions. [Evidence](../../examples/mma14p1binary/README.md) |
| Figure 14.1 | 466 | Validated | Check charter and pier outcomes and fitted values for all 630 fishing decisions. [Evidence](../../examples/mma14p1binary/README.md) |
| Table 14.3 | 467 | Context | Binary response link functions. |
| Table 15.1 | 492 | Validated | Audit the original attributes and choices for all 1,182 fishing decisions. [Evidence](../../examples/mma15p1mnl/data_summary.md) |
| Table 15.2 | 493 | Validated | Check the three principal specifications and their joint covariance matrices. The newer probability intervals extend these fits. [Evidence](../../examples/mma15p1mnl/README.md) |
| Table 15.3 | 493 | Validated | [All 32 scaled derivatives and two sets of finite changes](../../examples/mma15p1mnl/substitution.md). The 31 matching printed derivatives leave one asymmetric private-boat response of 0.080 vs 0.085. |
| Figure 15.1 | 516 | Context | Diagram of a choice hierarchy. The model specification must still identify scale and normalization. |
| Figure 16.1 | 531 | Validated | Separate latent, selected and censored Gaussian means across the design. [Evidence](../../examples/mma16p1tobit/figure.md) |
| Figure 16.2 | 540 | Validated | Check lower-tail Mills ratios on 100 thresholds using the corrected formula. [Evidence](../../examples/mma-curves/README.md) |
| Table 16.1 | 554 | Validated | Compare the two panels of the RAND expenditure and selection results on their respective samples. [Evidence](../../examples/mma16p3selection/reports.md) |

## 17–19 · Duration

| Locator | Page | Status | Analysis, evidence and gaps |
| --- | ---: | --- | --- |
| Figure 17.1 | 575 | Validated | Verify the strike survival steps on the original durations. [Evidence](../../examples/mma17p4duration/graphs.md) |
| Table 17.1 | 577 | Context | Terminology for events, hazards and survivors. |
| Table 17.2 | 582 | Validated | [Three printed failure intervals and two later rows](../../examples/mma17p2kmextra/intervals.md) from the same 80 spells. Exact fractions and R survival curves agree. |
| Table 17.3 | 583 | Validated | Verify failure sets and the survivor estimate on 566 strike durations. [Evidence](../../examples/mma17p1km/README.md) |
| Table 17.4 | 584 | Context | Distribution identities and moments for the baseline models. |
| Figure 17.2 | 585 | Validated | Trace four Weibull functions under the specified shape and scale. [Evidence](../../examples/mma-curves/README.md) |
| Table 17.5 | 585 | Context | Parametric duration reference formulas. The linked curves show the Weibull case. [Example](../../examples/mma-curves/README.md) |
| Table 17.6 | 603 | Validated | Check ten summary variables with the full displaced-worker cohort. [Evidence](../../examples/mma17p4duration/tables.md) |
| Figure 17.3 | 604 | Validated | Estimate the event-free share of displaced workers across observed exits. [Evidence](../../examples/mma17p4duration/graphs.md) |
| Figure 17.4 | 605 | Validated | Compare product limits by unemployment insurance status. [Evidence](../../examples/mma17p4duration/graphs.md) |
| Table 17.7 | 605 | Validated | Audit the product limit and cumulative hazard, overall and by insurance status. [Evidence](../../examples/mma17p4duration/tables.md) |
| Figure 17.5 | 606 | Validated | Accumulate hazard increments using the full displaced-worker risk sets. [Evidence](../../examples/mma17p4duration/graphs.md) |
| Figure 17.6 | 606 | Validated | Verify hazard steps separately for the two insurance groups. [Evidence](../../examples/mma17p4duration/graphs.md) |
| Table 17.8 | 607 | Validated | Check all four coefficient specifications on the 3,343 spells with the same full-time exit definition. [Evidence](../../examples/mma17p4duration/README.md) |
| Table 17.9 | 608 | Validated | Verify transformed covariate ratios and keep the shape parameters separate. [Evidence](../../examples/mma17p4duration/hazard_ratios.md) |
| Figure 18.1 | 627 | Context | Stock sampling schematic. Specify how the observation date selects longer spells. |
| Figure 18.2 | 633 | Validated | Compare the exponential residual curve with the unit-slope reference. [Evidence](../../examples/mma18p1heterogeneity/README.md) |
| Figure 18.3 | 633 | Validated | Use the marginal residual after allowing for gamma heterogeneity. [Evidence](../../examples/mma18p1heterogeneity/exponential_gamma.md) |
| Table 18.1 | 634 | Validated | Compare exponential gamma and inverse-Gaussian mixtures on 3,343 spells. Refit the omitted specification and flag four printed differences. [Evidence](../../examples/mma18p1heterogeneity/duration_models.md) |
| Figure 18.4 | 635 | Validated | Repeat the diagnostic under a Weibull baseline. [Evidence](../../examples/mma18p1heterogeneity/README.md) |
| Table 18.2 | 635 | Validated | Compare ordinary and mixed Weibull likelihoods, shape, variance, joint inference and predictions. Six printed cells differ. [Evidence](../../examples/mma18p1heterogeneity/duration_models.md) |
| Figure 18.5 | 636 | Validated | Recompute the residual distribution with inverse-Gaussian mixing. [Evidence](../../examples/mma18p1heterogeneity/README.md) |
| Table 19.1 | 654 | Context | Dependence functions used in joint duration models. |
| Table 19.2 | 659 | Validated | Check three ordinary and three mixed exponential regressions. Both log likelihood totals and all 42 SEs match. Eight coefficients differ beyond rounding and truncation. [Evidence](../../examples/mma19p1comprisks/exponential_risks.md) |
| Table 19.3 | 660 | Validated | Check three exit definitions under Weibull, mixed Weibull and Cox specifications against the companion log. Keep printed discrepancies separate. [Evidence](../../examples/mma19p1comprisks/README.md) |
| Figure 19.1 | 661 | Validated | Evaluate three net survivors at the zero profile with tied exits. [Evidence](../../examples/mma19p1comprisks/README.md) |
| Figure 19.2 | 662 | Validated | Accumulate cause-specific Breslow jumps at the same profile. [Evidence](../../examples/mma19p1comprisks/README.md) |

## 20–24 · Counts, panels and clustering

| Locator | Page | Status | Analysis, evidence and gaps |
| --- | ---: | --- | --- |
| Table 20.1 | 666 | Context | Literature comparison of zero proportions. Identify the source studies before attempting new estimates. |
| Table 20.2 | 667 | Context | Comparison of published patent panels. The later firm application uses its own cohort. |
| Table 20.3 | 672 | Validated | [59 RAND frequencies](../../examples/mma20p1count/visits.md), all 17 displayed low counts and the maximum. The printed 1.0% includes 21. A strict cutoff gives 0.9%. |
| Table 20.4 | 672 | Validated | [All 36 RAND log moments](../../examples/mma20p1count/visits.md) on the original DTA. After six published corrections 35 printed moments agree. CHILD is 0.401 in the data and 0.402 in print. |
| Table 20.5 | 673 | Validated | Compare Poisson and NB2 estimates under model-based and robust uncertainty on 20,186 person-years. [Evidence](../../examples/mma20p1count/README.md) |
| Table 20.6 | 674 | In progress | Observed and fitted frequencies match the revised program. Printed NB2 probabilities differ. [Evidence](../../examples/mma20p1count/README.md) |
| Table 21.1 | 699 | Context | Mapping from assumptions to linear panel estimators. |
| Table 21.2 | 710 | Validated | Refit six PSID designs and 3,000 whole-person resamples. Check 72 numeric entries and six blanks. Five full-sample results and four bootstrap SEs differ from print. [Evidence](../../examples/mma21p1panel/compact.md) |
| Figure 21.1 | 712 | Validated | Check 5,320 pooled observations, OLS, LOWESS and all 253 distinct smoother endpoints against the authors’ drawing. [Evidence](../../examples/lowess-ties/README.md) |
| Figure 21.2 | 713 | Validated | Compare 532 person means and 269 smoother endpoints. The largest tie range is 0.002252. [Evidence](../../examples/lowess-ties/README.md) |
| Figure 21.3 | 713 | Validated | Check the recentered within series and 284 smoother endpoints. Keep its auxiliary OLS variance separate from fixed effects. [Evidence](../../examples/lowess-ties/README.md) |
| Figure 21.4 | 714 | Validated | Verify 4,788 consecutive differences and 195 smoother endpoints, with corrected axis labels. [Evidence](../../examples/lowess-ties/README.md) |
| Table 21.3 | 714 | Validated | Verify the year-pair matrix on pooled residuals. [Evidence](../../examples/mma21p1panel/pooled_residual_correlations.md) |
| Table 21.4 | 715 | Validated | Verify the year-pair matrix after removing worker effects. [Evidence](../../examples/mma21p1panel/within_residual_correlations.md) |
| Table 21.5 | 721 | Context | Variance formulas for pooled regressions. |
| Table 21.6 | 724 | Context | Equicorrelation variance identities. The program header uses this number for the comparison on page 725. |
| Table 21.7 | 725 | Validated | Compare four working structures using explicit pooled pivots. Check 15 printed matches and four differences. Diagnose 69 failed refits separately from the missing fourth SE. [Evidence](../../examples/mma21p1panel/pooled_gls.md) |
| Table 22.1 | 752 | Context | Instruments implied by different timing assumptions. |
| Table 22.2 | 755 | Validated | [Five differenced hours columns](../../examples/mma22p1panel/hours.md) agree with independent calculations. Two printed cells differ. The separate historical first-stage F discrepancies remain open. |
| Figure 23.1 | 793 | Validated | Check the pooled patent curve on 1,730 observations. Measure sensitivity to R&D ties and compare 593 smoother endpoints. [Evidence](../../examples/lowess-ties/README.md) |
| Table 23.1 | 794 | In progress | The [expanded fits](../../examples/mma23p1pannonlin/distributed_lags.md) agree with R on four sums. All differ from print. Reconcile the simple models and SEs separately. [Evidence](../../examples/mma23p1pannonlin/inventory.md) |
| Table 24.1 | 823 | Context | Designs for drawing samples within strata. |
| Table 24.2 | 832 | Context | Assumptions for estimation with grouped errors. |
| Table 24.3 | 850 | Validated | Compare four samples, using Chapter 4 for urban status and education years. Three medical spending measures are absent. Age and injury differ. [Evidence](../../examples/mma24p1olscluster/summary.md) |
| Table 24.4 | 851 | Validated | Seven companion fits, all 35 OLS, FE and RE absolute ratios, three tests, and GLS at the stated correlation. At rho 0.12 no single-commune omission explains the 4,977-household fit. [Evidence](../../examples/mma24p1olscluster/household_models.md) |
| Table 24.5 | 852 | Validated | All 11 counts match before row 27,734. The final 32 people explain the full log totals. Three fractions differ from rounding. [Evidence](../../examples/mma24p2poiscluster/visits.md) |
| Table 24.6 | 852 | Validated | Two samples, five models each. All printed pooled slopes and intercept match by truncation on the first segment. Cluster, FE and RE statistics differ. [Evidence](../../examples/mma24p2poiscluster/visit_models.md) |

## 25–27 · Treatment, measurement and imputation

| Locator | Page | Status | Analysis, evidence and gaps |
| --- | ---: | --- | --- |
| Table 25.1 | 865 | Context | Potential outcomes and observation rules. |
| Table 25.2 | 868 | Context | Population and treated-sample effect definitions. |
| Figure 25.1 | 880 | Context | Diagram of the response at a treatment threshold. A fitted discontinuity needs a separate design. |
| Figure 25.2 | 883 | Context | Assignment probabilities under deterministic and probabilistic threshold rules. |
| Table 25.3 | 890 | Validated | All 26 printed cells under the source flags and 24 means in the corrected log. [NSW and PSID summaries](../../examples/mma25p1treatment/earnings.md) |
| Table 25.4 | 891 | Validated | [Five comparisons](../../examples/mma25p1treatment/training.md) include HC1 and clustered alternatives. Raw flags plus within-bin controls recover $995. The revised log uses unadjusted contrasts. No stratified SE. |
| Figure 25.3 | 892 | Validated | [Four earnings panels](../../examples/mma25p1treatment/earnings.md) compare both codings with source-order ties. The earnings cutoff affects dots only. Historical tie ordering remains unknown. |
| Table 25.5 | 894 | Validated | [Compare eight designs](../../examples/mma25p2matching/distribution.md). Corrected DW02 recovers the six rows despite the DW99 caption. The seven DW99 endpoints in the text agree with a five-block start. |
| Table 25.6 | 895 | Validated | [Reconstruct the twelve comparisons](../../examples/mma25p2matching/printed.md). All matched counts and percentages agree. One kernel estimate and four radius SEs differ at nearest-dollar precision. No bootstrap inference. |
| Table 25.7 | 896 | Validated | [Original study comparison](../../examples/mma25p2matching/study.md) recovers the five estimates, distinct control counts and 55 weighted means. Historical nearest tie order and 500 bootstrap draws are unknown. The SEs do not support inference. |
| Table 26.1 | 919 | Validated | Audit the corrected 6,000-fit experiment under a reproducible native stream. [Evidence](../../examples/mma26p1melogit/README.md) |
| Table 26.2 | 920 | Validated | [Run both ratio grids](../../examples/mma26p1melogit/power.md) under declared noise and signal assumptions. Check 5,400 paired comparisons. The printed slopes differ. |
| Figure 27.1 | 924 | Context | Missing predictor patterns. Track the assumed missingness mechanism in the imputation workflows. |
| Table 27.1 | 935 | Validated | [All nine relative efficiencies](../../examples/mma27p1milinear/efficiency.md) agree under truncation to three decimals. Three differ from rounding. The grid uses assumed percentages. |
| Table 27.2 | 936 | Validated | OLS, high correlation, 10% missing. [Companion columns 1–3](../../examples/mma27p1milinear/replay.md) and [four native MI spacings](../../examples/mma27p1milinear/spacing.md) checked. Different book seeds. |
| Table 27.3 | 937 | Validated | OLS, high correlation, 25% missing. [Companion columns 1–3](../../examples/mma27p1milinear/replay.md) and [four native MI spacings](../../examples/mma27p1milinear/spacing.md) checked. Different book seeds. |
| Table 27.4 | 937 | Validated | OLS, low correlation. Corrected to 25% missing. The original 10% heading is a sensitivity check. [Companion columns 1–3](../../examples/mma27p1milinear/replay.md) and [four native MI spacings](../../examples/mma27p1milinear/spacing.md) checked. Different book seeds. |
| Table 27.5 | 938 | Validated | Logit, high correlation, 10% missing. [Companion columns 1–3](../../examples/mma27p1milinear/replay.md) and [four native MI spacings](../../examples/mma27p1milinear/spacing.md) checked. Different book seeds. |
| Table 27.6 | 939 | Validated | Logit, low correlation, 25% missing. [Companion columns 1–3](../../examples/mma27p1milinear/replay.md) and [four native MI spacings](../../examples/mma27p1milinear/spacing.md) checked. Different book seeds. |

## Appendices · Reference tables

| Locator | Page | Status | Analysis, evidence and gaps |
| --- | ---: | --- | --- |
| Table A.1 | 944 | Context | Reference results used to justify asymptotic inference. |
| Table B.1 | 957 | Context | Continuous distribution identities. |
| Table B.2 | 958 | Context | Simulation recipes for continuous variates. |
| Table B.3 | 959 | Context | Discrete distribution identities. |
| Table B.4 | 959 | Context | Simulation recipes for discrete variates. |
