# Is the re-employment hazard ratio constant over time?

The [Table 17.8 Cox design](cox.md) models proportional hazards for a
full-time exit from unemployment. A [comparison at fixed rates](ui_contrasts.md)
gives a fitted hazard ratio of 0.412 for UI receipt. Can that single
number describe the association at every observed duration?

## Check the assumption

From the directory containing the [prepared CSV](README.md#reproduce-the-original-analysis),
with a local build of TabDat, run

```sh
ex="$repo/examples/mma17p4duration"
bin="$repo/target/debug/tabdat-explore-rs"
"$bin" --text -f "$ex/ph.td"
"$bin" --json -f "$ex/ph.td" > ph.json
```

The [script](ph.td) checks the original 3,343 spells, keeps all 102
all-zero status records as censored and reconstructs the two UI products.
It fits all 40 predictors with Breslow ties. The 1,073 full-time events
occur at 24 distinct times. This additional diagnostic uses model-based
information. The [author analysis](hazard_ratios.md) uses a sandwich
covariance for inference on the same point estimates.

Run `estat phtest` for a joint test that all coefficients are constant
against a linear change in analysis time. `detail` adds one test per
predictor. Choose at most one transform and specify the main test before
looking at the results. Here we use time in two-week intervals as the
primary test and show three sensitivity checks.

| Command | Time function at a failure | Global χ²(40) | Upper tail |
| --- | --- | ---: | ---: |
| `estat phtest, detail` | Observed time | 124.232850 | 1.457e-10 |
| `estat phtest, detail log` | Natural log of time | 179.321446 | 1.503e-19 |
| `estat phtest, detail rank` | Midrank of exit times including censors | 169.814379 | 6.285e-18 |
| `estat phtest, detail km` | One minus Kaplan–Meier survival immediately before the event | 162.813050 | 9.472e-17 |

**The data argue against constant coefficients.** With analysis time,
the one-df statistics are 58.60 for `ui`, 48.26 for `rr_ui` and 30.66
for `dr_ui`. The individual tests are correlated and unadjusted for
multiple testing. The `ui` term alone describes a comparison at zero
rates, outside the observed combinations. These diagnostics flag time
variation in the design. They do not directly test the contrast at the
medians, estimate its trajectory or establish a causal effect. A robust
standard error cannot repair a misspecified time pattern. See the
[stratified fit](strata.md) for separate UI risk sets and a new check
of the other slopes.

## Calculation and independent verification

The command uses the [analysis-time default and transformation choices](https://www.stata.com/manuals13/ststcoxph-assumptiontests.pdf).
Its numerical reference is the [score test in R survival](https://stat.ethz.ch/R-manual/R-devel/library/survival/html/cox.zph.html).
For each failure time t, subtract the fitted risk-weighted covariate
mean from each failing row. Sum those Schoenfeld residuals to form
the vector r(t). Let V(t) be the weighted risk-set covariance times the
number of events. Include all rows with entry < t ≤ exit, including
tied censors. Center g(t) over failures with ties repeated.

The interaction score is U = Σ g(t) r(t). Form A = Σ V(t),
B = Σ g(t) V(t) and C = Σ g(t)² V(t). Adjust for all fitted constant
slopes with S = C − Bᵀ A⁻¹ B. The global statistic is Uᵀ S⁻¹ U.
The test of a single time interaction uses Uⱼ² / Sⱼⱼ. The implementation
rescales the time functions and factors the joint information matrix.
It stores compact results with the fitted model. Editing a time or
covariate column does not recompute them.

```sh
Rscript "$ex/ph_reference.R" duration.csv reference.csv
python3 -B "$ex/check_ph.py" ph.json reference.csv
```

The [R reference](ph_reference.R) fits `coxph` and checks `cox.zph`
against explicit risk matrices for the augmented design. The
[comparison](check_ph.py) checks row membership, predictor order,
counts, transforms, degrees of freedom and all 164 statistics and tails.
Allow 1e-8 times 1 + |reference| for χ² across independent optimizers.
A relative 1e-7 tolerance with denominator floor 1e-300 for tails
allows for amplification of small statistic differences. On the
original data the respective maxima were 5.2e-14 and 1.4e-12 or less.
The [heart example](../heart-cox/README.md#check-proportional-hazards)
covers delayed entry and changing covariates.

For a failure case, add `robust` to the `stcox` fit. The diagnostic
requires model-based covariance. A baseline-only fit, one distinct
failure time or a singular joint interaction design also prevents a
test. A failed diagnostic leaves the fit and table intact. The four tests
are an extension to the textbook analysis and are not printed MMA values.
