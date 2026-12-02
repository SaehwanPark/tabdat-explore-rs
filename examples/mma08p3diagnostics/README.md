# Chapter 8 Poisson model diagnostics

Table 8.3 in §8.7.3 compares two Poisson regressions on the same 100
observations. Both include an intercept. The linear model uses `x3` and
the quadratic model adds `x3^2`. The retained source also includes `x2`.

```sh
curl -fLO https://cameron.econ.ucdavis.edu/mmabook/mma08p3diagnostics.asc
cargo run --locked --release -p tabdat-stats --example mma08_poisson_diagnostics -- \
  mma08p3diagnostics.asc poisson-diagnostics
```

Give the example a fresh output directory. `source.csv` preserves original
row order. `fits.csv` contains the coefficient estimates, residual degrees
of freedom, five mean sums of squares and the intercept-only, fitted and
saturated log likelihoods. `residuals.csv` reports each fitted mean and
the raw, Pearson and signed deviance residuals. The two other CSVs contain
sample means, standard deviations, ranges and pairwise correlations.

The six fit measures use the following definitions.

| Column | Definition |
| --- | --- |
| `r2_residual` | One minus residual over total sum of squares |
| `r2_explained` | Explained over total sum of squares, centered at the observed mean |
| `r2_correlation` | Squared Pearson correlation of counts and fitted means |
| `r2_weighted` | One minus residual over total sum of squares, both weighted by the inverse fitted mean |
| `r2_deviance` | One minus fitted over intercept-only deviance |
| `r2_mcfadden` | One minus fitted over intercept-only log likelihood |

Ratios with zero denominators and correlations with zero variation are
blank. The historical `author_regression_se` takes the square root of the
**mean** residual sum of squares divided by residual degrees of freedom.
`residual_rmse_df` uses the **sum** in the numerator.

Download the three author files linked below into one folder to audit the
results with R and Python.

```sh
cargo build --locked --release -p tabdat-stats --example mma08_poisson_diagnostics
python3 examples/mma08p3diagnostics/verify_diagnostics.py \
  target/release/examples/mma08_poisson_diagnostics author-files diagnostics-audit
```

The audit checks all 100 source rows, both fits, all 200 fitted rows, the
residual summaries and correlations against independent calculations. The
largest absolute difference from R across numeric output was `1.25e-13`.
The quadratic model also matches the rounded historical log within
`2.94e-5`. The audit checks byte-identical replay, constant counts,
malformed input and preservation of an existing output directory.

[Author program](https://cameron.econ.ucdavis.edu/mmabook/mma08p3diagnostics.do) ·
[Original sample](https://cameron.econ.ucdavis.edu/mmabook/mma08p3diagnostics.asc) ·
[Historical log](https://cameron.econ.ucdavis.edu/mmabook/mma08p3diagnostics.txt)
