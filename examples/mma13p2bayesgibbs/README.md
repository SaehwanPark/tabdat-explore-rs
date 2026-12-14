# Chapter 13 Bayesian seemingly unrelated regressions

The first companion case for Table 13.3 generates 1,000 paired observations
with one standard normal regressor per equation. Each equation has intercept
and slope 1. The observation errors have unit variances and correlation
−0.5. The fitted model gives the four coefficients an independent normal
prior with mean zero and variance `tau = 10`. The error precision has a
Wishart prior with 5 degrees of freedom and identity scale.
[Author SAS program](https://cameron.econ.ucdavis.edu/mmabook/mma13p2bayesgibbs.sas)

The sampler starts at identity precision. It draws the four coefficients
together from their conditional normal distribution and then draws the
precision using a Bartlett factor with `N + 5` degrees of freedom and
scale `(I + E'E)^-1`, where `E` is the current residual matrix. Separate
Xoshiro256++ streams start at seed 10101 and offsets 10000 to 60000 for
the other six roles. Data normals use the normal quantile. Gibbs
innovations use Box–Muller and Marsaglia–Tsang.

| Parameter | Posterior mean | Posterior SD |
| --- | ---: | ---: |
| Equation 1 intercept | 0.99507 | 0.03260 |
| Equation 1 slope | 0.98073 | 0.02639 |
| Equation 2 intercept | 1.03286 | 0.03199 |
| Equation 2 slope | 1.03134 | 0.02753 |
| `Sigma11` | 1.06361 | 0.04756 |
| `Sigma12` | −0.53899 | 0.03689 |
| `Sigma22` | 1.02112 | 0.04562 |

The [sensitivity comparison](sensitivity.md) runs all 12 combinations of
sample size, prior variance and retained count named by the source. Use
`mma13_bayesian_sur --sensitivity OUTPUT_DIRECTORY` for the two compact CSVs.

[Fit the paired system in the terminal](joint/README.md) with
`bayes: sureg`. Compare the slopes with `lincom`, check mixing across
four chains, then simulate paired future outcomes.

For a single-equation analysis on exactly these observations, see
[Gaussian posterior simulation in the CLI](separate.md).

For joint model-based normal inference on these pairs, use
[`sureg` and cross-equation contrasts](sureg/README.md).

## Run

```sh
cargo run --locked --release -p tabdat-stats --example mma13_bayesian_sur -- /path/to/fresh-report
```

The example writes the ordered generated observations, run settings,
50,000 draws after 5,000 burn-in sweeps, full and last-half summaries,
and autocorrelations for lags 0 through 19. The posterior standard
deviation and mean-to-SD ratio correspond to the two dispersion and
standardized columns of the author table. Autocorrelations use the full
retained mean and a common sum-of-squares denominator. The sampler accepts
`ROWS BURN RETAINED TAU SEED` as five optional positional overrides.
The statistical API also accepts complete, finite paired observations.

With Python and R available, place the author's `.sas`, `.lst` and `.log`
files in one directory and run the audit.

```sh
python3 examples/mma13p2bayesgibbs/verify_sur.py \
  target/release/examples/mma13_bayesian_sur /path/to/author-files /path/to/fresh-audit
```

The reference regenerates the observations and innovations and replays
the Gibbs chain in R. The audit compares all 350,000 posterior fields,
14 summary rows and 140 autocorrelations. The maximum absolute errors
are `7.11e-15`, `1.78e-13` and `2.03e-16`, respectively. It also checks
positive-definite covariance, replay, invalid-prior rejection and
occupied-output preservation.

The historical SAS listing uses different random numbers for both
generation and sampling. The author program also records a seed
difference between that listing and the printed table.
[Author SAS listing](https://cameron.econ.ucdavis.edu/mmabook/mma13p2bayesgibbs.lst)
