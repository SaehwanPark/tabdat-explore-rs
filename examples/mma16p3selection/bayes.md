# Shrinkage and measurement units in the RAND spending equation

Does measuring age in decades change a forecast of log spending? For
ordinary least squares the two unit choices span the same design. In a
ridge model with one prior precision for all slopes, the unit choice
matters. The largest absolute change here is **0.003895 log points**.

This is an empirical Bayes extension to the [two-part analysis](twopart.md)
in Cameron and Trivedi (2005), §16.6, pp. 553–556. The authors fit OLS
in the positive-spending equation. Here we hold that sample and its
17 predictors fixed and estimate a Gaussian ridge model. The source
has no printed target for this additional estimator.

## Run

Save the authors' [randdata.dta](https://cameron.econ.ucdavis.edu/mmabook/randdata.dta)
in an empty directory. From the repository root, run the [script](bayes.td)
on the original DTA file.

```sh
cargo build --locked --release
root=$PWD
run=/path/to/rand
cd "$run"
"$root/target/release/tabdat-explore-rs" --json -f "$root/examples/mma16p3selection/bayes.td" > events
```

Use `--text` for a readable report in a second directory. The export
`bayes_predictions.csv` preserves year-two observations with recorded
education, in source order. All 5,574 rows have complete predictors.
The response `y` is the supplied `lnmeddol`, present for the 4,281 rows
with positive spending. The other 1,293 rows receive a projection and
a missing residual. These projections describe hypothetical log spending
conditional on spending being positive. They cannot give a probability of
any spending or an unconditional dollar mean.

## Compare the three fits

| Quantity | Years, default | Years, tight | Decades, tight |
| --- | ---: | ---: | ---: |
| Slope tolerance | 0.001 | 1e−10 | 1e−10 |
| Iterations | 8 | 22 | 22 |
| Noise precision | 0.512883 | 0.512883 | 0.512896 |
| Common slope precision | 22.401768 | 22.405536 | 22.111994 |
| Effective slope parameters | 15.707188 | 15.707016 | 15.710918 |
| Residual sum of squares | 8316.305546 | 8316.307587 | 8316.090869 |
| R² | 0.135693 | 0.135693 | 0.135716 |
| Age slope per year | 0.006776 | 0.006776 | 0.006693 |

The two tight fits differ only in the age unit. A decade coefficient is ten
times as large as its equivalent annual coefficient. Giving it the same
prior as other slopes implies stronger shrinkage on the annual scale.
With age in years, the conditional 95% credible interval is
[0.002530, 0.011022] per year. Dividing the decades interval by ten
gives [0.002467, 0.010919]. These are conditional associations in a
selected sample with a working independent Gaussian model. The intervals
omit uncertainty about selection, household dependence and estimation of
the common precisions.

## Model and stopping rule

Center X and y for an unpenalized plug-in intercept. With `noconstant`
use the raw design and a zero intercept. The noise precision is alpha
and each independent zero-mean normal slope prior has precision lambda.
Conditional on these precisions, the slope posterior is Gaussian with
covariance V = (alpha X'X + lambda I)⁻¹ and mean b = alpha V X'y.
The effective number of slopes is g = trace(alpha X'X V). At each step
use the two updates

```text
lambda = (g + 2e-6) / (b'b + 2e-6)
alpha  = (N - g + 2e-6) / (RSS + 2e-6)
```

Iteration starts at lambda 1 and the reciprocal of population response
variance plus machine epsilon for alpha. Stop when the sum of absolute
slope changes falls below `tol`. Recompute all estimates at the final
precisions. A fit that reaches `n_iter` first carries a warning and
`converged=false`. Iterations need not improve the marginal likelihood at
every step. See [BayesianRidge 1.8](https://scikit-learn.org/1.8/modules/generated/sklearn.linear_model.BayesianRidge.html).
The Rust implementation uses one-sided Jacobi rotations, a common numerical
scale and compensated sums. Collinearity is allowed. Extreme scale disparities
or a near-null direction unresolved by regularization can fail explicitly.
Use `help bayes` for the remaining numerical and sample limits.

## Verification

From the repository root, use R with `foreign` and Python 3.10+ to reproduce
the independent comparison. Neither is required by the installed estimator.

```sh
ref=$(mktemp -d)
Rscript examples/mma16p3selection/bayes_reference.R "$run/randdata.dta" "$ref"
python3 examples/mma16p3selection/check_bayes.py "$run" "$ref"
```

The [R reader](bayes_reference.R) checks the positive-spending indicator
against the observed log outcome and dollar amounts. The independent
[Cholesky calculation](../../crates/tabdat-stats/tests/fixtures/bayesian_ridge/reference.R)
uses original-basis cross products and the trace for g.
The [checker](check_bayes.py) verifies the input hash and 105,906 source
fields, all 1,098 fit values including 867 covariance entries, 16,722
fitted values, 12,843 residuals and exact missingness. Counts, order and
iteration numbers agree exactly. An absolute 1e−10 plus 1e−11 times
reference magnitude allows for decomposition and summation error. The
maximum absolute differences were 2.01e−11 for all fit fields, 1.42e−16
for covariance entries and 9.77e−15 for predictions and residuals.

[Six synthetic designs](../../crates/tabdat-stats/tests/bayesian_ridge.rs)
compare 260 quantities, including fits without an intercept, a one-step cap,
dependent columns and more columns than rows. Additional tests cover fixed
outcomes, numerical resolution, invalid samples, retention and prediction
failures. The independent calculations used R 4.6.2. A separate check
against scikit-learn 1.8.0 covered all six designs and the three RAND fits.
