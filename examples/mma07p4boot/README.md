# Chapter 7 probit pairs bootstrap

Section 7.8 uses 40 observations and 999 independent-row bootstrap
replications. The fitted probit has an intercept and one slope. Each
model-based slope standard error uses the inverse observed information.

## Run

```sh
curl -fL https://cameron.econ.ucdavis.edu/mmabook/mma07p4boot.asc -o mma07p4boot.asc
cargo run --locked --release -p tabdat-stats --example mma07_probit_bootstrap -- \
  mma07p4boot.asc mma07-probit-bootstrap
```

The input is headerless text with a binary outcome and a finite predictor
per row, in the order `y x`. An optional final argument sets the number of
bootstrap replications. The workflow accepts 5–500 observations and
2–5,000 replications, with at most 500,000 rows across the refits. Use a
fresh output directory. The baseline, all draws and each delete-one fit
must succeed, and the interval calculations must be numerically defined.
An estimation or interval failure stops before output creation.

## Read the results

- `source.csv` preserves the input values and order. `run.csv` records
  the sample size, replication count and Xoshiro256++ seed 10105.
- `baseline.csv` reports the intercept, slope and model-based slope standard
  error. `draws.csv` lists all one-based sampled row keys in draw order.
  `replicates.csv` contains each fit and the studentized slope difference.
  `jackknife.csv` gives the same fit quantities for each omitted row.
- `intervals.csv` gives the bootstrap mean, sample standard deviation,
  bias, bias-correction quantile and jackknife acceleration for the intercept,
  slope and slope standard error. The normal interval uses a Student
  critical value with `replications - 1` degrees of freedom. Percentile,
  bias-corrected and BCa endpoints use empirical type-2 quantiles. Bias
  correction uses the fraction of draws strictly below the baseline
  estimate. BCa uses the signed third moment of the centered delete-one
  estimates, scaled by six times the second moment to the power 3/2.
- `bootstrap_t.csv` reports two tests of slope 1. The first uses the
  bootstrap standard deviation in the Wald statistic and a 0.975
  standard-normal critical value. The second compares the baseline
  model-based statistic with the 0.025 and 0.975 bootstrap pivot quantiles.
  The inverted interval subtracts the upper and lower pivot quantiles,
  respectively, times the baseline model-based standard error.

The native baseline slope is `0.81688303` and its model-based SE is
`0.29428925`. The bootstrap SE on the native stream is `0.87157903`.
The finite 954th replicate has a slope of `25.60309066`. It accounts
for 80.1% of the sum of squared deviations used for the slope bootstrap
variance. The independent R likelihood gives the same fit for this
replicate. Neither native slope test rejects at 5%.

The author log used the historical Stata stream. It reports the bootstrap
SE `0.37638029` and the corrected percentile-t critical values about
`-1.89` and `1.80`. The companion program also corrects the printed
sample size and number of replications.
[Historical log](https://cameron.econ.ucdavis.edu/mmabook/mma07p4boot.txt)

## Verify

Place the author `.asc`, `.do` and `.txt` files in one directory and
run the audit with Python and R available.

```sh
python3 examples/mma07p4boot/verify_bootstrap.py \
  target/release/examples/mma07_probit_bootstrap /path/to/author-files /path/to/fresh-audit
```

The independent R audit checks all 999 pairs fits, all 40 delete-one fits,
confidence intervals and decisions. The largest absolute differences are
`7.80e-11` for bootstrap statistics, `1.70e-11` for delete-one fits,
and `9.24e-12` for interval calculations.

[Author program](https://cameron.econ.ucdavis.edu/mmabook/mma07p4boot.do) ·
[Original sample](https://cameron.econ.ucdavis.edu/mmabook/mma07p4boot.asc) ·
[Historical log](https://cameron.econ.ucdavis.edu/mmabook/mma07p4boot.txt)
