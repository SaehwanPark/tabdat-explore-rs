# Chapter 8 Poisson conditional moment tests

Section 8.2.6 and Table 8.1 use 200 observations and a Poisson model for
the conditional mean `exp(intercept + slope*x2)`. The workflow uses the
original ASCII sample and retains the same rows in the model and tests.

## Run

```sh
curl -fL https://cameron.econ.ucdavis.edu/mmabook/mma08p1cmtests.asc -o mma08p1cmtests.asc
cargo run --locked --release -p tabdat-stats --example mma08_poisson_moment_tests -- \
  mma08p1cmtests.asc mma08-moment-results
```

Use a fresh output directory. The input is headerless `y x2` with
6–10,000 complete observations, supported nonnegative whole counts and
finite predictors. All auxiliary designs must have full column rank.
Input and fit validation run before output creation.

## Read the results

| Case | Moment conditions | Reference df |
| --- | --- | ---: |
| A | Residual multiplied by the square of the predictor | 1 |
| B | Squared residual minus fitted mean, with weights 1 and x2 | 2 |
| C | Squared residual minus outcome, with weights 1 and x2 | 2 |
| D | The C moment with weights 1, x2 and x2 squared | 3 |
| E | Indicators for counts 0, 1 and 2 minus their model probabilities | 3 |

The statistic is the squared projection of a vector of ones onto the
auxiliary design. This equals the sample size times the uncentered
R-squared. The main tests include the estimated Poisson scores for the
intercept and slope. The last table column comes from projections using
only the moment columns. B and C have the same main projection because
their moment columns differ by the two score columns.

`source.csv` keeps the input order. `fit.csv` records the Poisson
likelihood, coefficients and score sums. `moments.csv` contains each
estimated mean, two score components and the nine distinct moment
columns. `tests.csv` reports the five pairs of projections and their
chi-square upper-tail probabilities.

`cells.csv` gives the observed and expected counts and Pearson
contributions for 0, 1, 2 and at least 3. `pearson.csv` includes the
descriptive sum from valid cell counts and reconstructs the companion
program's historical arithmetic. In that calculation the final cell is
one minus the sum of the first three counts. It therefore has a negative
observed count on the source sample. Case E supplies the actual
score-adjusted grouped-count test.

## Verify

Place the companion `.asc`, `.do` and `.txt` files in one directory,
then run the audit with Python and R available.

```sh
python3 examples/mma08p1cmtests/verify_moments.py \
  target/release/examples/mma08_poisson_moment_tests /path/to/author-files /path/to/fresh-audit
```

R independently verifies all 200 source rows, five pairs of tests, and
the fitted moments and grouped counts. The largest absolute discrepancies
are `1.03e-14` across test statistics and probabilities and `1.85e-13`
across row diagnostics. The historical printed test statistics agree within
`3.36e-6` on the rounded ASCII input.

[Author program](https://cameron.econ.ucdavis.edu/mmabook/mma08p1cmtests.do) ·
[Original sample](https://cameron.econ.ucdavis.edu/mmabook/mma08p1cmtests.asc) ·
[Historical log](https://cameron.econ.ucdavis.edu/mmabook/mma08p1cmtests.txt)
