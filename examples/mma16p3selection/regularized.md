# Fixed penalties and units in the RAND spending equation

Which variables survive a Lasso penalty if we express age in decades?
Compare four specifications on the positive-spending design in MMA §16.6
(pp. 553–556). This extends the first part of `mma16p3selection.do` with
a prediction exercise. For joint selection estimation and the original
table targets, see [the chapter workflow](README.md).

## Run

Use the [original DTA](https://cameron.econ.ucdavis.edu/mmabook/randdata.dta)
from the authors. From the repository root, run in a fresh directory.

```sh
root=$PWD
work=$(mktemp -d)
cargo build --release --locked --bin tabdat-explore-rs
(
  set -eu
  cd "$work"
  curl -fsSLO https://cameron.econ.ucdavis.edu/mmabook/randdata.dta
  printf '%s  randdata.dta\n' \
    8364cf9e53e32c794bcf0313a1590adcedf4e0526ba792884c7978cde169a628 | shasum -a 256 -c -
  "$root/target/release/tabdat-explore-rs" --json \
    -f "$root/examples/mma16p3selection/regularized.td" > events
)
```

[The script](regularized.td) uses year two and recorded education.
It preserves all 5,574 source positions and the same 17 complete predictors
as the [empirical Bayes comparison](bayes.md). The response is supplied
`lnmeddol`, observed on 4,281 positive spenders. Each regression uses
those same rows and an unpenalized intercept. Only the unit of age changes
between runs. Keep the supplied units for all other columns.

The choices below are fixed for illustration. For each model let b contain
only the slopes. The common loss is RSS/(2N) plus a sum of two penalties.
`lasso` uses 0.02 times the sum of absolute slopes. `ridge` with
`alpha(85.62)` uses 0.02 times half the sum of squared slopes, since
85.62 / 4,281 = 0.02. With `alpha(0.02) l1_ratio(0.5)`, `elasticnet`
assigns weight 0.01 to each penalty. `postlasso` uses the first screen
and refits unpenalized OLS with HC1 covariance on those predictors.

## Results

| Model | Age unit | Slopes above 1e−12 | Age slope per year | In-sample R² |
| --- | --- | ---: | ---: | ---: |
| Lasso | Years | 10 | 0.013580 | 0.120507 |
| Lasso | Decades | 11 | 0.011625 | 0.121420 |
| Ridge | Years | 17 | 0.007708 | 0.134499 |
| Ridge | Decades | 17 | 0.007562 | 0.134521 |
| Elastic net | Years | 16 | 0.010732 | 0.128110 |
| Elastic net | Decades | 16 | 0.009709 | 0.128478 |
| Selected OLS | Years | 10 | 0.007147 | 0.128246 |
| Selected OLS | Decades | 11 | 0.006815 | 0.128422 |

For the decade models divide the age coefficient by ten to compare
effects per year. The counts use absolute values. Education (`educdec`)
enters the Lasso screen only in the decade design. A decade coefficient
must be ten times larger to express the same annual effect, so it faces
a larger penalty. The consequences can extend to correlated predictors.

The first selected OLS refit has 4,270 residual degrees of freedom and
an HC1 age SE of 0.002272 per year. The decade refit has 4,269 residual
degrees of freedom and an annualized SE of 0.002300. Both use the usual
N/(N−K) multiplier and two-sided Student t tests with N−K degrees of
freedom. The calculations treat the selected columns as fixed. They
ignore the uncertainty introduced by screening on these same outcomes.

`regularized_predictions.csv` includes 5,574 projected log amounts per
fit. Residuals are missing for all 1,293 people without positive spending.
Their projections describe log amounts conditional on spending. They
cannot answer who spends or what the unconditional mean dollar amount is.
In-sample R² cannot establish out-of-sample performance or a causal effect.

## Independent verification

From the original shell, use R with `foreign` and Python 3.10 or newer
for development checks. Production uses neither.

```sh
Rscript examples/mma16p3selection/regularized_reference.R \
  "$work/randdata.dta" "$work/reference"
python3 -B examples/mma16p3selection/check_regularized.py \
  "$work" "$work/reference"
```

The [reference](regularized_reference.R) reads the original DTA and uses
[a split quadratic program](../../crates/tabdat-stats/tests/fixtures/regularized/reference.R).
Positive and negative parts of each slope are optimized under nonnegativity
constraints. A fresh direct solve on the resulting support checks both
signs and all stationarity conditions. Ridge uses a direct matrix solve.
`lm.fit` and a separately assembled HC1 sandwich check the refits.

The [audit](check_regularized.py) checks 110,187 nonmissing input fields,
571 fit values including 265 covariance entries, 44,592 projections and
34,248 residuals. Missing masks, source positions, predictor order and
selected names must match. The absolute tolerances are 1e-13 for input
conversion, 2e-10 for fit values, 2e-9 for aggregated RSS and 1e-9 for
projections and residuals. They allow for solver stopping, different
sums and scaling in the original covariates. P-values additionally
require 1e-9 relative agreement even in the tails.

The original Python application at `16b45d9` uses the
[Lasso](https://scikit-learn.org/stable/modules/generated/sklearn.linear_model.Lasso.html),
[Ridge](https://scikit-learn.org/stable/modules/generated/sklearn.linear_model.Ridge.html)
and [elastic-net](https://scikit-learn.org/stable/modules/generated/sklearn.linear_model.ElasticNet.html)
objectives. Under scikit-learn 1.8.0 its default coordinate stopping rule
gave differences up to 0.000163 in RAND coefficients against the R optimum.
The two selected sets were identical. Independent fits with `tol=1e-13`
reduced the largest penalized coefficient difference to below 1.8e-13.
The native solver checks coordinate optimality directly and fails if
it cannot certify convergence. See the [result fields](../../docs/reference/command-results.md#fixed-penalty-linear-models).
