# Gaussian imputation chain diagnostics

The Chapter 27 linear and logit workflows can report how well four chains
sample the joint Gaussian working model. Diagnostics cover the three means,
three marginal standard deviations and three pairwise correlations. For logit,
the working model uses the binary outcome as a numeric conditioning variable.

## Run

Prepare `missing.csv` using the [published inputs](imputation_cases.md).
For the linear workflow, run the following commands in that directory.

```text
use missing.csv
mi gaussian y x1 x2, id(source_row) seed(1401) imputations(10) burnin(500) thin(1000) into(completed estimates chain_trace) diagnostics(1000)
use chain_trace
export chain_trace.csv
```

For the logistic workflow add `analysis(logit)`. The first two tables retain
the primary chain's completed rows and fits. Use `use completed` or
`use estimates` to return to them. The trace is published in the same
transaction, and the completed table becomes active on success.

The four additional Xoshiro256++ streams use successive jumps from the
command seed. Each starts at a draw from the complete-case posterior and uses
the command's burn-in length. The requested 100–2,000 states per chain are
consecutive posterior updates, with `sweep` beginning at `burnin+1`. Trace rows
are ordered by `chain`, then `sweep`. The nine columns `mean_y` through
`cor_x1_x2` refer to the outcome and two predictors in command order.

The terminal and JSON reports give the maximum of the location and folded
rank-normalized split R-hat, bulk ESS on ranks, and the smaller of the 5%
and 95% tail ESS values. Splitting drops the middle draw for odd lengths.
Rank normalization uses average ranks for ties. Tail cutoffs use linear
interpolation and include values at the cutoff. ESS uses Geyer's paired
positive and monotone autocorrelation sequences and the antithetic correction.
An undefined metric appears as `null` in JSON. R-hat near one and larger ESS
give evidence about sampler mixing and precision under the assumed model.
[Vehtari et al. (2021)](https://doi.org/10.1214/20-BA1221)
