# Chapter 11 exponential regression bootstrap

Section 11.3 uses 50 complete, uncensored durations, two covariates and an
intercept. The companion program fits an exponential model for log expected
duration and resamples the original rows 999 times. The workflow reports
Table 11.1 summaries, the individual draws and the Figure 11.1 density.

## Run

```sh
curl -fL https://cameron.econ.ucdavis.edu/mmabook/mma11p1boot.asc -o mma11p1boot.asc
cargo run --locked --release -p tabdat-stats --example mma11_exponential_bootstrap -- \
  mma11p1boot.asc mma11-bootstrap-results
```

The input is headerless text with three numeric fields per row, in the order
`duration x z`. Durations must be strictly positive and all fields finite.
The optional final argument sets the number of bootstrap replications. The
limits are 4–1,000 rows, 2–2,000 replications and 500,000 sampled rows in total.
A fresh output directory is required. A failed baseline fit or replicate
stops the run before it creates the output directory.

To generate the density and SVG, run the following from the results directory.

```sh
tabdat-explore-rs --text -f /path/to/examples/mma11p1boot/density.td
```

The script evaluates the variance-one Epanechnikov kernel on 50 equally spaced
points covering the z pivots, with a standard normal overlay. It uses
`0.9 * min(sd, IQR / 1.349) * B^(-1/5)` for bandwidth, with the sample SD
alone when the interquartile range is zero. Quartiles for this scale use
linear (type-7) interpolation. Open `figure_11_1.svg` or inspect the values
and bandwidth in `density.csv`.

## Read the reports

- `source.csv` preserves input order and assigns one-based source row keys.
- `baseline.csv` contains x, z and intercept estimates with model-based
  standard errors from the observed information. `run.csv` records the
  sample size, options and likelihoods. The rate-model fit uses one event
  and the duration as its exposure. Negating its coefficients recovers the
  expected-time parameterization. Subtracting the sum of log durations from
  the exposure-model likelihood gives the duration log-likelihood.
- `draws.csv` lists the source row chosen at every draw position.
  `replicates.csv` contains the two slopes and standard errors at each
  refit. Its pivots are the differences from the corresponding baseline
  coefficients divided by the replicate-specific standard errors.
- `table.csv` summarizes the z coefficient and pivot distributions with
  sample standard deviations and empirical type-2 quantiles.
  `intervals.csv` reports the z bias, standard error, Wald statistic,
  observed pivot, absolute-pivot cutoff and three two-sided intervals.
  For the distribution of the bootstrap pivot, the inverted bootstrap-t
  endpoints subtract the upper and lower critical values, respectively,
  times the baseline standard error. The `author_plus_` fields preserve
  the companion program's plus-sign calculation.

Seed 20001 initializes the native Xoshiro256++ row resampling stream. Stata
uses its historical stream. On the original ASCII sample the native
baseline z coefficient is `4.66338432` with standard error `1.74071181`.
The 999 native draws give a bootstrap standard error of `1.93772387` and
a bootstrap-t interval of `[1.33123861, 8.58765977]`. The historical Stata
log records a bootstrap standard error of `1.9390864`.

## Verify

Place the companion `.asc`, `.do` and `.txt` files in one directory.
The audit compares the row draws and fits with independently generated
indices and Base R.

```sh
python3 examples/mma11p1boot/verify_bootstrap.py \
  target/release/examples/mma11_exponential_bootstrap /path/to/author-files /path/to/fresh-audit
```

The maximum absolute differences from the R replay are `9.66e-11` across
replicate statistics, `8.16e-11` across the distribution summaries, and
`2.70e-12` across the reported inference values. The density comparison
checks 200 values with a maximum difference of `4.34e-11`, and the SVG has
100 audited line vertices. The native density CSV and SVG match byte for
byte in text and JSON modes.

[Author program](https://cameron.econ.ucdavis.edu/mmabook/mma11p1boot.do) ·
[Original sample](https://cameron.econ.ucdavis.edu/mmabook/mma11p1boot.asc) ·
[Historical log](https://cameron.econ.ucdavis.edu/mmabook/mma11p1boot.txt)
