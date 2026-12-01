# Chapter 19 cause-specific Cox regressions

This workflow reproduces the three Cox columns of the author program for
§19.5, Table 19.3, and the zero-covariate cumulative hazards in Figure 19.2.
It uses the full 40-predictor design, including `stateur` from `ema1996.dta`.
The same analysis admits all 3,343 displaced-worker spells for each cause.
[Author program](https://cameron.econ.ucdavis.edu/mmabook/mma19p1comprisks.do)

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
predictions, the three zero-covariate baseline series, and their step plot.
Every artifact uses a fresh path. Each completed artifact persists if a later
output path is occupied.

Figure 19.2 evaluates the Breslow increments at the all-zero reference,
including zero for the indicator variables. The graph shows cumulative hazard
increments and censor-only holds. The author program notes that its estimates
differ slightly from the printed table. The verification uses the program and its log. Figure
19.1 uses the Kalbfleisch–Prentice baseline survivor, which requires a separate
calculation.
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
