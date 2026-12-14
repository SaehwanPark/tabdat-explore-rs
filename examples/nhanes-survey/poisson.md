# Predict a mean count with a survey design

How does the fitted number of **other people** in a respondent's household
vary with age? Use `houssiz` from [NHANES II](https://www.stata-press.com/data/r19/svy.html)
and subtract one. The raw field runs from 1 to 14. The separate `hsizgp`
field groups all households of five or more together and would change the
outcome. The analysis unit here is the respondent. One household can be
represented by multiple people. The estimates describe respondent-weighted
living arrangements and do not estimate a household-weighted distribution.

## Prepare and fit

The [script](poisson.td) fits the model first on all 10,351 people and
then on the 3,803 rural respondents. Age enters as decades from 40 and
its square. The full model adjusts for sex and rural residence. The
domain model omits the constant rural indicator.

```text
use nhanes2d.dta
generate others = houssiz - 1
generate decade = (age - 40) / 10
generate square = decade * decade
svyset psu [pweight=finalwgt], strata(strata)
svy: poisson others decade square female rural
lincom decade + square
test decade square
predict household_mean, mu interval
predict mean_se, mu se
svy, subpop(rural): poisson others decade square female
```

## Read the contrasts

At ages 40 and 50, the pairs `(decade, square)` are `(0, 0)` and `(1, 1)`.
At fixed values of the other covariates, `lincom decade + square` gives
the difference in log means. Exponentiate the estimate and both design t
limits to get a mean ratio and its pointwise 95% interval.

| Model | Sum of contributing weights | Log mean difference | Mean ratio and limits | Both age terms, F(2,30) |
| --- | ---: | ---: | ---: | ---: |
| Full | 117,157,513 | −0.164240 | 0.84854 [0.83471, 0.86260] | 412.27190 |
| Rural | 37,191,719 | −0.202650 | 0.81656 [0.80046, 0.83299] | 315.92215 |

In the full model, people aged 50 have an estimated 15.1% fewer other
household members on average than otherwise similar people aged 40.
This cross-sectional association need not describe changes as an individual
ages. `test decade square` asks whether the fitted age profile is flat,
a different question from the single 40-to-50 contrast. When scoring a
new age, update both columns.

The rural domain occurs in 52 of the 62 primary sampling units (PSUs).
Of 31 strata, two have no rural respondents, six have rural respondents
in one PSU and 23 have them in both. Filtering to rural people first
would discard whole strata and create singleton PSUs. `subpop(rural)`
preserves all 62 PSUs and 31 design degrees of freedom. Nonmembers
contribute zero scores. The R reference uses the same full-design df.

## Diagnostics and uncertainty

For the log link, `mu = exp(x'b)`. The design covariance aggregates
`(X' diag(w mu) X)⁻¹ xᵢ wᵢ (yᵢ−muᵢ)` by PSU and centers totals within
strata, as in the [one-stage survey example](README.md). Fisher scoring
uses normalized weights. A common multiplier cancels from the influences.
Adjusted Wald F, design t and current-row prediction use this covariance.

| Model | Weighted mean deviance | Weighted mean squared Pearson residual | All slopes |
| --- | ---: | ---: | ---: |
| Full | 1.236888 | 1.188044 | F(4,28) = 217.47755 |
| Rural | 0.970381 | 0.977395 | F(3,29) = 203.70218 |

The first two columns summarize in-sample discrepancies. They do not
supply a goodness-of-fit p-value or rescale the coefficient covariance.
The design inference uses the fitted mean and linearized scores.

`predict new, mu` estimates the current conditional mean. `mu se` multiplies
the index SE by this mean. `mu interval` exponentiates the pointwise t
interval for the log mean. Covariates are fixed and these intervals
exclude future-count variation. The script clears the design and drops
the original household size and age columns before scoring the second
model. The two prepared age columns and `female` suffice. Predictions
on nonmembers extrapolate beyond the rural domain.

## Reproduce the comparison

Build from the repository with `cargo build --locked --release`. Run the
following in an empty directory. Use `--text` in another directory with
the same DTA to read the tables. R and Python are needed only to check
the results independently.

```sh
repo=/absolute/path/to/tabdat-explore-rs
example="$repo/examples/nhanes-survey"
curl -fsSLO https://www.stata-press.com/data/r19/nhanes2d.dta
"$repo/target/release/tabdat-explore-rs" --json -f "$example/poisson.td" > poisson.jsonl
Rscript "$example/poisson_replay.R"
python3 -B "$example/check_poisson.py"
```

The [reference](poisson_replay.R) uses readstata13 0.11.0 and survey 4.5.
[Shared R calculations](glm_reference.R) fit `svyglm` with a log-link
quasi-Poisson family, check the weighted scores and reconstruct `vcov`
from a separate information calculation and `svyrecvar`. The largest
scaled covariance difference in this internal check was below 6.4e−18.
Log scores and deviance use the Poisson working law.

The [checker](check_poisson.py) and [shared comparisons](check_glm.py)
require Python 3.10+. They verify SHA-256, row order, domain membership,
20,702 weights, 31,053 prepared cells, 54 coefficient fields, 41 covariance
entries, two log scores, four residual summaries, 12 contrast fields,
ten Wald fields and 165,616 prediction fields. The tolerance of 3e−10
times `1 + abs(reference)` allows for different QR and accumulation orders,
iterative convergence and tail calculations. The maximum scaled difference
was below 1.8e−14. P-values also have a relative tolerance of 3e−9.

The [small fixture](../../crates/tabdat-stats/tests/fixtures/survey/count.R)
includes missing observations and empty domain PSUs. Automated tests
cover invalid decimals, rank loss, all-zero responses, separated groups,
constant positive counts and failed prediction publication. This example
adds design-based count method evidence alongside MMA Chapters 20 and 24.
It assumes a one-stage survey with replacement and numeric predictors.
It supplies no offset, exposure, NB2 or multistage model.
