# Comparing insurance receipt at fixed rates

The [Table 17.9 model](hazard_ratios.md) contains three UI terms. This
additional comparison asks how the full-time exit hazard changes between
two profiles with the same replacement rate r = 0.5 and disregard rate
d = 0.1. Other covariates are fixed. The two rate values are rounded
sample medians. Within 1e-6 of both values, the original sample has
77 nonrecipients and 64 recipients. No record has both rates zero.
All four fits retain 3,343 spells and 1,073 full-time exits. This is an
observational extension of the author analysis.
The [Cox score tests](ph.md) flag time variation in the UI terms.
The fitted comparison summarizes the constant-slope model and may
miss changes in the association across unemployment durations.

Run [the script](ui_contrasts.td) from a directory containing the
[prepared duration CSV](README.md#reproduce-the-original-analysis).

```sh
ex="$repo/examples/mma17p4duration"
bin="$repo/target/debug/tabdat-explore-rs"
"$bin" --text -f "$ex/ui_contrasts.td"
"$bin" --json -f "$ex/ui_contrasts.td" > ui.json
```

## Interpret the comparison

After each fit the script runs

```text
lincom ui + 0.5 * rr_ui + 0.1 * dr_ui, hr
test rr_ui dr_ui
test ui rr_ui dr_ui
```

The log ratio is L = b_ui + 0.5 b_rr_ui + 0.1 b_dr_ui. For the matching
weight vector c and full covariance V, SE(L) = sqrt(c' V c). In the
exponential fit this is 0.078889. Keeping only the diagonal would give
0.407639. The ratio exp(L) has delta SE exp(L) SE(L). Exponentiate the
normal 95% limits of L to get the ratio interval. The two-sided z test
uses L = 0, equivalent to HR = 1.

| Model | Hazard ratio | 95% lower | 95% upper | Joint interaction p |
| --- | ---: | ---: | ---: | ---: |
| Exponential | 0.382253 | 0.327492 | 0.446171 | 0.240053 |
| Weibull | 0.361195 | 0.306119 | 0.426180 | 0.254451 |
| Gompertz | 0.380980 | 0.325927 | 0.445331 | 0.242336 |
| Cox, Breslow ties | 0.412256 | 0.356326 | 0.476966 | 0.253718 |

At these rates all four models associate UI receipt with a lower
cause-specific full-time exit hazard. These ratios do not measure a
causal change or a cumulative job-finding probability. The two-degree
Wald test asks whether the two interactions are jointly zero. The
three-degree test also includes the UI main effect. The table reports
the first test. The script and audit include both.

## Other contrasts and failure cases

`lincom` without `hr` and `test` use the fitted parameter coordinates.
For example, `lincom lnshape` uses the log Weibull shape and `test gamma`
tests the exponential limit of Gompertz. With inverse-Gaussian frailty
`lnfrailty` is the log variance. Zero on this log scale means unit
variance. A test for absence of frailty involves a boundary and falls
outside these Wald tests.

`hr` requires nonzero slope weights with zero offset, intercept and
ancillary weights. With frailty, compare conditional hazards at the same
frailty value. Each positive-scale quantity can be unavailable independently.
Zero sampling variance, rank-deficient restrictions, unknown parameters
and unsupported models fail without changing data or the fitted model.
With clustered scores request fewer restrictions than retained groups.

## Independent checks

Use the [four R reference directories](hazard_ratios.md#verify-the-author-output)
and choose a fresh output name.

```sh
Rscript "$ex/ui_contrasts.R" . expected_ui.csv
python3 -B "$ex/check_ui_contrasts.py" ui.json expected_ui.csv
```

[Base R](ui_contrasts.R) applies the profile weights to the four
independent fits and solves the two restriction systems. The
[checker](check_ui_contrasts.py) verifies sample positions, predictor
order, reference distributions, 40 contrast quantities and 16 Wald
statistics and upper tails. As for the underlying fits, allow 1e-8
relative error plus 1e-9 absolute error for independent optimization.
For p-values the absolute floor is 1e-300 to detect lost tails. A separate
400-spell fixture is generated with the same R script and `--fixture`.
R and Python are development tools.
