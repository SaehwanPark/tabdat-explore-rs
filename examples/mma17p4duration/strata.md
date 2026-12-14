# Separate re-employment baselines by UI receipt

The [proportional hazards check](ph.md) on the Table 17.8 design flags
time variation in the unemployment insurance (UI) terms. This extension
lets recipients and nonrecipients have different baseline hazards for
a full-time exit. It asks whether the **replacement rate** is associated
with different exit hazards within each group.

## Reproduce the fit

Prepare [duration.csv](README.md#reproduce-the-original-analysis).
Use the original 3,343 spells including the 102 all-zero status records.
In a fresh directory containing the CSV, run

```sh
ex="$repo/examples/mma17p4duration"
bin="$repo/target/debug/tabdat-explore-rs"
"$bin" --json -f "$ex/strata.td" > strata.json
Rscript "$ex/strata_reference.R" duration.csv reference
python3 -B "$ex/check_strata.py" duration.csv strata.json stratified.csv reference
```

[The script](strata.td) fits the full design twice. The first fit uses
model-based covariance for `estat phtest`. The second uses independent
spell sandwich covariance for the contrasts below. To inspect a smaller
specification interactively, run

```text
use duration.csv
generate rr_ui = reprate * ui
stset spell, fail(censor1=1)
stcox reprate rr_ui age, strata(ui) kp
estat phtest, detail
predict expected, cumhaz
predict residual, martingale
```

The full model has 39 slopes. The `ui` main effect is absorbed by the
two unspecified baselines. The products `rr_ui` and `dr_ui` remain in
the design so the slopes on replacement and disregard rates can vary
by receipt. Risk sets never combine the two groups.

| UI receipt | Spells | Full-time exits | Distinct failure times |
| --- | ---: | ---: | ---: |
| No | 1,495 | 576 | 21 |
| Yes | 1,848 | 497 | 24 |

The maximized partial log likelihood is −7080.616817. With zero slopes
and the **same** stratified risk sets it is −7226.912030. Comparing this
likelihood to the unstratified partial likelihood would use different
denominators.

## Interpret the rate comparisons

For an increase of 0.1 in the replacement rate with other characteristics
held fixed, the log hazard change is 0.1 b_reprate for nonrecipients and
0.1 (b_reprate + b_rr_ui) for recipients.

```text
lincom 0.1 * reprate, hr
lincom 0.1 * reprate + 0.1 * rr_ui, hr
test rr_ui dr_ui
```

| Within-group comparison | Fitted hazard ratio | Robust 95% interval |
| --- | ---: | ---: |
| Nonrecipients | 1.044965 | 0.940439 to 1.161107 |
| Recipients | 1.147265 | 1.024775 to 1.284397 |

One interval excludes one. This alone does not establish a difference
between groups. The two-df Wald test of both interaction terms gives
χ² = 3.181845 and p = 0.203738. The model no longer supplies a single
hazard ratio for going from nonreceipt to receipt. The associations are
observational and cause-specific.

**Time variation remains.** The global score test with analysis time
gives χ²(39) = 63.21066, p = 0.008398. The log, rank and Kaplan–Meier
transforms also reject at 5%. Allowing the baseline to vary by UI status
has not established that all remaining slopes are constant. Treat these
estimates as summaries under the specified model. This diagnostic
follow-up uses the same data as the initial check.

## Computation and verification

With [stratified Cox regression](https://www.stata.com/manuals/ststcox.pdf),
the model is h(t | X,g) = h₀g(t) exp(Xβ). Add the separate partial log
likelihoods, scores and information matrices before each Newton update.
Center predictors within each group and use a common RMS scale for each
column. Each reported baseline is evaluated at that group's retained
means, including dummy means. The product-limit fit and ties are local
too. The score tests transform time over the pooled sample, then use
within-stratum residuals and information. The sandwich aggregates each
cluster's scores across all its risk intervals, even across strata.

The [R reference](strata_reference.R) uses R 4.6.2 with survival 3.8.12
[coxph](https://stat.ethz.ch/R-manual/R-devel/library/survival/html/coxph.html),
`cox.zph` and direct enumeration of risks, Breslow jumps, KP roots and
martingale scores. [The audit](check_strata.py) checks membership and
row order, 45 stratum-specific knots, both complete 39 by 39 covariance
matrices, coefficients, intervals, joint tests, four score reports and
six predictions per spell. Across 31,269 numeric comparisons, maximum
error divided by 1 + |reference| was 3.67e-10 or less. The tolerance
of 1e-8 allows for independent Newton stopping and root finding. Tail
probabilities have an additional relative tolerance of 1e-7 with a
1e-300 denominator floor because small differences in joint statistics
can amplify in the tails. Maximum relative tail error was below 1.12e-8.
See [changing strata](../heart-cox/README.md#strata-that-change-within-a-subject)
for a clustered check.

To reproduce a failure, add `ui` as a slope to the full fit. No variation
within its own stratum is possible. A failed fit clears stale estimates.
For prediction, an unseen key fails before any column is published.
A missing or nonfinite key produces NULL for that row. `xb` alone needs
no stratum key.
