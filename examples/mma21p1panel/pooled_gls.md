# Hours and wages under four working correlations

[Run the comparison](pooled_gls.td) for MMA Table 21.7, p. 725.
How much does the conclusion about log wages depend on the assumed
correlation of a worker's hours across years? All four slopes are
positive. With adjusted person sandwiches, only the last two-sided
95% interval includes zero. None of these associations isolates a causal
effect of wages on hours.

| Gaussian working correlation | Slope | Working SE | Adjusted SE | Adjusted p | Bootstrap SE |
| --- | ---: | ---: | ---: | ---: | ---: |
| Independent | 0.08274 | 0.00912 | 0.02927 | 0.00470 | 0.02881 |
| Exchangeable | 0.11955 | 0.01365 | 0.05154 | 0.02037 | 0.05161 |
| AR(1) | 0.08438 | 0.01234 | 0.03718 | 0.02323 | 0.03743 |
| Unstructured, pooled pivots | 0.09100 | 0.01377 | 0.05013 | 0.06950 | — |

## Run from the repository root

The [author sample](https://cameron.econ.ucdavis.edu/mmabook/MOM.dat)
has 532 workers and 5,320 complete annual records. The two modes use
fresh directories. Open `pooled_gls.csv` for the comparison including
intercepts. The [first report](gee_p4.md) also saves predictions and
residuals in source order. The [paired bootstrap](gee_bootstrap_matrices.md)
saves 1,500 point refits and three SE matrices. The final diagnostic
has its own terminal and JSON results.

```sh
set -eu
root=$PWD
p="$root/examples/mma21p1panel"
work=$(mktemp -d)
q="$work/source"
mkdir "$q"
base=https://cameron.econ.ucdavis.edu/mmabook
curl -fsSL "$base/MOM.dat" -o "$q/MOM.dat"
printf '%s  %s\n' 2fe194d6113e5790a008adcac1ca168be5531924b40349a810a6683aef800d77 \
  "$q/MOM.dat" | shasum -a 256 -c -
cargo build --locked --release -p tabdat-explore-rs
bin="$root/target/release/tabdat-explore-rs"
for mode in text json
do
  mkdir "$work/$mode"
  sh "$p/prepare.sh" "$q/MOM.dat" "$work/$mode/MOM.csv"
  (cd "$work/$mode" && "$bin" "--$mode" -f "$p/pooled_gls.td" > result)
done
tail -7 "$work/text/result"
cmp "$work/text/pooled_gls.csv" "$work/json/pooled_gls.csv"
```

The first three bootstrap columns each use 500 whole-person samples.
Repeated persons enter as distinct copies. The fourth is empty. The
[author program](https://cameron.econ.ucdavis.edu/mmabook/mma21p4pangls.do)
comments out that bootstrap and the [log](https://cameron.econ.ucdavis.edu/mmabook/mma21p4pangls.txt)
ends with an undefined matrix. The program header calls this Table 21.6.
The executed block and the printed four-column comparison on p. 725
identify Table 21.7.

Fifteen of 19 printed numbers match the native calculation at three
decimals. The logged exchangeable intercept of 7.345479 rounds to 7.345,
while the printed value is 7.346. The three historical bootstrap SEs
round to 0.032, 0.060 and 0.050. The log reports 72, 72 and 500 usable
draws, respectively. The original draw sequence and failure mechanisms
remain unknown. A common numeric seed cannot establish historical parity.

## Why the fourth SE stays empty

The [pooled-pivot sensitivity fit](pooled_pivot.md) estimates period-pair
residual moments using a shared residual scale and unit diagonal. It
selects a positive definite block for the coefficient equation. This
choice reproduces the logged fit at display precision. The historic
solver is unknown. The [period-standardized default](unstructured_gee.md)
keeps all ten years on this sample and gives different uncertainty.

All years contribute to the pooled candidate matrix, scale and predictions.
The original coefficient score uses 4,788 observations, giving 1983 zero
weight. Both analytic covariance estimates condition on that selection.
The adjusted sandwich scales the unit-score covariance by 532/531.
The two-sided p-values use normal inference.

To inspect selection on the same draws, use the sorted source data.

```text
use MOM.csv
sort id year
bootstrap lnhr lnwg, model(gaussian_pooled_pivot_gee) diagnose cluster(id) time(year) seed(10001) reps(500)
```

The fixed stream gives 431 converged point fits and 69 iteration-limit
failures. No failed sample is redrawn. Only 155 successful refits use
the same score periods as the original. Another 176 use all ten periods.
The remaining 100 omit a different set. For example, 1983 contributes to
272 of the 431 converged scores. This variation makes the selected
equation part of the result. Averaging over successful refits alone would
also condition on convergence. The diagnostic reports selection counts
and statuses without resampling inference, even if all attempts succeed.
It cannot explain the omitted historical matrix.

## Verify the fits and the diagnostic

Keep the shell variables above. Development checks require R, Python and
the pinned [source files](gls_inventory.md). The [dense reference](pooled_stability_reference.R)
uses QR, independent principal-system solves and full precision matrices
with zero rows and columns outside each selected block. The
[checker](check_pooled_gls.py) also audits the working and adjusted
covariances, source rows, predictions and each ordinary resampling fit
using the [underlying references](gee_bootstrap_matrices.md).

```sh
for name in mma21p4pangls.do mma21p4pangls.txt
do
  curl -fsSL "$base/$name" -o "$q/$name"
done
Rscript --vanilla "$p/gee_p4_reference.R" "$q/MOM.dat" "$work/points"
python3 -B "$root/crates/tabdat-stats/tests/fixtures/bootstrap/draws.py" --draws 10001 532 500 "$work/indices.csv"
Rscript --vanilla "$p/pooled_bootstrap_reference.R" "$q/MOM.dat" "$work/ind"
Rscript --vanilla "$p/ar1_gee_bootstrap_reference.R" "$q/MOM.dat" "$work/exch" "$work/indices.csv" --exchangeable
Rscript --vanilla "$p/ar1_gee_bootstrap_reference.R" "$q/MOM.dat" "$work/ar1" "$work/indices.csv"
Rscript --vanilla "$p/pooled_stability_reference.R" "$q/MOM.dat" "$work/indices.csv" "$work/stability.csv"
python3 -B "$p/check_pooled_gls.py" "$q" "$work"
```

R 4.6.2 matched all draw indices, iteration counts, selected periods and
failure positions. Maximum absolute error was 1.10×10⁻¹² across successful
points, scales and final score checks, and 1.22×10⁻¹² for the 1,500 ordinary
refits. The 10⁻¹⁰ limit allows different matrix factorizations and summation
orders. All four exported files matched byte for byte across modes.
Incomplete grids or a failed original fit stop the diagnostic. Earlier
exports remain protected.
