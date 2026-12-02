# Chapter 8 comparison of overlapping Poisson models

Table 8.2 compares a Poisson model with intercept and `x2` to a model
with intercept, `x3` and `x3sq`. Both fits use the original 100 rows.
The fit uses the squared predictor as supplied in the ASCII file.

## Run

```sh
curl -fL https://cameron.econ.ucdavis.edu/mmabook/mma08p2nonnested.asc -o mma08p2nonnested.asc
cargo run --locked --release -p tabdat-stats --example mma08_poisson_vuong -- \
  mma08p2nonnested.asc mma08-comparison
```

Use a fresh output directory. The input is headerless `y x2 x3 x2sq x3sq`.
It accepts 6–10,000 complete rows with supported whole counts and finite
predictors. The joint design of the intercept, `x2`, `x3` and `x3sq` must
have full column rank. The optional final argument sets the simulation
count between 2 and 100,000. The default is 10,000 with seed 10101.

## Read the comparison

- `source.csv` records the original order and values. `models.csv` gives
  the fitted coefficients, likelihood, parameter counts, AIC, BIC and CAIC.
  The criteria use penalties `2q`, `log(N)q` and `(1+log(N))q`.
- `ratios.csv` includes each mean, the signed log likelihood difference
  (f minus g), and both sets of score components. The first-stage
  statistic is `N * omega_squared`, using variance with denominator N.
- `weights.csv` records the ordered signed eigenvalues and their squares
  for Vuong's variance test. The score covariance combines both model
  scores and the model-based information inverses. The signed product
  is evaluated through its symmetric equivalent, including zero
  eigenvalues for coincident fits. The companion Stata program
  uses the unsquared spectrum of the unsigned product. Its weights
  appear in their own ascending order.
- `draws.csv` records both weighted sums of five squared standard normal
  values from the same Xoshiro256++ draws. `tests.csv` gives the number
  of draws at least as extreme as the observed statistic, the empirical
  tail fractions and type-2 95th percentiles for the two weighting rules.
  The second-stage normal statistic and two-sided probability are
  published when the observed statistic exceeds the Vuong critical value.

On the source sample the log likelihood difference is `-7.34026917`, the
first-stage statistic is `69.13913641`, and zero of the 10,000 native
simulated statistics are at least as large. The normal statistic is
`-0.88277497` with p-value `0.37735787`. The source's historical
simulation uses Stata's random stream.
[Vuong (1989), Theorem 4.3](https://authors.library.caltech.edu/records/0gmss-rn517)

## Verify

Place the companion `.asc`, `.do` and `.txt` files in one directory.
With Python and R available, run the audit from the repository root.

```sh
python3 examples/mma08p2nonnested/verify_comparison.py \
  target/release/examples/mma08_poisson_vuong /path/to/author-files /path/to/fresh-audit
```

The independent R calculation reproduces the five signed and unsigned
eigenvalues to within `4.20e-13` and both sets of 10,000 simulated sums
to within `1.38e-11`. The audit also checks the common sample, per-row
scores and log likelihood differences, and the second-stage gate on a
fixture with coincident fits.

[Author program](https://cameron.econ.ucdavis.edu/mmabook/mma08p2nonnested.do) ·
[Original sample](https://cameron.econ.ucdavis.edu/mmabook/mma08p2nonnested.asc) ·
[Historical log](https://cameron.econ.ucdavis.edu/mmabook/mma08p2nonnested.txt)
