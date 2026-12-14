# What differs at the conditional median of household medical spending?

Compare a five-person farm household with a four-person nonfarm household
at equal log total expenditure. The fitted median difference in log medical
spending is 0.1570. Its commune-clustered 95% interval is [0.0124, 0.3016].
This combines the farm and household-size coefficients. It is an
association conditional on the specified predictors. It cannot separate
a farming effect from a household-size effect or identify causal effects.

## Run

The [script](inference.td) extends [MMA §4.6.4](original_dta.md) by
adding two predictors and using the Chapter 24 commune identifier.
Save the authors' [vietnam_ex1.dta](https://cameron.econ.ucdavis.edu/mmabook/vietnam_ex1.dta)
in a fresh directory and adjust the path below. From the repository root run

```sh
cargo build --locked --release
root=$PWD
cd /path/to/households
ex=$root/examples/mma04p2qreg
"$root/target/release/tabdat-explore-rs" --json -f "$ex/inference.td" > events
```

Use `--text` in a separate directory for terminal reports. Every fit
uses the same 5,006 households from 194 communes. Only the 993 missing
log medical expenditures drop. Both observed zeros stay. The projection
keeps the DTA row order and source values, including `farm` (one for farm
and zero for nonfarm) and `hhsize` (number of people). After the projection
the median commands with commune covariance are

```text
qreg lnmed lntotal farm hhsize, quantile(0.5) cluster(commune)
lincom _cons + 9.3 * lntotal + farm + 5 * hhsize
lincom farm + hhsize
test farm hhsize
test lntotal = 1
predict q50, xb interval level(90)
predict se50, xb se
```

The first combination gives the fitted log spending quantile for a
five-person farm household at 9.3 log total expenditure. The second gives
the difference described above. The first test jointly sets the farm and
size coefficients to zero. The second tests unit elasticity at that
quantile. All three commune-based unit-elasticity tests give p below 0.00001.

| Quantile | Farm profile | Profile SE | Difference | Difference SE | 95% difference limits | Joint χ²(2) | Joint p |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| .25 | 5.31037 | .05986 | .04664 | .09200 | [−.13367, .22695] | 6.04027 | .04879 |
| .50 | 6.43762 | .05570 | .15702 | .07378 | [.01243, .30162] | 5.99831 | .04983 |
| .75 | 7.37212 | .05272 | .13174 | .06525 | [.00385, .25962] | 4.20378 | .12222 |

The table uses commune CR0. At .75 the joint p-value is .05284 with IID
spacing and .03856 with independent household scores (HC0). Allowing
within-commune dependence increases it to .12222. The evidence for the
joint restriction is sensitive to the assumption about independent units.
A test of the sum uses one direction in coefficient space, so it can give
a different conclusion from the joint test. See the [covariance formulas](sandwich.md).

## What the intervals cover

For a fixed profile or contrast `w`, use the retained covariance `V`.
The estimate is `w'b` plus any fixed offset, and the SE is `sqrt(w' V w)`.
`lincom` uses normal 95% limits and a two-sided test against zero. For `R b = r`,
`test` uses the quadratic in `R b - r` with inverse covariance `inv(R V R')`.
The asymptotic chi-square df is the number of independent restrictions.
Redundant or singular restrictions and zero-variance contrasts fail.
Clustered tests require fewer restrictions than groups and assume many
independent groups. Neither a survey correction nor residual df enters.

`quantile_profiles.csv` contains all 5,999 households. The fitted
`q25`, `q50` and `q75` columns each have `_lower` and `_upper` pointwise
90% confidence limits from the clustered fit, plus the corresponding
`se25`, `se50` and `se75` columns. `stdp` and `xb se` are equivalent.
Current predictor values are held fixed. An absent outcome does not
prevent prediction. Missing or nonfinite predictors yield NULL for these
uncertainty requests. The limits exclude future outcome variation.
They give no simultaneous guarantee across rows or quantiles. For a
paired cross-quantile comparison see the [bootstrap](bootstrap.md).

## Independent check

From the data directory above use R 4.6.2, foreign 0.8.92, quantreg 6.1
and Python 3.10 or newer with its standard library.

```sh
Rscript "$ex/inference_reference.R" vietnam_ex1.dta ref
python3 -B "$ex/check_inference.py" events quantile_profiles.csv ref
```

The [reference](inference_reference.R) uses the
[quantreg simplex fit and IID summary](https://rdrr.io/cran/quantreg/man/summary.rq.html),
the [direct R sandwich](../../crates/tabdat-stats/tests/fixtures/quantile-sandwich/reference.R)
and explicit matrix products and normal or chi-square tails.
The [checker](check_inference.py) verifies source rows, sample counts,
parameter order and 324 numbers over nine fits plus 71,988 predictions,
SEs and endpoints. The maximum scaled error was 2.25e−12. The relative
tail error was at most 1.07e−10. To allow for the polished LP versus
simplex and explicit inversion versus QR, the gates are 1e−10 times
`max(1, abs(reference))` and 1e−8 relative for tails with a 1e−300
denominator floor. Original input values and their order match exactly.
A separate local Session check compared each fit's retained row indices
in order to the rows with observed `lnmed` in the R output. All 5,006
original indices and all 229 synthetic indices matched for every fit.

The [CLI test](../../tests/cli_quantile_inference_contract.rs) repeats
the workflow with [generated households](../../tests/fixtures/quantile-inference/generate.R).
Pass a fresh `input.csv` path to that generator, then give that CSV to the
same R reference. Only the 240 synthetic rows and their expected results
are checked in. R and Python are development tools.
