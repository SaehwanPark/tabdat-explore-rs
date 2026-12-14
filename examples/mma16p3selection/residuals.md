# Is a constant log-spending variance plausible?

Among 4,281 positive spenders, the third standardized moment falls from
24.0083 for expenditure to 0.3477 for log expenditure. This considerable
reduction in skewness leaves a practical question. Can one use a single
Gaussian variance adjustment for everyone's dollar prediction?

The [analysis](residuals.td) reproduces the descriptive and residual checks
in the [authors' RAND program](https://cameron.econ.ucdavis.edu/mmabook/mma16p3selection.do)
for Cameron and Trivedi, MMA §16.6. Against the fitted log mean the
Breusch–Pagan / Cook–Weisberg statistic is 17.10878 on one degree of
freedom. This is evidence against constant variance under the test's
assumptions. The IID score and auxiliary F versions point the same way.

## Run the example

Follow [original DTA preparation](twopart.md#run-on-the-original-data)
through the checksum. Run from a fresh directory containing `randdata.dta`.

```sh
"$repo/target/debug/tabdat-explore-rs" --text -f "$ex/residuals.td"
```

The script runs [the two-part fit](twopart.md), then writes
`rand_residuals.csv` alongside `rand_two_part.csv`. It reports 20 columns
on the 5,574 eligible people. Log spending is missing on 1,293 zero
expenditures. Dollar and log detail use positive spending only. The SQL
table reproduces the historical percentile convention, eight tail values
and three moment statistics alongside native type-7 percentiles.

The second-stage regression includes an intercept and the original 17
columns. Leaving the log outcome missing on zero expenditures reproduces
the explicitly restricted fit with 4,263 residual degrees of freedom.
The two-part log likelihood is −10,184.075798, the sum of the probit
and conditional Gaussian log likelihoods. Both terms refer to the
observed indicator and **log** outcome. The residual export preserves
the original position and the year-2 index, double-precision residuals,
the historical binary32 copy `rLNMED` and the independently refitted
residuals. All three residual columns are empty on nonspenders.

## Test the variance

```text
hettest
estat hettest, iid
estat hettest, rhs fstat
```

| Directions | Null reference | Statistic | df | p |
| --- | --- | ---: | ---: | ---: |
| Fitted log mean | Normal score | 17.108780 | 1 | 0.00003530 |
| Fitted log mean | IID score | 13.624220 | 1 | 0.00022329 |
| Fitted log mean | Auxiliary F | 13.661332 | 1, 4279 | 0.00022166 |
| All slopes | Normal score | 73.122518 | 17 | 6.21×10⁻⁹ |
| All slopes | IID score | 58.229592 | 17 | 2.05×10⁻⁶ |
| All slopes | Auxiliary F | 3.457902 | 17, 4263 | 1.86×10⁻⁶ |

The first row is the authors' test. The remaining rows examine sensitivity
to distributional assumptions and the directions tested. Following the
[regression postestimation manual, pp. 34–35](https://www.stata.com/manuals/rregresspostestimation.pdf),
the auxiliary response divides squared OLS residuals by RSS/N. This
differs from the degrees-of-freedom correction used for the regression
standard error. Auxiliary R² is about 0.00318 with the fitted mean and
0.01360 with the slopes. A small p-value alone says little about the
size of the improvement from modeling the variance.

## Test the distribution

```text
sktest LNMED rLNMED
sktest LNMED rLNMED, noadjust
```

| Variable | Skewness | Kurtosis | p for skewness | p for kurtosis | Adjusted χ²(2) |
| --- | ---: | ---: | ---: | ---: | ---: |
| Log spending | 0.34770 | 3.28909 | 1.50×10⁻¹⁹ | 0.000562 | 79.45006 |
| Stored residual | 0.29787 | 3.51152 | 5.99×10⁻¹⁵ | 2.76×10⁻⁸ | 77.88801 |

The [skewness and kurtosis manual, pp. 4–5](https://www.stata.com/manuals/rsktest.pdf)
describes the finite-sample transformations and Royston adjustment.
The published log leaves both adjusted statistics blank. These values
come from the new calculation, checked against base R. The unadjusted
statistics are 93.69919 and 91.77203. For positive spending in dollars
the adjusted log joint probability is approximately −4,016.90. Its
probability underflows in double precision.

These marginal checks on fitted residuals are diagnostic. Residuals share
estimated parameters. No variance or normality test here adjusts for the
RAND household structure. The results motivate sensitivity checks for
the [return to dollars](levels.md). They cannot identify a unique variance
function or supply a causal interpretation.

## Independent audit

After obtaining [all four pinned author files](twopart.md#check-the-calculation),
run the verifier with base R and Python on the development machine.

```sh
python3 -B "$ex/check_residuals.py" "$repo/target/debug/tabdat-explore-rs" "$work"
```

To repeat the independent examples from both manuals as well, add the
[automobile file](https://www.stata-press.com/data/r19/auto.dta).

```sh
curl -fsSL https://www.stata-press.com/data/r19/auto.dta -o "$work/auto.dta"
python3 -B "$ex/check_residuals.py" "$repo/target/debug/tabdat-explore-rs" "$work" "$work/auto.dta"
```

The [checker](check_residuals.py) verifies hashes, runs fresh text and
JSON scripts, requires byte-identical exports and checks both model
covariances, exact positions, all residuals, two quantile conventions,
six variance tests and six marginal tests. It matches 100 initial summary
fields, 48 detailed fields, two variance fields, six normality probabilities
and the combined log likelihood, 157 printed numbers in all. It also
checks both blank cells separately. The optional automobile run matches
ten more printed quantities, including an interaction specification.

The [R calculation](reference_residuals.R) obtains OLS residuals from
`lm`, independently fits both auxiliary regressions and uses `pchisq`,
`pf`, `qnorm` and `pnorm`. It preserves the signed real cube root and
uses log probabilities in the adjustment. The checker allows 10⁻¹¹
absolute error for refitted residuals and 2×10⁻¹⁴ for the binary32
copy after decimal serialization. Score and moment comparisons allow
10⁻¹¹ relative error plus a small absolute term for near-zero values.
Probability comparisons use 5×10⁻¹⁰ relative error with **no absolute
floor** so rounding a tiny positive tail to zero fails. The looser
relative probability bound covers numerical tail evaluation. The
underflow case also requires agreement on the finite log probability.
