# Vietnam household quantiles from the original Stata file

Reproduce the estimates and both figures in MMA §4.6.4 from the
[author program](https://cameron.econ.ucdavis.edu/mmabook/mma04p2qreg.do)
and [Stata 8 log](https://cameron.econ.ucdavis.edu/mmabook/mma04p2qreg.txt).
The [Stata dataset](https://cameron.econ.ucdavis.edu/mmabook/qreg0902.dta)
preserves more digits than the [ASCII workflow](README.md).

## Run

Download the three files above to a directory outside the checkout. Only
`qreg0902.dta` is needed for the native analysis. Use fresh directories
because the scripts export household-level data. From the repository root

```sh
source_dir=/path/to/original/files
cargo build --release --locked --bin tabdat-explore-rs
cmd="$PWD/target/release/tabdat-explore-rs"
example="$PWD/examples/mma04p2qreg"
work=$(mktemp -d)
mkdir "$work/refits" "$work/bands"
cp "$source_dir/qreg0902.dta" "$work/refits/"
(cd "$work/refits" && "$cmd" --json -f "$example/original_dta.td" > events)
cp "$work/refits/qreg_source.csv" "$work/bands/qreg.csv"
(cd "$work/bands" && "$cmd" --json -f "$example/figure_4_1.td" > events)
```

[The first script](original_dta.td) numbers all 5,999 records from one
before selection and widens the nine stored columns to double for export.
Keep the 5,006 records with observed log expenditures, including both valid
zero log medical expenditures. All 993 exclusions are missing `lhhex12m`.
The script fits two OLS models, three individual quantile regressions
and one joint pairs bootstrap. After the bootstrap, it checks that the
retained 90th-percentile fit still gives the same predictions.

Open `refits/quantile_lines.svg` for Figure 4.2 and
`bands/quantile_slope_bands.svg` for Figure 4.1. The second script reads
the full-precision export with all 5,999 records. The same complete cases
are used, in the same order. Each script fits 19 quantiles on 200 independent
household resamples. Use the optimized binary for these runs.

## Reading the slopes

| Conditional statistic | Log total expenditure slope | Standard error |
|---|---:|---:|
| Mean, classical | 0.5736545 | 0.0324817 |
| Mean, HC1 | 0.5736545 | 0.0321665 |
| 10th percentile | 0.1512009 | 0.0480366 |
| Median | 0.6210917 | 0.0386059 |
| 90th percentile | 0.8003569 | 0.0487092 |

The association with total expenditure is steeper in the upper part
of the conditional distribution of medical spending. The individual
quantile SEs assume a common error density and use Hall–Sheather residual
spacing. Figure 4.1 shows pointwise intervals using 1.96 times the joint
bootstrap SE. Neither analysis adjusts for survey design or supports
a causal interpretation.

### Using the paired table

`coefdraws(refits)` stores 200 × 19 × 2 = 7,600 estimates before any
percentile sorting. The active table stays in place until `use refits`.
`qreg_refits.csv` preserves one-based replication order and zero-based
covariance index, including the intercept first within each quantile.
`qreg_contrasts.csv` includes the two slopes and their within-replication
difference. Its standard deviation (divisor 199) estimates the uncertainty
of the difference. Using marginal SEs alone would omit the covariance.

The 75th-percentile slope minus the 25th is 0.74168977 − 0.40346315 =
0.33822662 on the original data. Its paired bootstrap SE is 0.04603324.
For just this contrast, after loading `qreg_predictions.csv` in a fresh
working directory with that file, run

```text
use qreg_predictions.csv
bootstrap lnmed lntotal, quantiles(.25 .75) contrast(lntotal) seed(10101) reps(200) coefdraws(paired_slopes)
```

For the [retained model and joint slope tests](joint.md), use `sqreg`
on all 19 quantiles and follow with `test q25__lntotal = q75__lntotal`.

The direct bootstrap contrast uses a normal reference. The squared estimate-to-SE
ratio is 53.98493. The published F(1, 5004) is 55.14. TabDat uses the
documented xoshiro256++ stream and the same 5,006 row draws at all
quantiles in a replication. A common seed alone cannot recover the
historical resamples.

## Independent verification

```sh
python3 -B "$example/check_original_dta.py" "$source_dir" "$work/refits" "$work/bands"
```

The [checker](check_original_dta.py) pins the DTA, program and log.
It uses the [independent index generator](../../crates/tabdat-stats/tests/fixtures/bootstrap/draws.py),
[R joint fit](joint_bootstrap_reference.R) and
[individual quantile fits](quantiles_reference.R). The replay used R 4.6.2
with `foreign` and `quantreg` 6.1. Native execution requires neither R
nor Python. The checks cover all original cells and positions, OLS and HC1
covariance, 66 individual-fit quantities, 15,018 predictions, 7,600
refitted coefficients, 200 paired differences, 1,672 joint summaries
including all 1,444 covariance entries, and the SVG geometry of both figures.

The largest absolute refit difference between the polished LP and
`quantreg` simplex estimates was below 7.4e-14. The numerical checks
allow 1e-10 absolute plus 1e-12 relative to cover the independent solves
and summation of losses. Normal p-values use 2e-10 relative with zero
absolute tolerance. Each historical comparison uses half a unit of the
last displayed place.

A total of 102 published numbers agree, including all six individual
quantile coefficients and 35 of 38 joint coefficients. Three differences
remain outside the last printed place.

| Joint term | Native and R | Stata 8 |
|---|---:|---:|
| 0.75 intercept | 0.429888765 | 0.4298887 |
| 0.85 intercept | 0.364995810 | 0.3649957 |
| 0.85 slope | 0.800901547 | 0.8009016 |

All six individual quantile SEs and 38 bootstrap SEs differ from the
historical log. The comparison records these gaps separately from the
independent numerical validation. Matching the stored input resolves the
individual point estimates. It does not establish the historical standard
error calculation, random stream or exact historical bands.
