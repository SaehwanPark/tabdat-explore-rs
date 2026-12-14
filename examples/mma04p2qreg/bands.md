# Comparing slope uncertainty across expenditure quantiles

The [original Figure 4.1](figure_4_1.md) draws a pointwise interval
at each of 19 quantiles. To ask about all 19 slopes together, run
[bands.td](bands.td). This extension also compares household and
commune resampling on seven identical quantiles. The coefficient in
each regression is the slope of log total expenditure in the specified
conditional quantile of log medical spending.

## Run

Save [vietnam_ex1.dta](https://cameron.econ.ucdavis.edu/mmabook/vietnam_ex1.dta)
outside the checkout. This Chapter 24 file supplies commune identifiers.
Its expenditure columns agree exactly with the original Chapter 4 binary
data in [this comparison](sandwich.md). From the repository root

```sh
source_dir=/path/to/original/files
cargo build --locked --release --bin tabdat-explore-rs
bin="$PWD/target/release/tabdat-explore-rs"
ex="$PWD/examples/mma04p2qreg"
work=$(mktemp -d)
cp "$source_dir/vietnam_ex1.dta" "$work/"
(cd "$work" && "$bin" --json -f "$ex/bands.td" > events)
```

Open `iid.svg`, `matched.svg` and `cluster.svg` in the fresh working
directory. To draw the last graph alone after the script's projection,
run this command with a new filename.

```text
qregplot lnmed lntotal, coefficient(lntotal) quantiles(.05 .1 .25 .5 .75 .9 .95) seed(10101) reps(200) cluster(commune) simultaneous saving("communes.svg") noopen
```

## What changes with the family and sampling unit?

There are 5,006 complete households among 5,999 rows, with 194
communes of size 1–39. All fits include an intercept. Refit every
quantile on the same sample within each of 200 draws. With household
resampling each draw has 5,006 rows. Sampling 194 communes with
replacement gives 4,846–5,179 rows per draw.

| Sampling unit | Quantiles | Critical value | 95% limits at .10 | 95% limits at .50 |
|---|---:|---:|---:|---:|
| Household | 19 | 2.89881 | −0.07728 to 0.37968 | 0.49926 to 0.74292 |
| Household | 7 | 2.78725 | −0.06849 to 0.37089 | 0.50395 to 0.73824 |
| Commune | 7 | 2.75256 | −0.13226 to 0.43466 | 0.47586 to 0.76632 |

Compare the first two rows to isolate the choice of quantiles. The
second and third rows isolate the resampling unit. At .10 the estimated
slope stays at 0.15120. Resampling communes increases its SE from
0.07882 to 0.10298, so the interval widens despite the slightly smaller
critical value. The median slope is 0.62109. The OLS line at 0.57365
uses the same cases and serves as a visual reference. An equality test
against OLS would also need the covariance with that estimate.

## Calibration

The `simultaneous` option follows the symmetric bootstrap sup-t
construction in [Montiel Olea and Plagborg-Møller, supplement A.2,
Algorithm 3](https://joseluismontielolea.com/conf_band_supplement.pdf#page=11).
For one selected coefficient, denote its original estimate at quantile
j by `b[j]`. Let `s[j]` be its sample SD across B paired refits, using
divisor B−1. For each refit r compute

```text
m[r] = max over j of abs(b_refit[r,j] - b[j]) / s[j]
```

Use the empirical 95th percentile of the B maxima (R type 1). With
B=200 it is the 190th smallest. Each endpoint is `b[j] ± critical × s[j]`.
This targets approximate simultaneous coverage for that one slope at
the requested grid points. Lines between evaluated quantiles only guide
the eye. Additional slopes, profiles and the OLS reference lie outside
the family. The source program uses fixed 1.96 pointwise limits.
Either calibration can use IID or whole-cluster pairs.

Inference assumes regular quantile fits and independent sampling units,
with many groups for cluster resampling. This sensitivity analysis
provides no survey design correction, small-cluster guarantee or exact
finite-sample coverage. Larger B improves tail resolution, subject to
the work limits in `help qregplot`. For B below 20, the empirical 95th
percentile is the sample maximum. An unresolved SE prevents calibration.
Failed fits abort without retrying or publishing an incomplete SVG.

## Reproduce the checks

Use an [independent draw generator](../../crates/tabdat-stats/tests/fixtures/bootstrap/draws.py)
and [R 4.6.2 with quantreg 6.1 simplex](bands_reference.R).
Continue from the run above.

```sh
oracle=crates/tabdat-stats/tests/fixtures/bootstrap/draws.py
python3 -B "$oracle" --draws 10101 5006 200 "$work/rows.csv"
python3 -B "$oracle" --draws 10101 194 200 "$work/groups.csv"
Rscript "$ex/bands_reference.R" "$work/vietnam_ex1.dta" \
  "$work/rows.csv" "$work/groups.csv" "$work/ref"
python3 -B "$ex/check_bands.py" "$work/events" "$work/ref"
```

The [checker](check_bands.py) verifies the three graphs, all replicate
sizes, the endpoints, the selected critical values and the OLS references.
It allows absolute error 1e−10 for independent LP solutions and
bootstrap arithmetic and 1e−8 SVG units after mapping to screen space.
The empirical rank, input counts, sampling metadata and quantile order
must match exactly.

For a short [synthetic comparison](bands_cluster.td), the missing key
on row 103 leaves 101 usable rows for IID and 100 for cluster resampling.

```sh
sim=$(mktemp -d)
fc=crates/tabdat-stats/tests/fixtures/cluster-quantile-bootstrap
cp "$fc/inputs.csv" "$sim/"
(cd "$sim" && "$bin" --json -f "$ex/bands_cluster.td" > events)
python3 -B "$oracle" --draws 918273 101 80 "$sim/rows.csv"
Rscript "$ex/bands_reference.R" "$sim/inputs.csv" \
  "$sim/rows.csv" "$fc/cluster_draws.csv" "$sim/ref"
python3 -B "$ex/check_bands.py" "$sim/events" "$sim/ref"
```
