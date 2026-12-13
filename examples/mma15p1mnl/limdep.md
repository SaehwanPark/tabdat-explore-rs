# Fishing choices in the LIMDEP companion

[The March 2005 program](https://cameron.econ.ucdavis.edu/mmabook/mma15p3mnl.lim)
and [printed output](https://cameron.econ.ucdavis.edu/mmabook/mma15p3mnl.out)
cover §15.2.2, pp. 491–495. They use the same 1,182 people as the
[Stata fishing workflow](README.md). This audit checks the unweighted
multinomial logit, probabilities and derivatives at mean income, and a
classification table based on the highest fitted probability.

## Results

The income unit is 1,000 dollars per month. At mean income (4,099.34 dollars), the estimated
probability of choosing a private boat increases locally by about 3.26
percentage points per 1,000 dollars. This is a derivative at one point. The sample
average derivative and a finite 1,000-dollar change answer different questions.

| Outcome | Probability | Income derivative | Delta SE | LIMDEP SE | Two-sided p | LIMDEP p |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Beach | 0.11541 | 0.000075 | 0.003934 | 0.003933 | 0.9848 | 0.9848 |
| Pier | 0.14472 | −0.020660 | 0.004873 | 0.005881 | 0.000022 | 0.0004 |
| Private boat | 0.35220 | 0.032599 | 0.005692 | 0.006155 | <0.0001 | <0.0001 |
| Charter | 0.38766 | −0.012014 | 0.006076 | 0.006169 | 0.0480 | 0.0515 |

The charter p-value crosses 0.05 between the two calculations. Both results
appear here so the precision of the inference is visible.

| Actual | Predicted beach | Pier | Private boat | Charter | Total |
| --- | ---: | ---: | ---: | ---: | ---: |
| Beach | 0 | 0 | 41 | 93 | 134 |
| Pier | 0 | 0 | 32 | 146 | 178 |
| Private boat | 0 | 0 | 143 | 275 | 418 |
| Charter | 0 | 0 | 111 | 341 | 452 |
| Total | 0 | 0 | 327 | 855 | 1,182 |

The model correctly classifies 484 of 1,182 people in sample. Beach and
pier have positive fitted probabilities yet never have the largest one.

## Model and diagnostics

[The script](limdep.td) first checks unique, dense source IDs and the four
mode indicators against the selected price and catch rate. It summarizes all
16 source variables, subtracts one from the original mode, and fits three
log odds equations relative to beach (0). Each uses an intercept and
`income/1000`. The model uses inverse joint Fisher information, multiplier
one and asymptotic normal 95% intervals. The first likelihood-ratio test
compares to the fitted sample shares, χ²(3) = 41.14468.

An auxiliary design supplies an explicit column of ones with `noconstant`.
This recovers the historical derivatives for the constant as well as income.
Only income has a substantive interpretation. This second model tests all six
coefficients against zero, a different null with equal category probabilities.
Use the first fit for the income test. The classification uses the first
fit's four probabilities, breaking ties in favor of the lowest code.

## Why the numbers differ

1. **Convergence.** The historical log prints binary OLS starts for nonbase
   categories. Four full Newton updates from those starts reproduce all six
   printed coefficients and eight derivative estimates. A fifth update agrees
   with the polished R fit within 1e−11. The converged TabDat and R points
   differ from the historical print beyond rounding in 13 of 14 positions.
   The largest absolute difference is 1.44e−8 or less.
2. **Effect uncertainty.** Write `dⱼ = pⱼ (bⱼ − b̄)`, with `b̄ = Σ pₖ bₖ`
   for a particular predictor. The gradient contains
   `(bⱼ − b̄) ∇pⱼ + pⱼ (∇bⱼ − ∇b̄)`. Reversing only the sign of the first
   term at the four-update fit reproduces all eight printed effect SEs,
   z statistics and p-values at display precision. Under that reversal,
   gradients no longer sum to zero over alternatives. Independent numerical
   differentiation confirms the positive sign and the zero sum. This calculation reproduces the output pattern.
   The original software implementation has not been inspected.

## Run the checks

Obtain [Nldata.asc](https://cameron.econ.ucdavis.edu/mmabook/Nldata.asc),
`mma15p3mnl.lim` and `mma15p3mnl.out` from the links above. Set `source_dir`
to their absolute directory and run from the checkout. Source files stay local.

```sh
cargo build --locked -p tabdat-explore-rs
binary="$PWD/target/debug/tabdat-explore-rs"
example="$PWD/examples/mma15p1mnl"
python3 -B "$example/check_limdep.py" "$binary" "$source_dir"
work=$(mktemp -d)
awk -f "$example/../mma14p1binary/nldata_to_csv.awk" "$source_dir/Nldata.asc" > "$work/Nldata.csv" &&
  (cd "$work" && "$binary" --text -f "$example/limdep.td")
```

The fresh directory receives `limdep_predictions.csv` in source ID order
and `limdep_classification.csv` with codes 0–3 and a total row coded 4.
A failed preflight produces neither file. If the second export fails, the
first remains in place. Use a fresh directory on rerun.

[The checker](check_limdep.py) pins all three input hashes and uses Python
3.10+, awk, [R with nnet](reference_mlogit.R) and [the derivative and
iteration audit](reference_limdep.R) outside production. It checks all 18,912
source cells as parsed doubles, 80 descriptive cells, the two 6×6 covariance
matrices, mean-design inference, 4,728 probabilities and 25 classification
cells. Numerical bounds allow 1e−9 absolute for the independent R solve and
differentiation, 1e−12 for per-person probabilities and relative error of
1e−8 for p-values including small tails. The analytic and extrapolated central-difference gradients agree
within 1e−10. Printed comparisons use half the last reported unit. Source
IDs, coding and counts match exactly. Historical starting-value standard
errors and the internal optimizer path are outside the claim.
