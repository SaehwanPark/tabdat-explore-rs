# Propensity score balance

```text
psbalance treatment score covariates [, blocks(#) alpha(#) comsup detail]
```

Use `psbalance` before interpreting a comparison of treated and untreated
outcomes. Supply a probability from an assignment model or a numeric column
that is already on the probability scale.

```text
logit treated age education income
predict p, pr
psbalance treated p age education income
psbalance treated p age education income, comsup detail
```

The first call shows the full complete sample. The second drops controls
outside the treated score range and shows each within-block comparison.
[The NSW/PSID workflow](../../examples/mma25p2matching/README.md) includes
both calls, a second design and independent checks.

## Sample and state

Use at most 100,000 active rows and distinct numeric variables, including
1 to 32 covariates. Exclude any row with a missing or nonfinite value in
the request. In this joint complete sample, treatment must be exactly zero
or one, both arms must have at least two observations and scores must lie
in [0,1]. The input checks preserve the exact binary code and decimal
score bounds before floating-point calculations.

`comsup` keeps the closed interval from the smallest to the largest
treated score. A treated observation can have no nearby control. With
disjoint ranges every control may be excluded. Inspect observed counts
and report this loss. No outcome variable, refit or implicit estimation
sample enters the command. The data, current fit, stored estimates and
labels are preserved on success and failure.

## Intervals and tests

Start with `blocks(5)` equal widths on [0,1]. Specify an integer from 1 to
256. A score on a cutpoint enters the higher interval. The last includes 1.
For each occupied interval compare mean scores with the pooled t test
below. When its two-sided p-value is strictly below `alpha(0.005)`, split at
the midpoint and test the two children. The threshold must be strictly
between zero and one. The original grid determines all split points even
when the sample is restricted. Fail if the procedure would exceed 512
intervals, 32 successive subdivisions of one interval or numeric precision.

The same t test applies to each covariate once the score partition is
fixed. Use the treated mean minus the control mean. With group sizes `n1`
and `n0`, divide the sum of the two within-arm sums of squared deviations by
`df = n1 + n0 - 2`. Multiply this pooled variance by `1/n1 + 1/n0` and take
its square root for the standard error. Divide the difference by this SE
and compare the absolute statistic to the Student t distribution with
the stated df, using both tails. Missing arms, singletons and zero pooled
within-arm variation give unavailable tests. The block stays visible.
Even when both arms are constant, inspect the difference in their levels.

The compact output gives counts, score p-values or reasons, unavailable
covariate test counts and flagged names. `detail` includes group means,
differences, inference, distribution summaries and split history.
[CLI-v1 results](../reference/command-results.md#propensity-score-balance)
always include all diagnostics and row assignments.

These diagnostics condition on the supplied scores and observed blocks.
They use no multiplicity adjustment or correction for estimating the scores
and selecting the partitions. They cannot establish balance, adequate overlap,
absence of unobserved confounding or a causal effect. Check substantive
differences even when the test is unavailable or has little power.
