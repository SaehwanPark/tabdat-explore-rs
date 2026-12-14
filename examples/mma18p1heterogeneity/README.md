# Chapter 18 Cox–Snell residual diagnostics

Figures 18.2, 18.4 and 18.5 assess the exponential, ordinary Weibull and
Weibull inverse-Gaussian frailty models, respectively. Each model uses the
same 3,343 displaced-worker spells, 1,073 full-time re-employment events,
40 predictors and an intercept. The workflow keeps the original spell
event status for the residual survival calculation.
[Author program](https://cameron.econ.ucdavis.edu/mmabook/mma18p1heterogeneity.do)

The Cox–Snell residual of a spell is its fitted cumulative hazard. The
exponential fit uses the fixed-offset Poisson mean. The ordinary Weibull
and frailty fits use `predict ..., cumhaz`. The frailty fit evaluates the
marginal survivor, as the logged Stata prediction does. At each distinct
residual, all spells with the same value share a risk set. Censors leave that
set after the failures at that value contribute to Kaplan–Meier. The plot
compares the negative log Kaplan–Meier survivor against the unit-slope
reference. At a terminal failure with zero survivor, the CSV records zero
survival and an empty cumulative hazard. The plot ends at the last finite
height. The plots provide a graphical fit diagnostic.
[Author log](https://cameron.econ.ucdavis.edu/mmabook/mma18p1heterogeneity.txt)
[Stata prediction formulas](https://www.stata.com/manuals13/ststregpostestimation.pdf)

| Figure | Model | Largest residual | Final negative log survivor |
| --- | --- | ---: | ---: |
| 18.2 | Exponential | 5.218098 | 3.155745 |
| 18.4 | Weibull | 6.283261 | 3.079953 |
| 18.5 | Weibull with inverse-Gaussian frailty | 5.044588 | 3.015750 |

## Run

Prepare `duration.csv` with the [Chapter 17 converter](../mma17p4duration/prepare.R).
Run the script from a fresh directory holding that file.

```sh
tabdat-explore-rs --text -f /path/to/examples/mma18p1heterogeneity/diagnostics.td
```

`cox_snell_residuals.csv` retains source key order and all three residuals.
`cox_snell_curves.csv` reports each risk set, failures and censors, survivor,
and cumulative hazard ordered by model and residual. The script also exports
`figure_18_2.svg`, `figure_18_4.svg` and `figure_18_5.svg`.

Download `ema1996.dta`, `mma18p1heterogeneity.do` and
`mma18p1heterogeneity.txt` into one directory. From the repository root,
run the audit with R `foreign` and `survival` installed.

```sh
python3 examples/mma18p1heterogeneity/verify_diagnostics.py \
  target/debug/tabdat-explore-rs /path/to/author-files /path/to/fresh-output
```

The audit checks 10,029 independently fitted R residuals, 10,029 exact-tie
Kaplan–Meier risk rows and 12,888 SVG vertices. All 48 supported compact
table fields and all three logged maximum residuals match the author's
printed precision. JSON and text produce byte-identical CSVs and SVGs.
Synthetic controls cover tied events and censors, terminal zero survival,
invalid residuals, and preservation of an occupied output. The
[exponential-gamma workflow](exponential_gamma.md) separately covers
Figure 18.3 and its Table 18.1 column. For [Tables 18.1 and 18.2](duration_models.md)
start with the original Stata data and compare all four specifications,
including the omitted exponential inverse-Gaussian fit.
