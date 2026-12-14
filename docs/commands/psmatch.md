# Comparing matched outcomes

```text
psmatch outcome treatment score, {nearest [ties(all|first)] | radius(#) [fallback(nearest) [ties(all|first)]] | kernel(#) | strata(#) [alpha(#)]} [comsup detail]
```

Compare outcomes across two groups using a supplied probability of treatment.
Inspect the score distribution and covariate differences first with
[`psbalance`](psbalance.md). For example, with numeric `earnings`, a binary
`treated` variable and pretreatment predictors, try

```text
logit treated age education income
predict p, pr
psbalance treated p age education income, comsup
psmatch earnings treated p, nearest comsup
psmatch earnings treated p, radius(0.01) comsup detail
psmatch earnings treated p, radius(0.01) fallback(nearest) ties(first)
psmatch earnings treated p, kernel(0.06) comsup
psmatch earnings treated p, strata(5) alpha(0.005) comsup
```

The [NSW/PSID example](../../examples/mma25p2matching/matching.md)
compares methods and shows why the control weighting rule matters.
[Choosing the grid sample](../../examples/mma25p2matching/printed.md)
shows how to learn the cuts on just the treated score range, keeping the
original fitted probabilities.

## Selection and assignment

Use distinct numeric outcome, treatment and score columns. Drop any row
missing or nonfinite on these three columns. Treatment must be exactly zero
or one and scores must lie in [0,1] on that sample. Require two or more
complete observations per arm. The command has no implicit dependence
on the retained fit. Include any desired sample restriction explicitly
in the data before computing scores. An outcome missing after fitting the
assignment model can change the matching sample.

`comsup` restricts controls to the closed range of complete treated scores.
There is no restriction by default. Report people outside the selected
range separately from selected people without a match. The latter have
zero analysis weight. With no matched treated people the comparison fails.

Each matched treated person contributes equal mass. Controls may be reused.
Within each treated person's set, apply the following rule.

| Method | Partners and weights |
| --- | --- |
| `nearest` | All controls at the minimum absolute distance, sharing weight equally. This includes exact ties between distinct scores on opposite sides. |
| `radius(r)` | Equal shares among controls at distance strictly less than r, with 0 < r ≤ 1. |
| `radius(r) fallback(nearest)` | Keep the strict radius. Where it is empty, use the nearest eligible controls with replacement. Even a distance equal to r triggers fallback when no control is closer. |
| `kernel(h)` | All selected controls with row-normalized Gaussian weights proportional to `exp(-0.5 * (distance/h)^2)`, where h is finite and positive. |
| `strata(k)` | Equal shares among the controls in the same block. Fit the adaptive [score partition](psbalance.md#intervals-and-tests) on the complete sample **before** applying `comsup`. Use 1 to 256 initial blocks. `alpha` defaults to 0.005 and applies only here. |

### Empty neighborhoods and nearest ties

Ordinary `radius(r)` gives zero weight to a trainee with no control
strictly inside r. Add `fallback(nearest)` to retain that trainee with
the closest eligible controls. `comsup` always applies first, so the
fallback cannot recover a control outside the selected score range.
An empty control pool fails. Check the reported fallback count. A
narrow radius can leave most of the cohort relying on more distant
neighbors.

With `nearest` or `fallback(nearest)`, `ties(all)` is the default.
`ties(first)` selects the first control at the exact minimum in active
row order. Sort on a stable key for reproducibility. A different order
can change both the outcome and the concentration of control weights.
All controls strictly inside a nonempty radius contribute under either
tie rule. The [study comparison](../../examples/mma25p2matching/study.md)
shows how closest ties affect distinct control counts even with identical
outcomes. Fallback and `ties()` apply only to `psmatch` on supplied scores.

The primary result subtracts the mean of the treated people's matched
control means from their observed mean. Equivalently, sum each control's
within-person shares over treated people and divide by the number matched.
For radius matching, a second result retains the same treated mean but
weights each control by its raw number of links divided by total links.
That comparison gives more control-side weight to neighborhoods with more
eligible controls. Its sign can differ from the primary result.

## Weight concentration and uncertainty

The two arms each have total weight one. If the normalized control shares
are `w`, effective controls equal `1/sum(w²)`. Compare that number with
the distinct controls and inspect the largest share. These describe
concentration, without adjusting for differences in outcomes.

For nearest and radius matching the fixed-weight SE is the square root
of `s1²/n1 + s0² * sum(w²)`. Use sample variances on the matched treated
people and the distinct matched controls. For stratification compute the
within-block variance `s1b²/n1b + s0b²/n0b`, sum it weighted by squared
matched treated fractions ` (n1b/n1)² ` and take the square root. Omit
one-arm blocks. A singleton arm in any contributing variance leaves the
SE unavailable. A zero SE leaves the descriptive difference/SE unavailable.
The kernel result has no SE.

These are independent-outcome working diagnostics. They condition on
scores, support, matches and weights and omit uncertainty from estimating
the assignment model. They supply no test or confidence interval. Causal
interpretation requires an identification strategy and checks of overlap
and confounding. The ordinary bootstrap is generally invalid for
fixed-neighbor matching [as shown by Abadie and Imbens](https://www.nber.org/papers/t0325).

## Limits and state

The limits are 100,000 candidate rows and 5,000,000 selected
treated-control pairs before matching. Nearest and radius reports can
store up to 200,000 links. A split limit, underflow of a positive kernel
weight or an unrepresentable statistic fails explicitly. No partial
report is published. Success and failure preserve data, named tables,
labels, current fit and named estimates. `detail` adds one-based active
row numbers to the terminal report. [CLI-v1](../reference/command-results.md#matched-outcome-comparisons)
always includes the ordered unit records and zero-based mapping.

## IID resampling

`bootstrap y treatment xvars, model(psmatch) seed(integer) [reps(200)] [nearest] [radii(values)] [kernel(h)] [strata(K) [alpha(p)]] [comsup]`

Choose one or more methods. Use one to five distinct whitespace-separated radii
in (0,1], positive Gaussian bandwidth, 1..256 initial blocks and 0 < alpha < 1
(default 0.005). The treatment must be exactly 0 or 1 on the joint finite
sample. Supply 1..16 numeric predictors for the assignment logit with intercept.
Draw complete rows with replacement, sharing the ordered draws across methods.

Nearest, strict radius and Gaussian kernel reuse one refit per draw. Strata
carry the original fitted probabilities and original full-sample adaptive block
IDs with each copy. In both cases comsup reselects controls in the inclusive
draw-specific treated range. The tie, reuse and weighting rules above apply.
Only radius also reports the raw control-pair frequency comparison.

Report the original, draw mean, bias, B-1 sample SD, original/SD when defined,
and empirical type 7 percentiles. These are descriptive. In particular, the
usual IID bootstrap can fail for fixed-neighbor matching. No p-values or
confidence intervals are supplied. JSON includes zero-based complete-sample
draw indices, assignment diagnostics and matched counts in method order.

Use 2..500 draws. Limits include 100000 input rows, 20000 complete cases,
N*(B+1) <= 4000000, N*(B+1)*(predictors+1)^2 <= 1000000000 and 3000000000
treated-control candidate pairs before support across samples and methods.
The psmatch limits apply per method and sample. A failed replication aborts
with its one-based number. There are no retries, discarded draws or changes
to data or estimates.

`bootstrap earnings treated age educ, model(psmatch) seed(10101) kernel(0.06) strata(5) comsup`

[Run the MMA 25.6 audit](../../examples/mma25p2matching/bootstrap.md) and
inspect the [JSON fields](../reference/command-results.md#resampled-matching-comparisons).
