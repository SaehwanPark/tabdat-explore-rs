# Arellano–Bond difference GMM

Chapter 22.5 covers dynamic models with unit effects. Use the original
unbalanced EmplUK employment panel to validate the difference-GMM design.
The worked specification regresses the change in log employment on its
lagged change and the current change in log wages. The five available
outcome lags from two through six are collapsed across equation years.
Log wage is treated as strictly exogenous in this test specification.

```sh
cargo build --locked --bin tabdat-explore-rs
python3 examples/arellano-bond/verify.py \
  target/debug/tabdat-explore-rs empluk-audit
```

The audit needs R with `plm`. It exports all 1,031 original level rows
from the package, runs four native models, and compares all 751 retained
equations from 140 firms. To run a model directly in the audit directory,
use the generated `empluk.csv`.

```text
use empluk.csv
xtabond y wage, id(firm) time(year) maxlag(6) collapse twostep robust
estat abond
estat overid
predict fitted_change, xb
predict difference_residual, residuals
```

Time is an exact integer period. An equation uses consecutive observed
levels for every difference and requires at least one eligible finite
lagged level. Older instruments use the actual lag distance. A gap never
becomes a one-period change. Missing or nonfinite model values affect
only the equations that need them. The sample retains source-row keys.
Panel keys must be present and unique in the full active table.

Use `lags(n)` to select a different number of outcome lags and
`instlag(n)` to start the instrument range after the last model lag.
Leaving `maxlag(n)` omitted includes all eligible older levels. With
the default uncollapsed design, an outcome instrument belongs to a
specific equation period and lag. With `collapse`, the lag column is
shared across periods. Both designs add one differenced instrument per
strictly exogenous covariate. The estimator permits up to 128 instrument
columns and requires full-rank moment and coefficient matrices.
The [covariate timing example](covariate_timing.md) uses the
`predetermined` and `endogenous` declarations.
The [period-effects example](period_effects.md) adds `timeeffects`.
The [system GMM example](system_gmm.md) adds the Blundell–Bond level block.

The initial weight is the inverse of the sum of the unit `Z'HZ` matrices,
where `H` is 2 on the diagonal and −1 between adjacent retained differenced
equations. The default covariance uses the level-error scale estimated
by the sum of the unit residual `e'H⁻¹e` terms divided by equations minus
parameters. One-step `robust` uses the unit-moment sandwich. The second
step weights by the inverse of the first-step unit moment covariance.
With `twostep robust`, the reported covariance includes the finite-sample
Windmeijer correction. Coefficient inference uses normal tails.
`estat overid` repeats the fitted model's Sargan or Hansen test where
available. The instrument assumptions are part of the model design.

Predicting `xb` reconstructs fitted changes using the current panel keys
and predictors. Residuals also require both current outcome levels.
Unavailable differences produce missing values. The fit report includes
the transformed equation, instruments, fitted change and residual for
each retained estimation row.

[Arellano and Bond (1991)](https://doi.org/10.2307/2297968) ·
[plm reference manual](https://cran.r-project.org/web/packages/plm/refman/plm.html#pgmm)

## Residual serial correlation

`estat abond` reports the fitted-stage residual tests at exact lags one
and two. The variance accounts for estimation using the fitted stage's
GMM influence matrix and chosen coefficient covariance. Missing periods
reduce the eligible pair count. A statistic and p-value are unavailable
when there are no eligible pairs or the variance is undefined.

The EmplUK audit checks all eight statistics against `plm::mtest` in
version 2.6.7 with the corresponding covariance. The retained sample has
611 first-order and 471 second-order pairs. In the two-step Windmeijer
fit, AR(1) has z = −3.36455 and p = 0.000767. AR(2) has z = −2.06418 and
p = 0.0390. Differencing serially independent level errors can itself
generate first-order correlation. The second-order rejection calls the
lagged-level moment conditions into question for this specification.
