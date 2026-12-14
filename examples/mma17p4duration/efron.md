# Sensitivity to tied re-employment times

All 1,073 full-time exits in the [Table 17.8 Cox analysis](cox.md)
occur at 24 distinct two-week times. Every time has at least two exits.
The first interval alone has 294. How much does the handling of ties
change the comparison of unemployment insurance (UI) recipients and
nonrecipients?

## Make the comparison

The author analysis uses the default Breslow approximation. To choose
the [Efron alternative](https://www.stata.com/manuals/ststcox.pdf), add
`efron` to either form of `stcox`. These are approximations to a
continuous-time model with grouped observations. The order of events
inside a two-week interval is unknown. If time itself is discrete,
[fit conditional failure odds](exactp.md) with `exactp`.

```text
use duration.csv
stset spell, fail(censor1=1)
stcox reprate ui age, efron
estat phtest, detail
predict h, cumhaz
predict m, martingale
```

[The full script](efron.td) uses the original 3,343 spells, 40 predictors
and the same 102 all-zero status records as the [rate comparison](ui_contrasts.md).
Run it in a fresh directory with the [prepared CSV](README.md#reproduce-the-original-analysis).

```sh
ex="$repo/examples/mma17p4duration"
bin="$repo/target/debug/tabdat-explore-rs"
"$bin" --json -f "$ex/efron.td" > efron.json
Rscript "$ex/strata_reference.R" duration.csv reference efron
python3 -B "$ex/check_strata.py" duration.csv efron.json efron.csv reference efron
```

The first fit uses model-based covariance for [PH tests](ph.md). The
second uses the full independent-spell sandwich with multiplier N/(N−1)
for the comparison at replacement rate 0.5 and disregard rate 0.1.
It uses `lincom ui + 0.5 * rr_ui + 0.1 * dr_ui, hr`.

| Handling of ties | Fitted UI hazard ratio | Robust 95% interval | PH χ²(40) for analysis time |
| --- | ---: | ---: | ---: |
| Breslow | 0.412256 | 0.356326 to 0.476966 | 124.232850 |
| Efron | 0.393623 | 0.337564 to 0.458993 | 140.0352 |

Both fits associate UI receipt with a lower full-time exit hazard at
the chosen rates. Both reject constant coefficients at 1%. A single
ratio can obscure changes over time. This sensitivity check does not
establish either a causal UI effect or time-invariant associations. It is an
extension to the printed results.

## Why the residual is different

At a time with d failures, let R be the sum of relative risks for all
at risk and D the sum among the failures. Breslow uses d/R as its jump.
Efron uses the sum of 1/(R − jD/d) for j from 0 through d−1.
Each substep uses matching first and second risk moments. Center the
score of a failing row on the average of those substep means.

`hazjump`, `cumhaz` and `survival` use the [full curve increments](https://stat.ethz.ch/R-manual/R-devel/library/survival/html/survfit.coxph.html)
for any profile. `martingale` subtracts an event-specific expected
count from the current event. As in the [R survival residual calculation](https://github.com/therneau/survival/blob/master/src/coxmart.c),
multiply each substep at the row's tied failure by its remaining share
1 − j/d. A censor at that same time receives every substep in full.
Earlier events in the risk interval retain their full increments.

For two failures among five equally weighted rows the full jump is
1/5 + 1/4 = 0.45. A failing row has expected count 1/5 + (1/2)/4 = 0.325,
so its residual is 0.675. A row censored there has residual −0.45.
On the full UI sample the sum of full cumulative hazards is 1,133.6272.
Effective expected counts sum to 1,073 and the fitted residuals sum
to zero within 1e-12.

`kp` continues to solve the product-limit equation with the fitted
coefficients. With no predictors it gives Kaplan–Meier. For pointwise
uncertainty without predictors or sandwich covariance, the Efron
cumulative hazard uses reciprocal risk counts 1/Y through 1/(Y−d+1).
Its variance adds their squares. The KP interval still uses Greenwood.

## Checks and limits

[R survival 3.8.12](https://stat.ethz.ch/R-manual/R-devel/library/survival/html/coxph.html)
and [explicit substep risk matrices](strata_reference.R) supply the
reference for point estimates, model-based and robust covariance, all
four time transforms, contrasts and six prediction columns. The
[audit](check_strata.py) checks row membership and order. It uses the
[same tolerances](strata.md#computation-and-verification) for optimizer,
product-limit root and tail errors. The largest scaled error among
31,251 comparisons was below 3.42e-13. Maximum relative tail error was
below 1.69e-11. The [Stanford extension](../heart-cox/README.md#efron-ties-with-changing-strata)
also checks changing strata and clustered scores.

Use `stcox reprate ui age, breslow efron` to check conflicting options.
The parser rejects the command and preserves any prior fit. Exact
conditional ties, interval censoring and observation weights remain
outside this workflow.
