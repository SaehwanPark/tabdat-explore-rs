# Comparing two regression equations

A system fit can exploit correlation between the two errors when the equations
have different predictors. It also gives the covariance between estimates from
different equations. Use that covariance when comparing their slopes.

[Compare one step and iteration](iterated.md) on the same samples using
`sureg ..., isure corr`. The extra option updates the error covariance
and reports the Gaussian profile log likelihood.

## Paired observations from Chapter 13

[Table 13.3's first design](../README.md) generates 1,000 pairs with true
slopes of one and error correlation −0.5. [Run the paired script](paired.td)
on the very same generated observations as the [Gibbs sampler](../README.md).
This is a frequentist comparison on the design from the
[companion program](https://cameron.econ.ucdavis.edu/mmabook/mma13p2bayesgibbs.sas).

```text
use observations.csv
sureg (y1 x1) (y2 x2), corr
lincom y1__x1 - y2__x2
test y1__x1 y2__x2
predict res1, residuals
predict res2, residuals equation(y2)
drop y1 y2
predict fit1, xb interval
predict fit2, xb interval equation(y2)
```

| Quantity | Estimate | Standard error |
| --- | ---: | ---: |
| First slope | 0.98091 | 0.02640 |
| Second slope | 1.03157 | 0.02746 |
| First minus second | −0.05066 | 0.03811 |

The slope difference has a 95% confidence interval of [−0.12536, 0.02404]
and a two-sided p-value of 0.18380. These observations are consistent with
equal slopes. The joint test addresses a different question. It strongly
rejects the hypothesis that **both slopes are zero** (χ²(2) = 2794.69).

The preliminary OLS residual correlation is −0.51817. The Breusch–Pagan
test rejects independence (χ²(1) = 268.50). This measures dependence of
errors within pairs. The estimator still assumes independent pairs, a
common positive-definite within-pair covariance and exogeneity of the
system's regressors. Coefficient uncertainty is model based. There are no
Gibbs draws or priors in `sureg`.

## Car prices and weight

[Run the car script](auto.td) on [Stata's 74 cars](https://www.stata-press.com/data/r19/auto.dta).
It uses full variable names for
[`sureg` example 2](https://www.stata.com/manuals/rsureg.pdf#page=6).

```text
use auto.dta
sureg (price foreign mpg displacement) (weight foreign length), corr
lincom price__foreign + 5 * price__mpg
test price__foreign weight__foreign
```

For equal displacement, a foreign car with five additional miles per gallon
has a fitted price $2,533.45 higher than the domestic comparison (SE $758.78).
The joint test of the two foreign coefficients gives χ²(2) = 31.6112.
These are conditional associations. The initial residual correlation is
0.3285 with independence χ²(1) = 7.984 and p = 0.0047.

## Reproduce

Run from the repository root. The two `.td` files work with the native binary.
The optional comparisons require R with `readstata13` and Python 3.10 or later.
Use a new work directory to keep the source files and exports separate.

```sh
cargo build --locked --release -p tabdat-stats --example mma13_bayesian_sur
cargo build --locked --release --bin tabdat-explore-rs
repo=$PWD
example="$repo/examples/mma13p2bayesgibbs/sureg"
bin="$repo/target/release/tabdat-explore-rs"
work=$(mktemp -d)
cd "$work"
"$repo/target/release/examples/mma13_bayesian_sur" generated
cp generated/observations.csv .
curl -fLsS https://www.stata-press.com/data/r19/auto.dta -o auto.dta
"$bin" --json -f "$example/paired.td" > paired.json
"$bin" --json -f "$example/auto.td" > auto.json
Rscript "$example/replay.R"
python3 "$example/check.py"
```

For terminal tables, run either script with `--text` in another fresh
directory containing its input. Both scripts export predictions. The paired
script drops both responses before predicting the two fitted means and
pointwise intervals. This checks which columns each prediction needs.

[The R calculation](reference.R) fits each equation with `lm`, builds the
entire stacked precision matrix using a Kronecker product and solves the
system under its upper Cholesky factor by QR. It checks the normal equations
and obtains the covariance independently by inverting the information.
TabDat works one observation block at a time using the lower factor of
the residual correlation. Both use the initial OLS residual cross-products
divided by N, then a single GLS fit. RMSE and descriptive R² refer to the
final GLS residuals. For m equations, the independence statistic is N times
the sum of squared initial correlations below the diagonal, with m(m−1)/2 df.

[The checker](check.py) pins the auto file by SHA-256, compares all 53 printed
coefficient, diagnostic and dependence values within half the last displayed
unit, and checks 10,917 numerical fields against [the R replay](replay.R).
These include all 65 covariance entries and 10,740 prediction fields.
The absolute bound is `3e-11 * (1 + abs(reference))` to allow QR ordering
and cancellation when subtracting fitted prices. Probabilities also require
relative error at most `1e-8`, with exact agreement at zero. Maximum scaled
errors were 6.54e−12 for the cars and 2.46e−14 for the generated pairs.

A [three-equation fixture](../../../crates/tabdat-stats/tests/fixtures/sureg/generate.R)
also checks shared predictors and row exclusions. Duplicating an equation
with a proportional outcome makes the residual covariance singular. The
fit must fail and remove any previous estimate. See the
[result contract](../../../docs/reference/command-results.md#seemingly-unrelated-regression)
for limits and the distinction between fitting and prediction samples.
