# Labor supply and instrument choice

[Table 22.2](../../docs/reference/mma-illustrations.md) compares five wage
elasticities in Cameron and Trivedi (2005), §22.3, p. 755. Run
[hours.td](hours.td) to see how inference changes when nine instruments
are allowed to vary by year.

## Run from the repository root

```sh
set -eu
root=$PWD
p="$root/examples/mma22p1panel"
cargo build --locked --release -p tabdat-explore-rs
bin="$root/target/release/tabdat-explore-rs"
work=$(mktemp -d)
q="$work/source"
base=https://cameron.econ.ucdavis.edu/mmabook
mkdir "$q" "$work/text" "$work/json" "$work/ref"
curl -fsSL "$base/MOMprecise.dat" -o "$q/MOMprecise.dat"
python3 "$p/prepare.py" "$q/MOMprecise.dat" "$work/text/MOMprecise.csv"
cp "$work/text/MOMprecise.csv" "$work/json/"
(cd "$work/text" && "$bin" --text -f "$p/hours.td" > hours.txt)
(cd "$work/json" && "$bin" --json -f "$p/hours.td" > hours.jsonl)
cmp "$work/text/hours.csv" "$work/json/hours.csv"
cat "$work/text/hours.csv"
```

[prepare.py](prepare.py) checks the source hash, keys and width. Only
conversion and independent checks use Python or R. The native script starts
with [stacked_2sls.td](stacked_2sls.td), retaining the ordered design and
its 2SLS predictions in `stacked_iv_design.csv`. Both exports refuse to
overwrite files. Earlier successful commands persist on a later failure.
Incomplete panels, duplicate keys, nonfinite values and deficient rank
stop the workflow.

## Read the five rows

