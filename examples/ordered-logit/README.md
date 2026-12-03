# Ordered logit on Copenhagen housing satisfaction

`ologit` fits a proportional-odds likelihood to three to 16 observed integer
categories. This method check uses the [MASS housing survey data](https://stat.ethz.ch/R-manual/R-devel/library/MASS/html/housing.html)
for the ordered-outcome methods in Cameron and Trivedi Chapter 15.

The 72 survey cells expand by their original frequencies to 1,681 rows.
Satisfaction codes are 1 (low, 567 rows), 2 (medium, 446), and 3 (high, 668).
The design uses six numeric indicators for influence, dwelling type, and
contact with neighbors. The cumulative probability at cut `j` is
`logistic(cut[j] - xβ)`. Each predictor has one common slope. Positive slopes
shift probability toward higher categories. The two increasing cutpoints
provide the intercepts.

The joint covariance uses the inverse observed information for independent rows
with a correction factor of one. Its order is six slopes followed by two
cutpoints. The report includes asymptotic normal 95% intervals and a six-degree
likelihood-ratio test against a cutpoints-only model with estimated category
shares. The sample excludes rows with required missing or nonfinite values.

## Reproduce the fit and audit

Run these commands from the repository root. R with MASS prepares the source and
reference CSVs. The TabDat executable fits the model and writes the four
prediction columns, and the Python standard-library script checks the results.

```sh
(
set -eu
cargo build --locked --bin tabdat-explore-rs
repo="$PWD"
work="$(mktemp -d)"
printf 'Work directory: %s\n' "$work"
Rscript "$repo/examples/ordered-logit/reference.R" "$work/reference"
cd "$work/reference"
"$repo/target/debug/tabdat-explore-rs" --json \
  -c "run \"$repo/examples/ordered-logit/ologit.td\"" > ologit.jsonl
python3 "$repo/examples/ordered-logit/check.py" "$PWD"
)
```

Running `ologit.td` with the prepared `housing.csv` requires only TabDat. Use
`--text` for the terminal report in a fresh output directory.

`reference.R` compares MASS 7.3.66 `polr` with direct derivatives of the
weighted CDF-difference likelihood. It refines the package coefficients to a
raw score below 1e-10 and verifies the covariance against `vcov(polr)`.
The verifier checks 117 inferential quantities at 1e-9 absolute and positive
p-values at 1e-9 relative. It compares all 6,724 predictions at 1e-10 absolute,
verifies exact design values and row order, and checks that probabilities sum
to one. Observed maximum differences were 3.90e-14 for coefficients/cuts,
5.86e-16 for covariance, 1.46e-11 for log likelihood, 4.93e-14 for the index,
and 1.65e-14 for category probabilities.

The audit also checks 18 average continuous probability derivatives and three
average changes when high contact with neighbors (`ContHigh`) is set from 0 to
1. The other five indicators retain their observed values. The fitted
probability of high satisfaction rises by 0.07878 on average, with a
delta-method standard error of 0.02056 conditional on the estimation design.
These are model-based associations. The reference differences the effect
averages by sixth-order Richardson extrapolation in all eight parameters.
Across all 21 effects, the maximum difference is 5.36e-15 for the effects
and 6.28e-14 for their standard errors. The verifier checks all 126 effect
statistics and confirms that each predictor's effects sum to zero.

Additional tests cover nonconsecutive codes, an exactly identified four-level
frequency design, tail probabilities, separation, constant and dependent
predictors, exact integer code checks, and atomic prediction failures.
For the proportional-odds diagnostic and its independent reference, see the
[Australian doctor visits workflow](doctor-visits/README.md).
