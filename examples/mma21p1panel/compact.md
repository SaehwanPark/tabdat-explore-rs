# Hours and wages across six panel designs

[Rebuild Table 21.2](compact.td) from 532 workers observed annually from
1979 through 1988. Each slope relates log hours to log wages. A 1% wage
difference across people is associated with about 0.067% more hours.
The corresponding within-person estimate is about 0.168%. Its default
SE of 0.019 assumes far more independent information than the person
sandwich SE of 0.085. The latter puts a two-sided test against zero near
5%. Stable worker differences, changes in hours and wages, and the
exogeneity assumption behind RE all matter for interpretation. A causal
labor supply elasticity would require further identification.

## Run from the repository root

Use a fresh working directory. The two modes exercise the same
[preparation](prepare.sh), [fits](compact_fits.td) and [resampling](bootstrap_matrices.md).
The [authors' data](https://cameron.econ.ucdavis.edu/mmabook/MOM.dat)
remain local to the run.

```sh
set -eu
repo=$PWD
p="$repo/examples/mma21p1panel"
work=$(mktemp -d)
src="$work/source"
mkdir "$src"
base=https://cameron.econ.ucdavis.edu/mmabook
curl -fsSL "$base/MOM.dat" -o "$src/MOM.dat"
printf '%s  %s\n' 2fe194d6113e5790a008adcac1ca168be5531924b40349a810a6683aef800d77 \
  "$src/MOM.dat" | shasum -a 256 -c -
cargo build --locked --release -p tabdat-explore-rs
bin="$repo/target/release/tabdat-explore-rs"
for mode in text json
do
  mkdir "$work/$mode"
  sh "$p/prepare.sh" "$src/MOM.dat" "$work/$mode/MOM.csv"
  (cd "$work/$mode" && "$bin" "--$mode" -f "$p/compact.td" > result)
done
tail -9 "$work/text/result"
cmp "$work/json/hours_panel.csv" "$work/text/hours_panel.csv"
```

Open `hours_panel.csv` for the full comparison including residual and
sandwich df, covariance label and replication counts. For just the fits
run `compact_fits.td` on a fresh prepared copy. Missing keys, duplicate
person-years and incomplete cohorts stop before the first export.
A failed refit stops the comparison. Previously exported component files
remain in place. Existing output files are protected.

## How to read the estimates

| Fit | Wage slope | Default SE | Person-robust SE | Person bootstrap SE | Regression rows |
| --- | ---: | ---: | ---: | ---: | ---: |
| Pooled | 0.08274 | 0.00913 | 0.02927 | 0.03000 | 5,320 |
| Between | 0.06684 | 0.01966 | 0.02432 | 0.02501 | 532 |
| Within | 0.16768 | 0.01887 | 0.08497 | 0.08519 | 5,320 |
| First differences | 0.10899 | 0.02134 | 0.08373 | 0.08255 | 4,788 |
| RE GLS | 0.11933 | 0.01363 | 0.05140 | 0.05137 | 5,320 |
| RE ML | 0.11955 | 0.01375 | 0.05155 | 0.05247 | 5,320 |

- `estimates table ..., into(model_terms)` preserves the live estimation
  data. The [coefficient tables](../../docs/reference/command-results.md#named-fit-reports-and-comparison)
  join by requested model position. The script checks that corresponding
  slopes agree. `observation_count` includes all retained person-years
  for Between and `ss_count` counts one pair of means per person.
- The default column uses the estimator's own covariance, including
  joint observed information for ML. The [manual regressions](manual_comparisons.md)
  give HC1 on the 532 means and person CR1 on the other two-column
  designs. Within uses deviations and both RE designs subtract theta times
  person means. This keeps theta fixed in the sandwich. For inference
  from joint ML scores use the [clustered ML report](clustered_reports.md).
- Within normalizes unit effects to mean zero and estimates residual
  variance with 4,787 df. Its unit SD describes the fitted effects. Both
  RE fits use their quasi-demeaned RSS and TSS for fit statistics, with
  RMSE based on 5,318 df. GLS takes residual SD from Within. ML uses the
  square root of quasi RSS divided by 5,320. For ten equal periods
  `sigma_u = sigma_e * sqrt(((1-theta)^(-2)-1)/10)`. Pooled sets
  the unit SD and theta to zero. Unused cells stay empty.
- All six bootstrap SEs use the same 500 samples of 532 people. Each copy
  has a distinct identity. Both RE designs re-estimate their components.
  The [draw convention and duplicate-label diagnostic](bootstrap_matrices.md)
  explain the use of seed 10001 and sample SD with denominator 499.

## Compare with the printed display

Of 72 numeric entries on p. 710, 63 match at printed precision. Six more
cells are inapplicable. Read the differences alongside the authors'
[estimator log](https://cameron.econ.ucdavis.edu/mmabook/mma21p1panfeandre.txt)
and [manual log](https://cameron.econ.ucdavis.edu/mmabook/mma21p2panmanual.txt).

| Entry | Computed | Printed | Evidence |
| --- | ---: | ---: | --- |
| Pooled robust SE | 0.0292711 | 0.030 | Estimator log line 326 agrees with CR1. |
| Between RSS | 16.65234 | 0.363 | Lines 894–895 distinguish RSS from explained SS of 0.36301. |
| Within residual SD | 0.2327834 | 0.232 | Line 480 rounds to 0.233. |
| Difference R² | 0.005423 | 0.008 | Line 932 and 1 − 417.94399 / 420.22270 agree. |
| RE ML intercept | 7.345479 | 7.346 | Line 774 rounds to 7.345. The GLS intercept rounds to 7.346. |

The other four differences are the bootstrap SEs for Between, Within, GLS
and ML. The historical matrices round to 0.019, 0.084, 0.056 and 0.058
respectively. All six historical matrices agree with the corresponding
printed cells. Their draws and handling of repeated labels are unknown.

## Independent checks

With the same shell variables, run the development references. They use
R with `nlme`, `plm` and `sandwich`, plus Python 3.11 or later. The
[full-sample calculation](compact_reference.R) uses QR, worker contrasts,
Swamy–Arora components, a profiled ML root and a separate `nlme` fit.
The [audit](check_compact.py) checks original file hashes, model and term
order, both sample sizes, covariance, df, blanks, detailed logs and each
of 3,000 paired refits. The six designs agree in text, JSON and CSV to
1.42×10⁻¹¹ absolute error. The 10⁻¹⁰ limit allows separate ML root solves
and summation order in sums of squares. Keys, counts and df are exact.

```sh
for file in mma21p1panfeandre.txt mma21p2panmanual.txt
do
  curl -fsSL "$base/$file" -o "$src/$file"
done
ref="$work/ref"
mkdir "$ref"
Rscript --vanilla "$p/compact_reference.R" "$src/MOM.dat" "$ref/full.csv"
Rscript --vanilla "$p/fe_level_bootstrap_reference.R" "$src/MOM.dat" \
  "$work/json/panel_fe_level_bootstrap_draws.csv" "$ref/fe"
Rscript --vanilla "$p/random_effects_gls_refit_bootstrap_reference.R" "$src/MOM.dat" "$ref/gls"
Rscript --vanilla "$p/random_effects_ml_bootstrap_reference.R" "$src/MOM.dat" "$ref/ml"
Rscript --vanilla "$p/bootstrap_matrices_reference.R" "$src/MOM.dat" "$ref"
python3 -B "$p/check_compact.py" "$src" "$work"
```
