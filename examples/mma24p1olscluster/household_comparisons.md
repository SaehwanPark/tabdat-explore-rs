# Seven household comparisons for MMA Table 24.4

[Run the combined script](household_comparisons.td) to compare log health
expenditure in the Vietnamese household sample. It reproduces the two
compact reporting blocks of the [companion program](https://cameron.econ.ucdavis.edu/mmabook/mma24p1olscluster.do)
at lines 135–140, then places the seven named columns side by side.
The [OLS workflow](README.md) and [four panel reports](household_mixed_report.md)
document the model-specific assumptions and diagnostics.
[Compare the printed table](household_models.md) using the original DTA,
including a separate calculation at a fixed correlation of 0.12.

Of 5,999 households, 993 lack the outcome. All seven fits use the same
5,006 households in 194 communes and the same six numeric predictors.
The row index orders households within communes. It has no calendar
interpretation. Each column records the selected covariance at fit time.

| Program column | TabDat name | Inference | LNHHEXP estimate | SE | Statistic |
| --- | --- | --- | ---: | ---: | ---: |
| olsiid | household_iid | Classical t(4999) | 0.6702 | 0.0419 | 16.01 |
| olshet | household_hc1 | HC1 t(4999) | 0.6702 | 0.0425 | 15.76 |
| olsclust | household_cluster | Commune CR1 t(193) | 0.6702 | 0.0529 | 12.68 |
| pa | pa | Exchangeable GEE working z | 0.6281 | 0.0466 | 13.48 |
| fe | fe | Classical within t(4806) | 0.6037 | 0.0520 | 11.61 |
| refgls | refgls | Equal-group Between feasible GLS z | 0.6269 | 0.0468 | 13.39 |
| remle | remle | Gaussian marginal ML, joint information z | 0.6276 | 0.0467 | 13.44 |

These are precise-DTA results. Commune clustering changes the OLS standard
error while keeping its slope fixed. FE compares households within the
same commune. RE combines within and between information and requires
exogenous commune effects. These are associations under different assumptions.

## Fit statistics

The OLS R² is 0.089621. The FE within R² is 0.051984, using deviations
from the sample commune means. Its residual standard error is 1.452647
with 5,006 − 194 − 6 = 4,806 degrees of freedom. The comparison keeps
these two definitions of R² on separate rows. Other columns have neither.

The ML estimates of the commune and residual standard deviations are
0.455472 and 1.452303. For a positive variance `v`, the standard error
of its square root is `SE(v) / (2 sqrt(v))`. TabDat obtains the same
quantity from the joint log-variance covariance, including both log scale
coordinates for balanced panels. The two descriptive SD / SE ratios are
13.81 and 98.07. Use the original ML unit-variance likelihood-ratio test
for a zero unit variance. At that boundary the unit SD is zero and the
comparison leaves its uncertainty and ratio unavailable.

The [stored statistics](../../docs/reference/command-results.md#named-fit-reports-and-comparison)
are separate from coefficient rows. Reports need no active data or refit.
The combined script exports pooled predictions before loading the second
cohort and population ML predictions before the last comparison. Existing
reports and files are protected against replacement. Earlier successful
commands persist if the script later stops.

## Reproduce

Obtain the [household files](README.md#source-and-preparation) and
[log](https://cameron.econ.ucdavis.edu/mmabook/mma24p1olscluster.txt).
Run from the repository root with a new work directory for each input.
The optional development audit uses Python 3.10+ and R with `foreign`,
`geeM` 0.10.1, `Matrix` and `nlme`.

```sh
cargo build --locked --bin tabdat-explore-rs
bin="$PWD/target/debug/tabdat-explore-rs"
p="$PWD/examples/mma24p1olscluster"
src=/absolute/path/to/originals
work=$(mktemp -d)
raw="$src/vietnam_ex1.dta"
Rscript "$p/dta_reference.R" "$raw" "$work/source.csv" --precise
for format in json text; do
  mkdir "$work/$format"
  cp "$work/source.csv" "$work/$format/vietnam.csv"
  (cd "$work/$format" && "$bin" "--$format" -f "$p/household_comparisons.td" > "result.$format") || exit 1
done
python3 -B "$p/check_household_comparisons.py" "$work" "$raw" "$src/mma24p1olscluster.txt" --dta
```

For ASCII use `raw="$src/vietnam_ex1.asc"`, prepare with
`python3 "$p/prepare.py" "$raw" "$work/source.csv"`, and omit `--dta`.

## What agrees

On both sources the [audit](check_household_comparisons.py) checks 240 OLS
fields, eight post-estimation quantities, 327 mixed-model fields, four
within measures, six ML SD measures, all source and prediction rows, and
the final table against both earlier snapshots. The new measures use an
absolute 1e−9 bound against independent R references, allowing numerical
roundoff in the QR, profile and covariance calculations. Text checks use
the rendered six-decimal precision. Both exports matched across modes.

On the precise DTA, all 48 OLS and 65 mixed-model numerical cells agree
to half the last printed place. The check also preserves 71 empty data
cells and five equation headings. The ML response equation and the two
SD equations occupy different sections in the log. The terminal groups
coefficients by name and labels the SDs separately.

**Detailed ML uncertainty remains unresolved.** Five coefficient SEs and
two component-SD SEs differ beyond their finer printed precision. The
[separate ML audit](household_re_ml.md) retains those seven discrepancies.
Agreement of the compact ratios does not resolve them.
