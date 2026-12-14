# Does the fitted spending equation travel to another RAND site?

Use the positive-spending design from MMA §16.6 (pp. 553–556) and the
[first part of the companion analysis](README.md). Hold out the highest
site number before tuning. Predict log medical spending conditional on
positive spending. This is a modern extension to the original example.

## Run the comparison

Use a fresh directory. From the repository root, run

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
    -f "$root/examples/mma16p3selection/cv.td" > events
  cat cv_evaluation.csv
)
```

[The script](cv.td) keeps the 5,574 second-year observations with
recorded education, verifies distinct person IDs and retains file order.
All 17 predictors are complete. Age is in years. See [the units
comparison](regularized.md) for the effect of changing that convention.

1. Mask site 6 in `train_y`. The estimation sample then contains 3,586
   positive spenders at sites 1–5. Keep the original log outcome in
   `actual` for later scoring. Zero spenders have no finite log outcome.
2. Use the same permutation of complete rows and fold sizes 718, 717,
   717, 717, 717 for each candidate. Use the training portion of each
   fold to estimate its intercept and slopes. Take the first minimum
   of the equally weighted fold mean squared errors (MSEs).
3. Refit each winner on all 3,586 training observations. `predict`, with
   its default `xb`, can project to rows with a missing outcome. Residuals
   require `train_y`, so all site 6 training residuals are missing.
4. Score the 695 positive spenders at site 6 once. The remaining 326
   site 6 residents have no log spending to score. Compare root mean
   squared error (RMSE) and mean absolute error (MAE) in log dollars.
   The constant baseline uses the training mean.

| Model | Alpha | L1 ratio | Mean validation MSE | Site 6 RMSE | Site 6 MAE |
| --- | ---: | ---: | ---: | ---: | ---: |
| Training mean | – | – | – | 1.574509 | 1.257962 |
| Lasso | 0.001 | – | 1.949457 | 1.437264 | 1.127082 |
| Ridge | 10 | – | 1.948305 | 1.436195 | 1.125476 |
| Elastic net | 0.01 | 0.1 | 1.948755 | 1.438251 | 1.126261 |

All three winners retain 17 nonzero slopes. Their test RMSEs differ by
less than 0.003 and improve on the training mean by about 0.14. Ridge
penalizes unscaled RSS, while Lasso and elastic net divide RSS by twice
the number of training observations. Their alpha values have different units.

The site comparison describes one geographical holdout. The tuning folds
shuffle people and may split families. There is no claim of independent
households, uncertainty in the ordering of methods, generalization to a
new population or accuracy in predicting zero spending. For dollar-scale
predictions that include participation see [the two-part fit](twopart.md).

## Audit the results

`events` records each selected grid index and the final model. The three
text reports in `artifacts/` show each candidate's five errors and mark
the selected row. `cv_predictions.csv` retains source positions, identifiers,
outcomes, predictors, projections and residuals. Keep these local files
with the original data.

Optional development checks use NumPy only for the
[PCG64](https://numpy.org/doc/stable/reference/random/bit_generators/pcg64.html)
permutation, R with `foreign` for independent data extraction and estimation,
and Python 3.10+ for comparison. In the same shell, run

```sh
(
  set -eu
  cd "$work"
  python3 -c 'import numpy as np; np.savetxt("order", np.random.default_rng(42).permutation(3586)+1, fmt="%d")'
  Rscript --vanilla "$root/examples/mma16p3selection/cv_reference.R" randdata.dta ref order
  python3 "$root/examples/mma16p3selection/verify_cv.py" . ref
)
```

[The reference](cv_reference.R) calls the
[independent R fold loop](../../crates/tabdat-stats/tests/fixtures/regularized_cv/reference.R).
It solves the split positive/negative constrained quadratic, verifies
stationarity on the active set and uses a direct linear solve for Ridge.
[The comparison](verify_cv.py) checks exact source values and missing
masks. The absolute tolerance is 2e−10 for scores, refit quantities and
projections to allow for propagation of the 1e−12 relative coordinate
optimality threshold. RSS sums thousands of squares and allows 2e−9.
On the original DTA the largest fold MSE difference was below 4.2e−13.
All 27,480 finite predictions and residuals agreed within 6.1e−12.

As a leakage check we added 100 to `actual` for the 695 finite site 6
outcomes only and reran the script. This changed the test errors. All
three model JSON results, report files, training residuals and projections
on every row were unchanged.

The Python executor at `16b45d9` with scikit-learn 1.8.0 chose the same
alphas and ratio. Its default solver tolerances gave a maximum coefficient
difference of 0.000043 from R. Tightening coordinate tolerance to 1e−13
and using the SVD Ridge solver matched all 360 R fold errors within 3.5e−14.
