# Fit a survey regression and test an age profile

Use the published [Stata survey regression example](https://www.stata.com/manuals/svysvyestimation.pdf)
to estimate a quadratic age profile for the recorded zinc measurement in
NHANES II. This example uses the **10,337-row** `nhanes2f.dta` extract.
The [survey summary example](README.md) uses a different extract.

## Run

Build with `cargo build --locked --release` from the repository root.
In a fresh directory run the following commands. The DTA stays external.

```sh
repo=/absolute/path/to/tabdat-explore-rs
example="$repo/examples/nhanes-survey"
curl -fsSLO https://www.stata-press.com/data/r19/nhanes2f.dta
"$repo/target/release/tabdat-explore-rs" --json -f "$example/regression.td" > regression.jsonl
```

For terminal output use `--text` in another fresh directory containing the
same DTA. The [script](regression.td) exports `survey_predictions.csv`.

```text
use nhanes2f.dta
svyset psuid [pweight=finalwgt], strata(stratid)
svy: regress zinc age age2 weight female black orace rural
lincom age + 80 * age2
test age age2
predict full_mean, xb interval
predict full_se, stdp
```

The source contains `age2 = age²`. Use the measured body weight as a
regressor and `finalwgt` as the probability weight. The 62 primary sampling
units nest within 31 strata. The 1,148 missing responses leave 9,189
complete cases with a weight sum of 104,176,071. Inference uses 31 design
degrees of freedom.

## Interpret the two age terms together

With the other regressors held fixed, the derivative at age 40 is the
coefficient on `age` plus 80 times the coefficient on `age2`. Testing both
coefficients against zero asks whether the fitted profile is flat.

| Fit | Slope at 40 | SE | Pointwise 95% interval | Adjusted F(2,30) | Joint p |
| --- | ---: | ---: | ---: | ---: | ---: |
| Full sample | −0.100163 | 0.018470 | [−0.137833, −0.062492] | 26.90956 | 2.0262e−7 |
| Women | 0.004454 | 0.019310 | [−0.034928, 0.043837] | 0.69004 | 0.50934 |

The two fits describe associations under different specifications. Comparing
the two p-values does not test whether their age profiles differ.

```text
svy, subpop(female): regress zinc age age2 weight black orace rural
lincom age + 80 * age2
test age age2
```

The second fit omits `female` because it is constant within the domain.
Only 608 missing responses among women leave the design. The remaining
9,729 rows include 4,820 contributing women with total weight 54,084,235.
All other rows contribute zero scores and preserve PSU structure.
The calculation makes no adjustment for missing responses.

The script clears the declaration and keeps only the row identifier,
regressors and full-model predictions before scoring the second fit.
Both models score every current row with observed predictors. Interpret
the second set within the domain. Values for nonmembers are extrapolations.
The intervals describe uncertainty in a fitted mean at fixed predictors.
When changing age, update its square too.

## Estimation and inference

Weighted QR minimizes the sum of squared residuals with weights proportional
to `finalwgt`. With a constant in X, each contributing row has influence
`(X'WX)⁻¹ xᵢ wᵢ eᵢ`. Sum changes by PSU, center PSU totals within each stratum,
and multiply the sum of their outer products by `m/(m−1)` for m PSUs.
Sum over strata. See the [survey variance formulas](https://www.stata.com/manuals/svyvarianceestimation.pdf).
This one-stage calculation assumes sampling with replacement and uses no
extra residual correction.

For q restrictions and d design degrees of freedom, the
[adjusted survey Wald test](https://www.stata.com/manuals/rtest.pdf)
reports `(d−q+1) W/(qd)` with q and d−q+1 degrees of freedom. W is the
quadratic form of the restrictions using the linearized covariance.
At q = 1 the statistic equals the squared t ratio. Singular restrictions,
q greater than d, insufficient observations, singleton strata and rank
deficiency fail explicitly.

## Reproduce the checks

The [R reference](regression_reference.R) reads the source independently via
`readstata13` 0.11.0 and fits both models with `survey` 4.5. Supply design df
to `summary` and `confint` explicitly. It verifies the source square, uses
`svycontrast` for the age slope and evaluates the adjusted F with a direct
matrix solve. Pointwise SEs come from the diagonal of XVX′. The application
itself runs entirely in Rust and its native dependencies.

```sh
Rscript "$example/regression_reference.R"
python3 "$example/check_regression.py"
```

The [checker](check_regression.py) pins the source SHA-256, verifies 15
events and checks selected positions, domain membership, 18,918 original
weights and exported row identities exactly. It compares 90 coefficient and
uncertainty fields, 113 covariance entries, two weighted R² values, 12
contrast fields, four joint test results and all 82,696 prediction fields.
The bound of 3e−11 times one plus the reference magnitude allows for scaled
QR, accumulation order and quantile inversion. Tail probabilities must also
agree within 3e−9 relative error, including probabilities below 1e−25.

The [small independent fixture](../../crates/tabdat-stats/tests/fixtures/survey/regression.R)
also covers unequal PSU counts and a PSU with no domain observations.
[Runtime tests](../../crates/tabdat-runtime/tests/survey_contract.rs) check
failed fits, prediction collisions, missing predictors and retained state.
