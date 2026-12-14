# Who visited a pharmacy? A cell-level fractional response

Use [the Chapter 24 Vietnam file](https://cameron.econ.ucdavis.edu/mmabook/vietnam_ex2.dta)
from [§24.7, pp. 848–853](README.md). The
[companion analysis](https://cameron.econ.ucdavis.edu/mmabook/mma24p2poiscluster.do)
models visit counts. This extension instead asks how the **share with any
visits** varies across observed groups. There is no printed fractional
regression target for this design.

## Reproduce the comparison

Build the executable with `cargo build --locked --release`. In an empty
working directory containing the original `vietnam_ex2.dta`, set `repo` to
the absolute checkout path. Verify the file SHA-256 against
`284a5dd732926fe6ee02157012b17d8751523b89f1dd2f652a6f4dd021f3dac3`.

```sh
ex="$repo/examples/mma24p2poiscluster"
"$repo/target/release/tabdat-explore-rs" --json -f "$ex/fractional.td" > fractional.jsonl
Rscript "$ex/fractional_reference.R" vietnam_ex2.dta
python3 "$ex/verify_fractional.py"
```

Only the first command after setting `ex` runs the application. The other
two independently check the results with R's `foreign` package and Python
3.10+ using the standard library. Use a fresh directory for a second run
or `--text` because the [script](fractional.td) creates two new CSV files.
The DTA and row-level outputs stay local.

## What a row means

Source record 27,734 is entirely missing. Among the other 27,765 people,
7,097 have `PHARVIS > 0`, a person-level proportion of **25.561%**.
Group by `commune`, `SEX` and `HLTHINS`. Each of the 761 observed cells
contributes one share, one mean of `AGE` and one mean of `lnhhinc`.
Use the numeric source columns as stored. The
[variable notes](README.md) explain the ambiguity of the latter two
measurements. No years-based interpretation or income conversion is used.

Cell sizes run from 1 to 108, with 25 singletons. Keep all 87 zero shares
and all 6 shares equal to one. The average cell share is **24.769%**.
A cell with one person contributes as much as a cell with 108 people to
the criterion. The size and visitor count remain available in
`fractional_cells.csv`. An analysis targeting people or a complex survey
population would require different weighting and assumptions.

## Estimate and interpret

```text
fracreg logit share sex_code insured mean_age mean_lnhhinc, cluster(commune)
predict index, xb
predict fitted, pr interval
predict uncertainty, pr se
```

The [Papke–Wooldridge fractional response approach](https://www.nber.org/papers/t0147)
allows both endpoints directly. Fit a logistic or standard normal CDF
mean. The default row sandwich assumes independent cells. The grouped
sandwich allows dependence within each of 194 communes and assumes
independence across communes. See the [inference contract](../../docs/reference/command-results.md#fractional-response)
for the exact finite-sample conventions.

| Link | Insurance coefficient | Row SE | Commune SE | 95% interval using commune SE | Mean squared error |
| --- | ---: | ---: | ---: | --- | ---: |
| Logit | −0.196171 | 0.070039 | 0.061068 | [−0.315862, −0.076479] | 0.028664 |
| Probit | −0.114168 | 0.040725 | 0.035477 | [−0.183702, −0.044634] | 0.028673 |

Read the coefficients on their respective index scales. To compare in
percentage points, keep every observed cell's sex code and two means fixed.
Set `insured` to 0 throughout, predict the shares, repeat with 1 and restore
the original codes. Average the paired differences in
`fractional_predictions.csv`.

| Link | Average fitted share at 0 | Average fitted share at 1 | Change in percentage points |
| --- | ---: | ---: | ---: |
| Logit | 26.575% | 22.955% | −3.620 |
| Probit | 26.549% | 22.970% | −3.579 |

These are standardized descriptive comparisons across cells. They do not
identify an individual or causal insurance effect. Pointwise intervals for
the original fitted means do not provide an interval for the paired contrast.

## Independent checks

The [R replay](fractional_reference.R) reads the original DTA independently,
aggregates and sorts numeric keys, and calls the
[reference calculation](../../crates/tabdat-stats/tests/fixtures/fractional/reference.R).
It fits quasibinomial GLMs by Fisher scoring, restarting until the maximum
coefficient change falls below 1e−13. It differentiates the score sum by
two centered differences and Richardson extrapolation, forms a symmetric
observed Hessian, solves for the bread, then uses individual or group-summed
scores. It calculates predictions and their uncertainty separately from the
Rust implementation.

The [checker](verify_fractional.py) tests all 6,088 input fields, including
exact keys, cell sizes and visitor counts. It compares 244 fit fields across
four regressions, 15,220 indices, means, SEs and endpoints, 4,566 scenario
values and differences and 24 descriptive summaries. It also checks that
the original columns are restored. The floating input tolerance of
3e−15 times one plus the absolute reference allows R's CSV rounding.
Corresponding limits of 2e−10 for fits, 2e−11 for predictions and 2e−12
for standardized comparisons allow finite differences and solver stopping.
Maximum observed absolute errors were below 1.6e−11 for fits and 9e−14 for
predictions.

[Small independent fixtures](../../crates/tabdat-stats/tests/fractional.rs)
include no-intercept designs, interior and binary samples, a separated
subset and invalid shares. [Session tests](../../crates/tabdat-runtime/tests/fractional_contract.rs)
cover missing cluster keys, high-precision decimals, factor interactions,
new levels, column collisions and failed refits.
