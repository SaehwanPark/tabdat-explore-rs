# Six panel bootstrap matrices on common samples

The [MMA §21.3 program](https://cameron.econ.ucdavis.edu/mmabook/mma21p1panfeandre.do)
resets seed 10001 for each fit. Lines 333–339 request the slope SE first,
then the intercept SE. The [paired workflow](bootstrap_matrices.td) uses
one set of draws for the six designs in [the comparison](comparisons.md).

| Matrix | Slope | TabDat SE | Intercept SE | Printed slope SE | Printed intercept SE |
| --- | --- | ---: | ---: | ---: | ---: |
| polsbootse | lnwg | 0.02999814 | 0.08208614 | 0.02983953 | 0.08056760 |
| bebootse | lnwg | 0.02500586 | 0.06800682 | 0.01923625 | 0.05191507 |
| febootse | lnwg | 0.08519411 | 0.22629883 | 0.08446309 | 0.22304703 |
| fdiffbootse | dlnwg | 0.08254691 | 0.00159324 | 0.08328443 | 0.00158427 |
| reglsbootse | lnwg | 0.05136517 | 0.13806309 | 0.05637633 | 0.14922264 |
| remlebootse | lnwg | 0.05247476 | 0.14095503 | 0.05825849 | 0.15408111 |

All six rows assume independent people, allowing dependence within a person.
For the original 532 balanced ten-year panels, each of 500 replications
samples 532 people with replacement. Repeated selections have distinct
copy IDs. The FE intercept uses observation-weighted zero effects. Both RE
fits re-estimate variance components. With one intercept and one regressor,
pooled and FD regressions can combine within-person cross-products with the
between-person cross-products of the means scaled by 10 and 9 respectively.
Between fits one record per copy. The resulting 3,000 fits yield sample
standard deviations with denominator 499.

In replication r, SplitMix64 initializes xoshiro256++ at 10001 + r − 1
with rejection sampling. This matches the existing
[FE](fe_level_bootstrap.md), [GLS](random_effects_gls_refit_bootstrap.md)
and [ML](random_effects_ml_bootstrap.md) refits. The three standalone OLS
bootstrap examples use a continuing stream. Their finite-B draws differ.
The [historical output](https://cameron.econ.ucdavis.edu/mmabook/mma21p1panfeandre.txt)
identifies neither the complete draw sequence nor how repeated IDs were
treated inside each refit.

## Run

Start with the pinned `MOM.dat` and `mma21p1panfeandre.txt` in `$src` as in
[the comparison](comparisons.md). Use a fresh directory for each execution.

```sh
p="$PWD/examples/mma21p1panel"
cargo build --locked -p tabdat-explore-rs
bin="$PWD/target/debug/tabdat-explore-rs"
work=$(mktemp -d)
for mode in text json
do
  mkdir "$work/$mode"
  sh "$p/prepare.sh" "$src/MOM.dat" "$work/$mode/MOM.csv"
  (cd "$work/$mode" && "$bin" "--$mode" -f "$p/bootstrap_matrices.td" > result)
done
tail -9 "$work/text/result"
```

The combined exports are `panel_bootstrap_refits.csv` (one row per fit)
and `panel_bootstrap_matrices.csv` (six rows). Keyed joins check the
replicate, copy, RNG step, original person and group count. Each component
requires 3–532 balanced people with finite, bounded inputs. A lost copy,
an unidentified slope or a failed component stops the script. Earlier
component exports remain in place. Existing output files are protected.

## Independent evidence

The optional checks use R 4.6.2, plm 2.6-7 and Python 3.11 or later.

```sh
ref="$work/ref"
mkdir "$ref"
Rscript "$p/fe_level_bootstrap_reference.R" "$src/MOM.dat" \
  "$work/json/panel_fe_level_bootstrap_draws.csv" "$ref/fe"
Rscript "$p/random_effects_gls_refit_bootstrap_reference.R" "$src/MOM.dat" "$ref/gls"
Rscript "$p/random_effects_ml_bootstrap_reference.R" "$src/MOM.dat" "$ref/ml"
Rscript "$p/bootstrap_matrices_reference.R" "$src/MOM.dat" "$ref"
python3 "$p/check_bootstrap_matrices.py" "$src" "$ref" "$work/json" "$work/text"
```

The [R reference](bootstrap_matrices_reference.R) uses raw person copies,
QR for pooled, Between, FD and normalized FE, plm and transformed QR for
GLS, and dense-QR marginal likelihood for ML. The [audit](check_bootstrap_matrices.py)
verifies all 266,000 ordered copy keys in each component against an independent
generator. All 6,000 coefficients differed by less than 2.5×10⁻¹⁴. An
absolute gate of 10⁻¹⁰ accommodates accumulation order and independent ML
optimization. All 12 SEs agree across the R checks, terminal, JSON and CSV.
The two runs produced 11 byte-identical CSVs. A separate interleaved
16-person case checks all SEs, and a constant-change control stops before
the two combined exports.

The historical matrices and the detailed SEs agree within their printed
rounding windows. Eleven of the 12 original point estimates agree directly.
The Between slope changes from 0.0668378461 to 0.0668378513 after rounding
inputs through binary32, matching the displayed 0.0668379.

### Why do the historical errors differ?

As a diagnostic, merge repeated copies into one longer group per original
label. This leaves 314–356 distinct labels in the same draws. Between now
fits one mean per surviving label. The GLS probe uses the harmonic group
length for the component correction and ML uses the unequal-length marginal
likelihood. The slope SEs change to 0.01882366, 0.05622114 and 0.05850190
for Between, GLS and ML. All six associated errors move closer to the printed
ones. This experiment changes the resampling design. It cannot establish
the original software's behavior or validate an exact RNG replay.
