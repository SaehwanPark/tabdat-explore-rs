# Survey odds ratios and predicted probabilities

Estimate the association between age and the high blood pressure indicator
in the [NHANES II example](https://www.stata.com/manuals/svysvyestimation.pdf#page=8).
The full fit adjusts for height, body weight and sex. The second fit uses
the female domain and omits its constant sex indicator. Both keep the
62 primary sampling units (PSUs) nested in 31 strata. In the data, `weight`
is body weight and `finalwgt` is the sampling weight.

```text
use nhanes2d.dta
svyset psu [pweight=finalwgt], strata(strata)
svy: logistic highbp height weight age female
lincom 10 * age
test height weight
predict risk, pr interval
predict risk_se, pr se
svy, subpop(female): logistic highbp height weight age
lincom 10 * age
```

## Interpret the scale

`svy: logistic` displays odds ratios for slopes and baseline odds for the
intercept. `svy: logit` reports the same fit in log odds. With either
command, `lincom 10 * age` gives the fitted log odds difference for two
ages ten years apart at fixed covariates. Exponentiate its estimate and both
limits for the corresponding odds ratio.

| Model | Members | Sum of weights | Ten-year log odds difference | Odds ratio and 95% limits | Joint F for all slopes |
| --- | ---: | ---: | ---: | ---: | ---: |
| Full | 10,351 | 117,157,513 | 0.488465 | 1.62981 [1.56844, 1.69358] | F(4,28) = 368.33 |
| Women | 5,436 | 60,998,033 | 0.640184 | 1.89683 [1.77583, 2.02608] | F(3,29) = 227.53 |

The full model associates ten more years of age with about 63% higher
odds at fixed height, weight and sex. A probability difference also depends
on the starting probability. These are cross-sectional associations.
The two rows alone cannot establish heterogeneity by sex. `test height weight`
tests the separate joint null for those two slopes, giving adjusted
F(2,30) values of 231.65903 and 128.31145 respectively.

The [batch script](binary.td) also fits survey probits. The ten-year
differences in the probit index are 0.293149 and 0.377348. Use `pr` for
the fitted probability and `pr se` for its delta-method uncertainty.
`pr interval` transforms the lower and upper design t limits for `xb`.
These limits describe the conditional probability at fixed predictors.
The fitted model scores every current row with complete predictors, even
after clearing the declaration and dropping the outcome and design columns.
Interpret domain results on members. Values outside the domain extrapolate.

## Independent replay

Build with `cargo build --locked --release` in the repository. In an empty
directory, run the following with the [Stata 19 extract](https://www.stata-press.com/data/r19/svy.html).
The example keeps the data external. Use a separate empty directory and
`--text` to view the terminal tables.

```sh
repo=/absolute/path/to/tabdat-explore-rs
example="$repo/examples/nhanes-survey"
curl -fsSLO https://www.stata-press.com/data/r19/nhanes2d.dta
"$repo/target/release/tabdat-explore-rs" --json -f "$example/binary.td" > binary.jsonl
Rscript "$example/binary_replay.R"
python3 -B "$example/check_binary.py"
```

Only the [reference](binary_replay.R) and [checker](check_binary.py) with [shared comparisons](check_glm.py)
require R (survey 4.5, readstata13 0.11.0) and Python 3.10+. The checker
pins SHA-256, order and sample membership. It verifies the 54 displayed
odds, SE, t, p and interval entries plus two adjusted F and two p-values
in Stata **SVY estimation**, example 2, to half the last printed unit.
The two probit fits and the predictions extend that example.

The [independent R code](glm_reference.R) fits `survey::svyglm` with
a quasibinomial family, restarting from the converged solution five times
to align the last working weights with the final coefficients. It compares
`vcov` with `svyrecvar` applied to directly computed score influences.
The largest difference divided by `1 + abs(reference)` is below 6.6e−13.
Design t inference uses 31 degrees of freedom. R's default residual df
would differ. For q slopes and d design df, adjusted F is
`(d−q+1)W/(qd)` on q and d−q+1 df.

Four fits check 41,404 weights, 108 coefficient fields, 82 covariance
entries, 36 odds fields, four weighted mean log scores, 24 contrast
and 20 Wald fields, plus all 331,232 prediction fields. The scaled
tolerance 3e−10 covers iterative score convergence, different QR and PSU
summation orders and tail calculations. The replay also requires relative
p-value agreement within 3e−9. Observed maximum scaled differences were
below 2.3e−12 overall and 8.1e−13 for predictions.

For a small independent check with missing values and four PSUs without
members, run [binary.R](../../crates/tabdat-stats/tests/fixtures/survey/binary.R)
from its directory. The Rust tests cover domain membership, exact decimal
indicators, singular designs, separation, extreme odds and state on failure.

## Numerical scope

Probability weights are normalized to mean one on complete members.
For mean p, link derivative g = dp/dη and variance v = p(1−p), a row's
weighted score is `w x (y−p)g/v`. Fisher scoring uses working weights
`w g²/v` in a centered and scaled QR solve with step reduction. The final
inverse expected information multiplies each weighted score. Nonmembers
have zero influence. The [one-stage variance](README.md) centers PSU
totals separately in each stratum. This choice of expected information
for probit follows the GLM calculation in the R replay.

The weighted mean log score describes in-sample fit. Inference uses the
survey covariance. This implementation covers numeric predictors with an
intercept and one stage with replacement. Replicate weights, finite
population corrections, richer designs and survey marginal effects
remain outside this example.
