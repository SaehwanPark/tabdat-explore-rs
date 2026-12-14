# dml

`dml linear y controls, treat(d) [folds(n) alpha(number) robust seed(n) noconstant]`

Estimate a partial-linear treatment coefficient by cross-fitting two Lasso
regressions. Use a binary treatment and at least one numeric control.
Only complete, finite rows enter. The sample must include both groups.

```
dml linear earnings age schooling, treat(treated) folds(5) alpha(0.01) seed(42) robust
estat dml
```

For each fold, fit separate squared-error Lasso models of the outcome and
treatment on the other folds. Subtract those predictions from the held-out
observations. The final regression pools the residuals without an intercept.
The reported `ATE` has an average treatment effect interpretation under a
constant additive effect, conditional exogeneity and overlap. With varying
effects the partial-linear slope can weight groups differently.

- The Lasso objective is half the mean squared error plus `alpha` times
  the sum of absolute slopes in the supplied units. The penalty defaults
  to 1. Changing units can change results. Both nuisance fits use an
  unpenalized intercept unless `noconstant` is requested.
- The default is five shuffled folds with seed 0. Use 2 to N folds and
  a seed from 0 through 4294967295. Keep complete-row order fixed when
  reproducing a split. Check sensitivity to the seed and penalty.
- Conventional and `robust` HC1 SEs use the pooled residual regression,
  N−1 degrees of freedom, Student t tests and 95% intervals. They assume
  independent rows and adequate nuisance fits. They do not measure
  variation across splits.
- `estat dml` shows held-out errors and treatment predictions. For
  compatibility the first three fit summaries clip values to [0,1].
  The residuals use raw predictions. Examine the raw range and single-arm
  training folds. The extreme-value warning cannot establish overlap.

Limits are 100,000 rows, 128 controls, 100 million complete rows × folds ×
controls squared, and 100 million accumulated sweeps × controls squared.
Failure to converge in 10,000 sweeps, or treatment residual RMSE below
0.00001, stops estimation. No row-level prediction command is provided.
