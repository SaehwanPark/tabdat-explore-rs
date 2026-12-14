# Chapter 21 comparison of Gaussian GEE working correlations

[P4-REPORT](gls_inventory.md) compares working and entity-sandwich inference
for four marginal Gaussian identity-link fits on the same prepared MOM
data. All 5,320 person-years from 532 people in 1979–1988 enter each fit.
The design includes a population intercept and the numeric `lnwg` slope
for `lnhr`. Each fit uses the complete panel with unique person/year keys
and stores two immutable named reports.

| Working correlation | Wage slope | Working SE | Entity-sandwich SE |
| --- | ---: | ---: | ---: |
| Independent | 0.0827435453 | 0.0091234211 | 0.0292408739 |
| Exchangeable | 0.1195474024 | 0.0136506997 | 0.0514941272 |
| AR(1) | 0.0843776791 | 0.0123428062 | 0.0371414438 |
| Period-standardized unstructured | 0.0910990841 | 0.0134302714 | 0.0393844960 |

The tables use normal inference and preserve the explicit working and
uncorrected-sandwich covariance labels. Working SEs assume the chosen
covariance model. Sandwich SEs assume independent people and a correctly
specified marginal mean. All eight columns are marginal associations.
The tables leave likelihood, common R-squared and inferential degrees of
freedom unavailable. The first three historical comparison compositions
use the G/(G−1) multiplier, and the [period-standardized method](unstructured_gee.md)
uses different correlation moments from the historical unstructured fit.

The script checks the common cohort before estimating. It accepts at least
three complete people on the same ten-year grid and requires finite model
values and unique source rows numbered 1 through N. It exports means and
raw residuals from each fit alongside the source fields in active row
order. The last fitted model is period-standardized unstructured GEE, and
the named snapshots are available for later table comparisons. An existing
destination causes the export to fail with its contents intact. The fit,
prediction and report steps occur before the export.

Use the [P4 tables](gee_p4.md) for the two historical comparison layouts
with the adjusted person sandwich. See the [pooled-pivot comparison](pooled_pivot.md) to change the unstructured
moment convention and inspect the periods carrying score weight.

## Reproduce and verify

From the repository root, after `cargo build --locked`:

```sh
root="$PWD"
work=$(mktemp -d)
curl -fsSL https://cameron.econ.ucdavis.edu/mmabook/MOM.dat -o "$work/MOM.dat"
sh examples/mma21p1panel/prepare.sh "$work/MOM.dat" "$work/MOM.csv"
(cd "$work" && "$root/target/debug/tabdat-explore-rs" --json \
  -f "$root/examples/mma21p1panel/gee_comparison.td" > output.jsonl)
examples="$root/examples/mma21p1panel"
ref="$work/reference"
mkdir "$ref"
Rscript "$examples/native_independent_gee_reference.R" "$work/MOM.dat" "$ref/independent"
Rscript "$examples/gaussian_pa_reference.R" "$work/MOM.dat" "$ref/exchangeable" --dense-only
Rscript "$examples/ar1_gee_reference.R" "$work/MOM.dat" "$ref/ar1" --dense-only
Rscript "$examples/unstructured_gee_reference.R" "$work/MOM.dat" "$ref/unstructured"
python3 "$examples/check_gee_comparison.py" "$work" "$ref" "$work/MOM.dat"
```

Use `--text` in a fresh directory for the readable tables. The audit
checks all eight named reports, the original-source order and means and
residuals for all four fits. The [separate AR(1) bootstrap](ar1_gee_bootstrap.md)
supplies native-stream refit uncertainty. The source's missing unstructured
bootstrap result, its other historical bootstrap behavior and remaining
Chapter 21 illustrations are tracked in the [source inventory](gls_inventory.md).