All columns use the same 4,256 first differences from 532 workers in
1981–1988. The levels cover 1979–1988. Use the precise Chapter 22 data.
Chapter 21's shorter decimal series changes the design. Difference log
hours, log wages, children, age, age squared and disability within worker.
In particular, difference the squared level of age. Fit without an intercept.
The [program](https://cameron.econ.ucdavis.edu/mmabook/mma22p1pangmm.do)
instruments **all five** regressors. Lag the four other levels by one and
two years, and log wage by two years. Interacting those nine instruments
with the eight year indicators gives 72 columns.

| Method | Instruments | Wage slope | Panel SE | HC1 | Classical | RMSE | Updated objective (df) | Updated p |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| OLS | 5 | 0.111511 | 0.096093 | 0.079167 | 0.023057 | 0.294771 | — | — |
| 2SLS | 9 | 0.209109 | 0.374170 | 0.423312 | 0.388633 | 0.295637 | — | — |
| Two-step GMM | 9 | 0.546796 | 0.327624 | — | — | 0.307199 | 5.450387 (4) | 0.244125 |
| 2SLS | 72 | 0.542827 | 0.208522 | 0.226074 | 0.169135 | 0.307163 | — | — |
| Two-step GMM | 72 | 0.329998 | 0.109651 | — | — | 0.297915 | 69.506243 (67) | 0.393073 |

For OLS the five regressors serve as their own instruments. The OLS
association implies about 0.11% more hours for a 1% wage increase at fixed
controls. The classical SE is less than a quarter of the person-clustered
SE. The 2SLS estimate rises with year-specific instruments, while the
two-step estimate falls. These shifts warrant checking instrument relevance
and the maintained moment assumptions. A small first-stage p-value does
not ensure strong identification, and a large overidentification p-value
does not prove instruments valid.

Structural RMSE uses N−K = 4,251 throughout. OLS and 2SLS report t
inference with this denominator for classical and HC1 covariance and
G−1 = 531 for the person-clustered sandwich. The CR1 variance multiplier
is (532/531)(4255/4251). The separate `panelgmm` pilot in the
[log](https://cameron.econ.ucdavis.edu/mmabook/mma22p1pangmm.txt) omits
this correction. Each GMM fit uses uncentered person scores and no
small-sample multiplier.

## Compare two weight conventions

The [base](gmm.md) and [stacked](stacked_gmm.md) GMM fits minimize the
objective using a weight computed from 2SLS residuals. The book's program
then uses the **final residuals** for the inverse-information SE and
overidentification objective in the table above. The last three columns of
`hours.csv` keep the fixed-weight sandwich SE, minimized Hansen J and
p-value alongside those results.

| Instruments | Fixed SE | Hansen J | p |
| ---: | ---: | ---: | ---: |
| 9 | 0.329758 | 5.326491 | 0.255407 |
| 72 | 0.115748 | 67.549157 | 0.458226 |

Use `estat gmmcompare, into(paired)` immediately after either fit to save
one row per coefficient. The current model and active data survive.
`estat overid` still tests the minimized objective. Both reported objective
probabilities refer to asymptotic chi-square with L−K df.

## Independent checks

Continue in the same shell. [check_hours.py](check_hours.py) checks all
three source hashes, the common design, exact sample, nine regression
reports, both GMM weight conventions, the text and JSON tables and
byte-identical CSVs. [hours_hc1.R](hours_hc1.R) obtains the two additional
HC1 matrices using fitted regressors and structural residuals.

```sh
for name in mma22p1pangmm.do mma22p1pangmm.txt
do
  curl -fsSL "$base/$name" -o "$q/$name"
done
(cd "$work/ref"
  Rscript --vanilla "$p/reference.R" "$q/MOMprecise.dat" base
  Rscript --vanilla "$p/stacked_reference.R" base/design.csv stacked
  Rscript --vanilla "$p/ols_reference.R" base/design.csv ols
  Rscript --vanilla "$p/gmm_reference.R" base/design.csv gmm9
  Rscript --vanilla "$p/stacked_gmm_reference.R" stacked/design.csv gmm72
  Rscript --vanilla "$p/hours_hc1.R" .)
python3 -B "$p/check_hours.py" "$q" "$work"
```

All 325 covariance entries and all five rows agree with R 4.6.2.
The absolute plus relative tolerance is 10⁻¹⁰ for linear and base GMM
calculations and 10⁻⁹ for stacked GMM. The largest linear difference was
1.36×10⁻¹¹. The stacked fixed J differed by 2.34×10⁻⁸ from the R normal
equations. The pilot moment correlation condition number exceeds 65 million.
The independent decimal calculation below puts the native J within
1.62×10⁻¹¹ of the high-precision solution.

Of the **37 printed numbers, 35 agree at display precision**, along with
all 13 blanks. OLS RMSE rounds to 0.295 in the log and here, while the
printed cell reads 0.283. The nine-instrument updated SE is 0.32762396 in
the log and 0.32762393 here. Both round to 0.328. The printed cell reads
0.327. The checker also compares all 20 coefficients and 20 SEs in the
program's four custom matrices at three decimals, removing the CR1
multiplier for the two pilot checks.

## Numerical check of the separate relevance regressions

These five auxiliary equations on p. 756 **include an intercept**. They
jointly test the 72 slopes for one differenced regressor at a time.
Run their existing R and native-covariance checks, then reconstruct the
equations and GMM moments directly from the eight-decimal input.

```sh
(cd "$work/json"
 "$bin" --json -f "$p/stacked_first_stage.td" > wage.jsonl
 "$bin" --json -f "$p/stacked_other_stages.td" > other.jsonl)
Rscript --vanilla "$p/stacked_stage_reference.R" "$work/ref/stacked/design.csv" "$work/ref/wage"
Rscript --vanilla "$p/stacked_other_reference.R" "$work/ref/stacked/design.csv" "$work/ref/other"
python3 -B "$p/check_stacked_stage.py" "$q/MOMprecise.dat" "$work/json/wage.jsonl" "$work/json/stacked_stage_design.csv" "$work/ref/wage"
python3 -B "$p/check_stacked_other.py" "$q/MOMprecise.dat" "$work/json/other.jsonl" "$work/json/stacked_other_stages.csv" "$work/ref/other"
python3 -B "$p/stacked_precision.py" "$q/MOMprecise.dat" "$work/json"
```

[stacked_precision.py](stacked_precision.py) uses 60-digit decimal solves.
For the relevance regressions it centers the instruments, forms the
clustered score cross-product M and computes the quadratic form in Z′y
using M⁻¹, divided by 72 and the CR1 multiplier. This cancels the bread
matrices and avoids inverting an estimated coefficient covariance.
The decimal GMM solve checks both full covariance matrices and all slopes
within 10⁻¹⁰, and both objectives within 10⁻⁹. These absolute bounds cover
rounding in the native scaled factorizations and moment accumulation.

The standardized restriction covariance can have tiny differences between
opposite entries after the sandwich multiplication. Taking just one triangle
gave 1.90008440 for wages. The joint Wald calculation now averages both
entries within √ε of each other in correlation units and rejects larger
asymmetry. Positive-pivot checks remain in force. The native F is
1.90009427357, the direct decimal F is 1.90009428311 and independent R QR
gives 1.90009428526. All five tests pass the [existing bounds](README.md#remaining-year-stacked-first-stage-diagnostics).
The historical log gives 1.9000813 for wages. Its precise source and the
other four historical F differences remain unresolved.
