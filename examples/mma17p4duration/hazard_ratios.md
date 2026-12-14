# Re-employment hazard ratios for MMA Table 17.9

The [author program](https://cameron.econ.ucdavis.edu/mmabook/mma17p4duration.do)
fits four models on the same 3,343 spells in `ema1996.dta`. Each uses 40
predictors, 1,073 observed full-time exits, 2,270 censored spells and a
robust covariance. See [preparation](README.md#reproduce-the-original-analysis)
for the status codes, source files and CSV conversion. The
[Cox score tests](ph.md) find evidence against constant coefficients.
Interpret the fitted ratios with this limitation in mind.

## Run all four models

From a directory containing `duration.csv`, with `repo` set to the absolute
repository path after `cargo build --locked`, run

```sh
ex="$repo/examples/mma17p4duration"
bin="$repo/target/debug/tabdat-explore-rs"
"$bin" --text -f "$ex/hazard_ratios.td"
"$bin" --json -f "$ex/hazard_ratios.td" > hr.json
```

The [script](hazard_ratios.td) checks the source variables and spell
identifiers, constructs the two UI products, declares the time and
event and fits all four models. To try a smaller design, run

```text
use duration.csv
stset spell, fail(censor1=1)
streg reprate ui age, dist(weibull) robust hr
stcox reprate ui age, robust hr
predict index, xb
```

Specify `hr` to display hazard ratios. Omit it or use `nohr` for
coefficients. The authors' Stata commands default to ratios.
Both TabDat reports share the same stored model. JSON keeps the original
coefficient vector and covariance, adding `hazard_ratios` only on request.
`predict` uses the fitted model in either case.

## Read a row

For a one-unit increase in one predictor at fixed other columns, the
hazard ratio is exp(b). The delta-method SE equals exp(b) times SE(b).
The two-sided z test uses b divided by SE(b), testing a ratio of one.
The 95% limits are the exponentials of the log-coefficient limits, so
they can be asymmetric around the ratio. These are the
[Stata reporting conventions](https://www.stata.com/support/faqs/statistics/delta-rule/).
Each representable result is reported independently. An unavailable
number appears as `NA` in text and `null` in JSON. Intercepts, shape
parameters and frailty variance stay out of the ratio table. With
unshared inverse-Gaussian frailty the slope ratios condition on a fixed
frailty value. Marginal hazards can have time-dependent ratios.

In the full design, the UI row compares UI receipt at zero replacement
and disregard rates. Holding those rates at r and d instead requires
`exp(b_ui + r b_rr_ui + d b_dr_ui)`. The displayed UI interval alone
applies at r = d = 0. Multiplying interval endpoints for three coefficients
would ignore their covariance. Use a [profile contrast](ui_contrasts.md)
to obtain the ratio and interval at a specified pair of rates.

| Model | UI ratio at r = d = 0 | 95% lower | 95% upper |
| --- | ---: | ---: | ---: |
| [Exponential](native_exponential.md) | 0.240614 | 0.147584 | 0.392287 |
| [Weibull](weibull.md) | 0.224010 | 0.133529 | 0.375800 |
| [Gompertz](gompertz.md) | 0.239703 | 0.146610 | 0.391908 |
| [Cox with Breslow ties](cox.md) | 0.267745 | 0.168167 | 0.426288 |

The comparison concerns the full-time cause-specific hazard. The fitted
associations do not identify a causal effect or the probability of a
full-time job by a fixed date.

## Verify the author output

With the original DTA, program and log in the same directory, regenerate
the four independent R references in new subdirectories. Run the audit
with Python 3.10 or later. Neither tool is needed to run the application.

```sh
Rscript "$ex/reference.R" duration.csv exponential ema1996.dta
Rscript "$ex/weibull_reference.R" duration.csv weibull ema1996.dta
Rscript "$ex/gompertz_reference.R" duration.csv gompertz ema1996.dta
Rscript "$ex/cox_reference.R" duration.csv cox ema1996.dta
python3 -B "$ex/check_hazard_ratios.py" hr.json .
```

The [audit](check_hazard_ratios.py) checks source hashes, sample indices,
predictor order and six numbers per slope for all four fits. The R 4.6.2
references use survival 3.8.12 for the exponential, Weibull and Cox fits
and a profiled likelihood for Gompertz. All 960 comparisons passed. The
largest absolute difference divided by one plus the absolute reference
was below 1.16e-11. Positive quantities use a 1e-300 floor and 1e-8
relative tolerance. Signed z values allow an additional 1e-9 absolute
error for near-zero estimates from independent optimizers.

All 960 cells also agree with the
[May 2005 log](https://cameron.econ.ucdavis.edu/mmabook/mma17p4duration.txt)
within half of the last displayed digit. The authors flag differences
between the test statistics in that output and the printed book. This
audit validates the four program tables. The book discrepancy remains
open. A separate 400-spell control checks all 960 values and both CLI
displays without redistributing the source data.
