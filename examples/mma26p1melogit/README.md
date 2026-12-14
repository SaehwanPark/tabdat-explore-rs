# Chapter 26 measurement error in a logit model

For Table 26.2, see [measurement error in a power model](power.md).

The January 2007 companion program for Table 26.1 generates 1,000
observations in each of 1,000 replications. The latent predictor
`x*` is uniform on `(0,1)`, and `Pr(y=1 | x*) = logistic(1 + 2 x*)`.
The fitted model uses `x = x* + sqrt(r / 12) z`, with independent
standard normal `z` and noise-to-signal ratio `r`. The simulation uses
the true slope of 2 from the executed assignment in the revised program.
[Corrected author program](https://cameron.econ.ucdavis.edu/mmabook/mma26p1melogit.do)

Each replication uses the same latent predictors, responses and standard
normal draws at all six ratios. The native simulation uses Xoshiro256++,
seed 10101 and 52-bit open-interval uniforms. The author log reports the
same experiment with Stata's stream.
[Author log](https://cameron.econ.ucdavis.edu/mmabook/mma26p1melogit.txt)

| Noise-to-signal ratio | Mean intercept | Mean slope | Slope Monte Carlo SE |
| ---: | ---: | ---: | ---: |
| 0 | 1.00301 | 2.00707 | 0.01128 |
| 0.04 | 1.03964 | 1.92333 | 0.01102 |
| 0.25 | 1.19035 | 1.57819 | 0.00972 |
| 1 | 1.45850 | 0.96782 | 0.00736 |
| 4 | 1.71688 | 0.38179 | 0.00453 |
| 9 | 1.80139 | 0.19011 | 0.00318 |

At noise-to-signal ratio 1, the average fitted slope is 48.4% of the true
slope. The paired change relative to the noise-free fit is −1.03924 with
a Monte Carlo standard error of 0.00807. The paired standard error uses
the sample standard deviation of within-replication differences divided
by the square root of the replication count.

## Run

```sh
cargo run --locked --release -p tabdat-stats --example mma26_measurement_error -- /path/to/fresh-report
```

The example writes `replicates.csv` with each keyed logit fit and its sample
and event counts. `summary.csv` contains the mean coefficients, sample
standard deviations, Monte Carlo standard errors, slope relative to the
true slope, and paired slope changes. To choose a different experiment
size or seed, append `ROWS REPLICATIONS SEED`. The supported range is
3–10,000 rows and 2–1,000 replications, with at most 1,000,000 rows across
replications. The example estimates all fits before creating the report
directory. An existing directory preserves its contents.

`first_replicate.csv` records the row number, event and measured predictors
at all six noise ratios from the first replication. The [conditional
likelihood comparison](correction.md) uses this file to fit `eivlogit`
and compare predictions. Producing it consumes no additional random draws.

To replay the fits, download the companion `.do` and `.txt` into one
directory and run the verifier with Python 3 and R.

```sh
python3 examples/mma26p1melogit/verify_measurement_error.py \
  target/release/examples/mma26_measurement_error /path/to/author-files /path/to/fresh-audit
```

The default audit independently regenerates 1,000,000 source rows and checks
all 6,000 fits and six summaries against R. The largest absolute difference
in a fitted slope is `1.53e-11`. The largest difference across the twelve
historical author means is `0.00414`, for the slope at ratio 0.25.
The verifier also checks byte-identical replay, separation without output,
and preservation of an occupied directory.
[Author log](https://cameron.econ.ucdavis.edu/mmabook/mma26p1melogit.txt)
