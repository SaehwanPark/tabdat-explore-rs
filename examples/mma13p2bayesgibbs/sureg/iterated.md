# Iterating a system of regressions

Add `isure` to [the paired and car examples](README.md) to update
the error covariance along with the coefficients. This matches the
[iterated SUR approach](https://www.stata.com/manuals/rsureg.pdf)
under the convergence and reporting choices below. The ordinary
`sureg` default still performs a single feasible GLS step.

```text
use auto.dta
sureg (price foreign mpg displacement) (weight foreign length), isure corr
lincom price__foreign + 5 * price__mpg
test price__foreign weight__foreign
predict mean_price, xb interval equation(price)
predict weight_error, residuals equation(weight)
```

## What changes when the weights update?

| Comparison | One step | Iterated | Iterated SE | Iterated p |
| --- | ---: | ---: | ---: | ---: |
| First minus second slope in the [1,000 pairs](iter_paired.td) | −0.050661 | −0.050662 | 0.038113 | 0.18376 |
| Fitted price difference for the [74 cars](iter_auto.td) | 2,533.45 | 2,415.85 | 760.56 | 0.00149 |

In the Chapter 13 example, the first design of Table 13.3 supplies
paired observations. Here the two slopes are statistically consistent
with equality. This comparison uses normal inference from the joint
coefficient covariance. See the [separate Bayesian comparison](../joint/README.md)
for posterior inference.

For cars at equal displacement the comparison changes domestic to
foreign and adds five miles per gallon. The iterated 95% limits are
$925.18 to $3,906.51. This is a conditional association. The joint test
of the two foreign coefficients gives χ²(2) = 32.3903. The initial OLS
error correlation is 0.328464, giving the same independence test
(χ²(1) = 7.98374) in both fits. The final iterated correlation is 0.391894.

## Estimation and failure rules

Use independent observations, exogenous system regressors and a common
positive definite error covariance. The sample is the intersection of
complete finite rows. Starting with separate OLS fits, update the joint
coefficients by whitening each row using the current error covariance,
then set Σ to E′E/N for the new structural residuals. Use the full
inverse GLS information for model-based uncertainty in the coefficients.
At the final covariance a separate QR solve checks stationarity and
produces the triangular factor for inference.

With m equations, the concentrated Gaussian log likelihood is
−N/2 times [m(1 + log(2π)) + log|Σ|]. A material decrease fails the fit.
Convergence to a stationary solution gives no global maximum guarantee.

| Sample | Updates | Initial log likelihood | Final log likelihood |
| --- | ---: | ---: | ---: |
| Pairs | 4 | −2722.369118 | −2722.331104 |
| Cars | 19 | −1180.608962 | −1179.755557 |

Convergence requires **both** of the following to be at most 10⁻¹³.

- The largest absolute proposed coefficient change divided by one plus
  the absolute current coefficient, after scaling each predictor by its
  largest absolute value and each outcome by its current residual RMS.
- The largest relative change in an equation residual RMS or absolute
  change in a pairwise correlation at the last covariance update.

The final checking solve is excluded from the update count. Stop with
an error at 100 updates without convergence, or before exceeding 500
million complete rows × equations × squared coefficient count × GLS
solves. [These seven rows](../../../crates/tabdat-stats/tests/fixtures/sureg/slow.csv)
fit once with `sureg (y x) (w z)` but fail with `isure`. A failed fit
clears stale estimates and leaves the table intact.

## Reproduce

Use the [one-step preparation](README.md#reproduce) from the repository
root through the download of `auto.dta`. In that same fresh directory,
with `bin` and `example` still set, run

```sh
"$bin" --json -f "$example/iter_paired.td" > iter_paired.json
"$bin" --json -f "$example/iter_auto.td" > iter_auto.json
Rscript "$example/iterated_replay.R"
python3 "$example/check.py" --iterated
```

The independent [R reference](reference.R) starts with `lm`, updates
standardized coefficients from block scores and the information matrix,
then uses the residual determinant and the inverted information at
convergence. The two files are read with R 4.6.2 and `readstata13`.
[The checker](check.py) verifies common rows, names and equations, both
error matrices, the profile, all 65 coefficient covariance entries,
tests, contrasts and 10,740 prediction fields including residuals.
A second reconstruction forms Σ directly from those exported residuals.

Across 10,945 numerical checks the largest error scaled by one plus the
absolute reference was below 1.1×10⁻¹¹. The comparison uses the existing
3×10⁻¹¹ scaled bound for differing solves and cancellation in small
residuals, plus 10⁻⁸ relative for probabilities. Stata's printed
[one-step car values](README.md#car-prices-and-weight) apply to the
default fit. The iterated numerical comparisons use R.
