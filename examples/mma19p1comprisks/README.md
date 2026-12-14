# Chapter 19 cause-specific Cox regressions

This workflow reproduces the three Cox columns of the author program for
§19.5, Table 19.3, and the zero-covariate curves in Figures 19.1 and 19.2.
It uses the full 40-predictor design, including `stateur` from `ema1996.dta`.
The same analysis admits all 3,343 displaced-worker spells for each cause.
[Author program](https://cameron.econ.ucdavis.edu/mmabook/mma19p1comprisks.do)

The [cumulative-incidence workflow](cif.md) estimates the three observed
re-employment probabilities on the same spells.

| Event | Count | Partial log likelihood |
| --- | ---: | ---: |
| Full-time re-employment | 1,073 | −7717.233433 |
| Part-time re-employment | 339 | −2444.342013 |
| Re-employment with unknown full-/part-time status | 574 | −4094.236114 |

For each cause, other exits remain at risk through their time of exit and
then leave without contributing an event to that fit. The sample includes
1,255 spells coded still jobless and 102 spells with all four status flags
zero. Tied events and same-time censored spells share the Breslow risk set.
The independent-spell covariance uses the full efficient martingale scores,
multiplied by `N/(N-1)`, with asymptotic normal coefficient inference.

## Run

Build with `cargo build --locked`. Download `ema1996.dta`,
`mma19p1comprisks.do` and `mma19p1comprisks.txt` into one directory. With
R `foreign` and `survival` installed, run this from the repository root.

```sh
python3 examples/mma19p1comprisks/verify_cox.py \
  target/debug/tabdat-explore-rs /path/to/author-files /path/to/fresh-output
```

With `duration.csv` already prepared by the [Chapter 17 converter](../mma17p4duration/prepare.R),
run `tabdat-explore-rs --text -f /path/to/examples/mma19p1comprisks/cox.td`
from a fresh directory holding that file. Use `--json` to keep the complete
fit reports for all three causes in command order.
The script exports each spell's three linear predictors and cumulative hazard
predictions, the three zero-covariate cumulative hazards and survivors, and
both step plots.
Every artifact uses a fresh path. Each completed artifact persists if a later
output path is occupied.

Both figures use the all-zero profile, including zero for the indicator
variables. Figure 19.2 sums Breslow cumulative hazard increments. Figure
19.1 multiplies Kalbfleisch–Prentice survival factors. Each factor uses the
same fitted relative risks and treats every failure tied at that time jointly.
Both figures hold the curves at censor-only times. The author program notes
that its estimates differ slightly from the printed table. The fit audit uses
the program and its log.
[Author output](https://cameron.econ.ucdavis.edu/mmabook/mma19p1comprisks.txt)
[Stata baseline formulas](https://www.stata.com/manuals/ststcoxpostestimation.pdf)

## Verified results

R `survival` 3.8.12 verifies 6,260 fit fields, including all 4,800 robust
covariance entries. The audit checks all 20,058 row-level predictions, 87
zero-covariate baseline values and 171 SVG path vertices. The largest scaled
fit difference is `1.57e-13`. Baseline hazards agree within `2.15e-13`
absolute difference, measured against the zero-covariate R estimates.
Numerical comparisons allow for floating-point arithmetic across implementations,
and all 786 historical log fields match their printed precision.

Both output modes produce identical CSVs and SVGs. Overlapping causes, missing
design values, duplicate source keys and an occupied first export fail while
preserving existing files. The shared Chapter 17 reference still produces the
same files for its original invocation.

## Kalbfleisch–Prentice predictions

Fit once with `stcox time xvars, failure(event) kp` to retain the additional
product-limit steps, then use `predict target, kpsurvival`. Predictions use
current values of the fitted predictors and time. The step includes a failure
at the current time, is one before the first failure, and holds through later
times. A final risk set with only failures gives exactly zero thereafter. The
stored baseline uses the fit's retained predictor means. The figures evaluate
the predictions on the explicit zero profile. These are cause-specific net
survivors under the fitted model. Their interpretation uses proportional
hazards and independent external censoring.

At a failure time, let `w = exp(xβ)` and `U` be the negative log of the
survival factor. The implementation solves for `U` by equating
`sum(w / expm1(w * U))` over that time's failures to the sum of `w` over
its other at-risk spells. Same-time censors contribute to that risk sum.
The calculation uses logs of the relative risks and brackets the tied root.

The 87 Figure 19.1 values agree with independent R roots to `1.79e-14`
absolute error, and the 171 plotted vertices use those verified steps.
R's `survfit` direct survivor agrees with the independent roots to
`1.14e-10`. The previous predictions, cumulative-hazard CSV and Figure 19.2
retain their exact bytes. The final zero-profile survivors at 28 two-week
intervals are `0.6361694`, `0.00007455705` and `0.007092195`, in table order.

The [cause-specific Weibull example](weibull.md) covers the three
no-frailty Weibull columns in the same table. The [inverse-Gaussian frailty
example](weibull_frailty.md) covers its three Weibull frailty columns. The
[cause-specific exponential example](exponential.md) covers the first three
columns of Table 19.2. [Run all six specifications](exponential_risks.md)
from the original DTA for the full comparison, including the inactive
inverse-Gaussian block and the combined survivor functions.
