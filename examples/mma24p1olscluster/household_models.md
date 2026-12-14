# Household expenditure and commune effects

[Run Table 24.4](household_models.td) of Cameron and Trivedi (2005, p. 851)
from the [original DTA](https://cameron.econ.ucdavis.edu/mmabook/vietnam_ex1.dta).
The [seven program columns](household_comparisons.md) explain nearly all the
OLS, FE and RE entries. The book also reports a separate feasible GLS fit
on 4,977 households. The [companion program](https://cameron.econ.ucdavis.edu/mmabook/mma24p1olscluster.do)
provides no such subsample or resampling sequence.

## Reproduce from the repository root

```sh
set -eu
cargo build --locked --release -p tabdat-explore-rs
h="$PWD/examples/mma24p1olscluster"
bin="$PWD/target/release/tabdat-explore-rs"
work=$(mktemp -d)
echo "$work"
cd "$work"
base=https://cameron.econ.ucdavis.edu/mmabook
curl -fsSL "$base/vietnam_ex1.dta" -o vietnam_ex1.dta
"$bin" --json -f "$h/household_models.td" > models.jsonl
cat re_correlations.csv household_bp_diagnostic.csv
```

Use `--text` in another fresh directory for the formatted comparisons.
The [household check](household_source.td) prepares `vietnam.csv` with all
5,999 source rows. Exclude 993 missing log outcomes. Keep two observed
zeros on the log scale. Use the program's numeric sex, farm and diploma
codes and all six predictors. The [alternative definitions](summary.md)
explain why replacing those variables would change the regression.

Read the last two tables for the fixed-correlation sensitivity checks and
the seven companion fits. They have separate outcome scales. The script
leaves `observed` active with the 5,006 estimation rows. The four
`*_predictions.csv` files cover pooled, Gaussian ML, LM and Hausman
workflows. `earlier_quasi.csv` and `all_quasi.csv` record the transformed
design, fitted values and residuals. Use an empty output folder. A failed
fit, inadmissible covariance difference or protected output path stops
subsequent commands and preserves earlier successful exports.

## Which columns agree?

For the log total expenditure slope, the three pooled columns give the same
estimate 0.67023. Its absolute test statistic falls from 16.01 under the
classical assumptions to 15.76 with HC1 and 12.68 with commune clustering.
The within-commune estimate is 0.60371, compared with 0.62689 for RE GLS.
These associations use one cross section of households. The row number
within a commune has no time interpretation.

- All 35 absolute test statistics across those five columns match at two
  decimals. Truncating coefficients toward zero at three places recovers
  all seven OLS, six FE slopes and all seven RE entries. The FE intercept
  under the observation-weighted normalization is **+0.03616**. The book's
  −0.051 repeats its education slope. Its reported absolute statistic 0.08
  agrees with the normalized estimate.
- The classical test of equal intercepts gives F(193, 4806) = 3.49.
  The [unbalanced LM diagnostic](household_bp_lm.md) gives 432.75 on one
  degree of freedom. The [joint Hausman test](household_hausman.md) gives
  17.89 on six degrees of freedom. These are classical comparisons with
  their respective error and exogeneity assumptions. They do not inherit
  the clustered covariance of the third pooled column.
- The RE variance fraction is 0.093815. RE squared correlations are 0.088301
  overall, 0.051785 within communes and 0.288425 between commune means.
  Truncation recovers the four printed values. The book places 0.088 in
  the OLS block. Ordinary OLS R² is 0.089621 and adjusted R² is 0.088528.
  The printed number alone cannot distinguish the adjusted statistic from
  the overall RE correlation when truncated.

## What can the second sample size tell us?

The text on pp. 849–850 describes averaging 100 estimates of the correlation
from resampled residual pairs. The [sensitivity calculation](household_quasi.td)
takes the reported 0.12 as fixed. For size `m` the multiplier in equations
(24.38)–(24.39) is `theta = 1 - sqrt(0.88 / (1 + 0.12 * (m - 1)))`.
Subtract `theta` times the commune mean from the outcome and **every**
regressor. The constant becomes `1 - theta`. Fit without an additional
intercept, using transformed RSS divided by `N - 7` for the residual variance.
This comparison ignores uncertainty about how the original correlation
was estimated. The program's [population-average model](household_gee.md)
estimates a working correlation of 0.08686 on the full sample.

| Correlation fixed at 0.12 | N | Communes | Log expenditure slope | SE | Absolute t |
| --- | ---: | ---: | ---: | ---: | ---: |
| All observed | 5,006 | 194 | 0.62305 | 0.04739 | 13.15 |
| Excluding the final commune | 4,977 | 193 | 0.62325 | 0.04753 | 13.11 |

Commune 194 has 29 observed outcomes. **22 communes** have that same count.
Leaving each out separately gives a range of 12.899 to 13.299 for the
absolute statistic, below the printed 14.14. Neither the full fit nor
removing the last commune reproduces the printed slope 0.620. Other
selection rules, correlation precision and the historical computation
are unresolved. Keep the full data for the companion inference.

## Independent checks

Use the same shell with R (tested with 4.6.2), `foreign`, `jsonlite` and `nlme`.

```sh
curl -fsSL "$base/mma24p1olscluster.txt" -o mma24p1olscluster.txt
Rscript "$h/check_household_models.R" models.jsonl
```

[The checker](check_household_models.R) pins the DTA and
[author log](https://cameron.econ.ucdavis.edu/mmabook/mma24p1olscluster.txt)
by SHA-256. It uses a dummy regression for FE, equal-weight commune means
for the RE variance component, direct triangular solves of exchangeable
covariance blocks for GLS and GEE, and an [independent likelihood and nlme
check](household_re_ml_reference.R) for ML. It checks every position,
all nine sets of coefficients, covariance matrices and test ratios,
the three diagnostics, the transformed coordinates and all 49 signed ratios
in the program log. The [ML audit](household_re_ml.md) documents separate
historical discrepancies in higher-precision standard errors.

Counts, IDs and missingness are exact. Raw logs allow 4e-16 times the larger
of one and the absolute value for decimal parsing. Allow 1e-15 for `theta`,
1e-12 for transformed coordinates and 1e-9 absolute for independent linear
solves and fitted values. Small F and LM tail probabilities use 1e-8
relative tolerance and the Hausman tail uses 1e-10 absolute. Printed ratios
allow half the final displayed digit. [CLI tests](../../tests/mma24_household_models.rs)
check unbalanced groups, missing observations, an inadmissible Hausman
comparison, export protection and both output formats.
