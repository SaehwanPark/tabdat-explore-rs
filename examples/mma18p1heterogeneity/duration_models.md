# Does heterogeneity change the duration profile?

Use [Tables 18.1 and 18.2](../../docs/reference/mma-illustrations.md)
to compare two exponential mixtures and two Weibull fits on a common
sample. The [authors' program](https://cameron.econ.ucdavis.edu/mmabook/mma18p1heterogeneity.do)
leaves the exponential inverse-Gaussian block disabled. It describes a
failed fit and attributes the book's result to a different installation.
The joint fit below starts from the ordinary exponential and estimates
the variance without supplying any printed coefficients.

## Run the four models

Start at the repository root. The [script](duration_models.td) reads the
original Stata file in a fresh directory. Keep the same shell for the audit.

```sh
set -eu
cargo build --locked --release -p tabdat-explore-rs
p="$PWD/examples/mma18p1heterogeneity"
bin="$PWD/target/release/tabdat-explore-rs"
work=$(mktemp -d)
echo "$work"
cd "$work"
base=https://cameron.econ.ucdavis.edu/mmabook
curl -fsSL "$base/ema1996.dta" -o ema1996.dta
"$bin" --json -f "$p/duration_models.td" > fitted.jsonl
```

[Preparation](duration_source.td) preserves physical positions, promotes
the design to double precision before multiplying and checks for positive
spells, finite inputs, binary indicators and mutually exclusive exits.
Each fit includes an intercept and 40 slopes. All 3,343 spells enter at
zero. Use `censor1 = 1` for the 1,073 full-time re-employment events.
The 2,270 other observations contribute right-censoring at the recorded
time, including 102 with all four indicators zero. Exposure totals 20,887
two-week intervals. Interpret survival as net survival for the specified
event under the model and censoring assumptions.

| Fit | Shape | Frailty variance | Log likelihood on log time |
| --- | ---: | ---: | ---: |
| Exponential, gamma | 1 fixed | 0.231542 | −2695.351754 |
| Exponential, inverse-Gaussian | 1 fixed | 0.206653 | −2696.489303 |
| Weibull | 1.129225 | 0 fixed | −2687.599520 |
| Weibull, inverse-Gaussian | 1.752716 | 6.376987 | −2616.321602 |

Adding log time at each observed event to the duration log likelihood
puts all four fits on the same scale. For the gamma mixture the
[NB2 identity](exponential_gamma.md) uses a binary response, a log-time
offset and probability at zero for survival. These likelihood differences
are descriptive. The two mixing laws are nonnested, and zero variance
is a boundary.

## Interpret predictions and inference

In `streg ..., dist(exponential) frailty(invgauss)` the hazard conditional
on the independent mean-one multiplier z is z exp(xb). With variance v,
write H = t exp(xb) and B = sqrt(1+2vH). The population cumulative hazard
is 2H/(1+B), survival is its negative exponential and the population
hazard is exp(xb)/B. Higher-risk spells tend to leave earlier. The latter
hazard decreases even though each conditional rate is constant.
`duration_models.csv` retains every source field, the interactions and
all four survival predictions, plus the inverse-Gaussian exponential
index, hazard and cumulative hazard.

The inverse-Gaussian exponential estimate of v has robust SE 0.070643
and a 95% interval of [0.105746, 0.403849] from log variance. With UI
equal to one, raising the replacement rate by 0.10 also raises `rr_ui`
by 0.10. Holding the other design columns and frailty fixed,
`lincom 0.1 * reprate + 0.1 * rr_ui, hr` gives a hazard ratio of 1.169
[1.041, 1.313]. `test reprate + rr_ui = 0` gives p = 0.00853. This is
an association conditional on the model. The ratio of population hazards
depends on the time chosen. `test lnfrailty` tests variance one.
A regular Wald test cannot test a variance at the zero boundary.

## Check the source, likelihood, inference and printed results

Only the independent audit needs R (tested on 4.6.2) with `foreign`
and `jsonlite`. It pins the [data](https://cameron.econ.ucdavis.edu/mmabook/ema1996.dta)
and [log](https://cameron.econ.ucdavis.edu/mmabook/mma18p1heterogeneity.txt)
by SHA-256.

```sh
curl -fsSL "$base/mma18p1heterogeneity.txt" -o mma18p1heterogeneity.txt
Rscript "$p/check_duration_models.R" fitted.jsonl
```

The [independent likelihood](duration_reference.R) uses a QR basis,
BFGS and numerical score derivatives. It refits every slope-null model
with free nuisance parameters. [The checker](check_duration_models.R)
verifies source order, all retained positions, coefficient order, estimates,
intervals, Wald and likelihood summaries, all 7,141 entries of the four
joint score sandwich matrices with N/(N−1) and 23,401 prediction values.
An absolute bound of 1e−8 covers numerical derivatives and optimizer
roundoff. Tail probabilities use 1e−7 relative and the 40-dimensional
Wald quadratic uses 1e−6 absolute to allow matrix inversion error.
The [small-sample tests](../../crates/tabdat-stats/tests/exponential_frailty.rs)
also exercise grouped scores, no intercept and boundary rejection.
[CLI tests](../../tests/mma18_frailty.rs) check that invalid times or
overlapping causes stop before any fit or export.

All 48 compact author-log cells match within half a displayed unit.
The log omits the exponential inverse-Gaussian column. Across the printed
tables, 60 of 70 cells match within the same rule at each cell's precision.
Here are the other ten. Ancillary ratios divide a natural-scale estimate
by its delta-method SE.

| Printed location | Quantity | Printed | Refit |
| --- | --- | ---: | ---: |
| 18.1 gamma | RR signed ratio | 0.817 | 0.809022 |
| 18.1 gamma | Variance ratio | 3.178 | 3.163756 |
| 18.1 inverse-Gaussian | DR signed ratio | 1.032 | −1.032098 |
| 18.1 inverse-Gaussian | Negative log likelihood | 2696.48 | 2696.489303 |
| 18.2 inverse-Gaussian | Intercept signed ratio | −3.953 | −3.953582 |
| 18.2 inverse-Gaussian | Shape ratio | 44.19 | 44.267794 |
| 18.2 inverse-Gaussian | Variance ratio | 11.149 | 11.151318 |
| 18.2 inverse-Gaussian | Negative log likelihood | 2616.6 | 2616.321602 |
| 18.2 ordinary | RR × UI coefficient | 1.105 | 1.015226 |
| 18.2 ordinary | Shape ratio | 51.44 | 51.447151 |

DR has a negative coefficient and positive SE. The author log also
reports 1.015 for the ordinary Weibull interaction and −2616.322 for
the mixed Weibull log likelihood. The audit keeps the printed discrepancies
visible without modifying signs, coefficients or precision to force agreement.
