# Household quantiles with commune-level uncertainty

How sensitive is the total expenditure slope to the independence assumption?
Fit the same log medical expenditure quantile on an intercept and log total
expenditure with three covariance choices. This extends the §4.6.4
[original program](original_dta.md) using [Chapter 24 data](../mma24p1olscluster/README.md).
It adds a commune-level sensitivity analysis to the historical workflow.
The original Stata 8 standard error discrepancies remain open.

## Run the comparison

Save the authors' [vietnam_ex1.dta](https://cameron.econ.ucdavis.edu/mmabook/vietnam_ex1.dta)
in a fresh directory. From the repository root, adjust the directory and run

```sh
cargo build --locked --release
root=$PWD
cd /path/to/households
"$root/target/release/tabdat-explore-rs" --json -f "$root/examples/mma04p2qreg/sandwich.td" > events
```

Use `--text` in another fresh directory for terminal reports. The script
creates `commune_predictions.csv` without overwriting an existing file.
The [script](sandwich.td) fits seven quantiles. For example, after the
projection into `households`, the lower decile comparison uses

```text
qreg lnmed lntotal, quantile(.1)
qreg lnmed lntotal, quantile(.1) robust
qreg lnmed lntotal, quantile(.1) cluster(commune)
predict q10
```

Each fit retains 5,006 of 5,999 source rows in order. The 993 missing outcomes
are excluded. Both valid log medical expenditures of zero stay. All rows
have log total expenditure and a commune key. Among retained households
there are 194 communes of sizes 1–39. Prediction evaluates the fitted
quantile on all 5,999 rows. Residuals require observed outcomes.

| Quantile | Slope | IID SE | Robust SE | Commune SE | Kernel rows | Numerical zeros |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0.05 | 0.15363315 | 0.09144834 | 0.06608598 | 0.08788573 | 164 | 2 |
| 0.10 | 0.15120093 | 0.04803656 | 0.07283431 | 0.10439404 | 223 | 2 |
| 0.25 | 0.40346315 | 0.04621554 | 0.04468060 | 0.05942441 | 501 | 2 |
| 0.50 | 0.62109173 | 0.03860589 | 0.03882074 | 0.04649194 | 758 | 2 |
| 0.75 | 0.74168977 | 0.04021206 | 0.03728114 | 0.04104009 | 616 | 2 |
| 0.90 | 0.80035690 | 0.04870917 | 0.04797949 | 0.04908905 | 341 | 2 |
| 0.95 | 0.76730797 | 0.05662494 | 0.05021062 | 0.05273928 | 188 | 2 |

At the tenth percentile, 1% higher total expenditure is associated with
about 0.15% higher conditional medical expenditure at that percentile.
The robust 95% interval for the slope is [0.00845, 0.29395]. Allowing
dependence within communes gives [−0.05341, 0.35581]. The latter includes
zero. Each interval is pointwise. Causal and cross-quantile conclusions
require separate designs. See the [paired draws](original_dta.md) for a
two-quantile comparison under household resampling.

## Conventions and failure cases

Default IID inference uses the previously installed residual spacing method.
The two sandwich choices use the uniform kernel in
[Parente and Santos Silva, section 2.2 and footnote 1](https://repository.essex.ac.uk/8976/1/dp728.pdf).
Let `N` count retained observations, `h` be the Hall–Sheather probability
bandwidth at 5%, `Q` the standard normal inverse CDF and `u` the residual.
Define `s = median(abs(u - median(u)))` with no normal consistency factor.
Then `d = s * (Q(tau+h) - Q(tau-h))` and
`B = sum(x_i x_i' I[abs(u_i)<=d])/(2d)` for column vectors `x_i`.

Sum `x_i*(tau - I[u_i<0])` within each independent unit to form `S_g`.
Assign `abs(u_i)<=sqrt(machine epsilon)*s` to zero for the sign check
to stabilize exact LP ties. Compute `inv(B) sum(S_g S_g') inv(B)`.
`robust` takes a separate unit per household (HC0). `cluster(commune)`
uses the complete retained commune score (CR0). Neither scales by
a finite-sample multiplier. All tests use normal tails and 95% intervals.

The paper presents fixed-size clusters. Here the empirical score sums use
each observed size and the bandwidth uses total retained N. Interpretation
requires a regular density near each fitted quantile and many independent
clusters with no dominant group. An isolated household is a valid cluster.
The two-cluster computational minimum gives no assurance of reliable inference
with few clusters. The example has no survey weights, strata or design correction.

A missing or nonfinite cluster key excludes that row in the cluster fit.
Unusable probability endpoints, zero MAD, a singular local cross-product or
degenerate uncertainty stop inference. A failed fit clears the previous active
fit. The dataset and stored estimates remain available. `predict` uses the
retained coefficients even if the key has since been removed.

## Independent replay

The Chapter 4 [qreg0902.dta](https://cameron.econ.ucdavis.edu/mmabook/qreg0902.dta)
lacks a commune key. Download it into the same directory for validation only.
The check pins both original files, then uses R `foreign` to verify that
`sex`, `age`, `farm`, `hhsize`, `lhhexp1` and `lhhex12m` match in order
including missing positions on all 5,999 rows. All fitted fields come
directly from the Chapter 24 file, without a row-number join.

```sh
python3 -B "$root/examples/mma04p2qreg/check_sandwich.py" vietnam_ex1.dta qreg0902.dta .
```

The [checker](check_sandwich.py) runs [independent R fits](sandwich_reference.R)
using `quantreg` 6.1 simplex regression, its IID covariance and a
[direct matrix sandwich](../../crates/tabdat-stats/tests/fixtures/quantile-sandwich/reference.R).
R 4.6.2 with `foreign` 0.8.92 reproduced 560 quantities including all
covariance cells, coefficient inference and losses. The maximum absolute
difference was 1.21e−11. All source positions, key values, inputs and
missing cells matched. The maximum error across 41,993 predictions and
5,006 residuals was below 3.6e−15. Text and JSON runs exported identical CSV.

The checks require exact counts and source values. For alternative LP solves,
matrix inversion and summation order they allow 1e−10 absolute plus 1e−12
relative error, and 1e−10 absolute for predictions. Small p-values and
zero tolerances use 1e−8 relative plus 1e−300 absolute to detect tail errors.
R and Python are validation tools only.
