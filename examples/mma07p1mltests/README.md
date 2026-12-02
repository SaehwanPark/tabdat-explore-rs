# Chapter 7 Poisson likelihood-based tests

Section 7.4 and Table 7.1 compare four Poisson restrictions on 200 generated
observations. The full log mean is `intercept + b2*x2 + b3*x3 + b4*x4`.
The workflow fits the supplied original sample and keeps the same observations
for the full model and all restricted fits.

## Run

```sh
curl -fL https://cameron.econ.ucdavis.edu/mmabook/mma07p1mltests.asc -o mma07p1mltests.asc
cargo run --locked --release -p tabdat-stats --example mma07_poisson_likelihood_tests -- \
  mma07p1mltests.asc mma07-likelihood-results
```

The input is headerless text with one count and three numeric predictors per
row, in the order `y x2 x3 x4`. The example accepts 5–10,000 complete
rows with finite predictors and supported nonnegative whole counts.
The full and reduced designs must support identified fits. The ratio
calculation requires a numerically nonzero denominator in the full and
equality-restricted fits. Validation runs before the fresh output directory
is created.

| Case | Null hypothesis | Restricted predictors | Reference df |
| --- | --- | --- | ---: |
| A | `b3 = 0` | `x2, x4` | 1 |
| B | `b3 = b4 = 0` | `x2` | 2 |
| C | `b3 = b4` | `x2, x3 + x4` | 1 |
| D | `b3/b4 = 1` | Same fitted restriction as C on its admissible domain | 1 |

All models include an intercept. The native reports contain the following.

- `source.csv` preserves the sample order and assigns one-based source
  row identifiers.
- `fits.csv` contains the four fits in full, A, B, C order, mapped to the
  full parameterization. Excluded coefficients appear as zero and the
  equality coefficient appears twice. `covariance.csv` gives the full
  model-based covariance.
- `tests.csv` contains Wald, likelihood ratio, information score and
  auxiliary-regression score statistics with chi-square upper-tail
  probabilities. Case D uses the delta derivative of the coefficient
  ratio for its Wald statistic.
- `restricted_rows.csv` contains the fitted means and all four score
  components for every row in A, B and C. D reuses the restricted results
  from C.

The information score uses the sum of restricted row scores and the inverse
of the full information evaluated at the restricted fit. A QR decomposition of
the weighted design supplies that inverse. The auxiliary statistic is the
squared projection of a vector of ones onto the four row-score columns,
equivalently the uncentered regression R-squared multiplied by the sample
size. The Wald calculations use the unrestricted covariance. The likelihood
ratio is twice the change in log likelihood.

## Verify

Place the author `.asc`, `.do` and `.txt` files in one directory and
run the audit with Python and R available.

```sh
python3 examples/mma07p1mltests/verify_likelihood_tests.py \
  target/release/examples/mma07_poisson_likelihood_tests /path/to/author-files /path/to/fresh-audit
```

All 32 author statistics and probabilities agree at the displayed precision.
Against R, the largest absolute differences are `2.48e-12` for tests and
`1.38e-13` for restricted row diagnostics. The audit checks all 200 source
rows, all 600 restricted diagnostic rows, covariance and likelihood
identities, deterministic replay, and rejection of invalid or occupied paths.

[Author program](https://cameron.econ.ucdavis.edu/mmabook/mma07p1mltests.do) ·
[Original sample](https://cameron.econ.ucdavis.edu/mmabook/mma07p1mltests.asc) ·
[Historical log](https://cameron.econ.ucdavis.edu/mmabook/mma07p1mltests.txt)
