# psmatch

`psmatch outcome treatment score, {nearest [ties(all|first)] | radius(#) [fallback(nearest) [ties(all|first)]] | kernel(#) | strata(#) [alpha(#)]} [comsup detail]`

Compare observed outcomes with controls matched on a supplied probability.
For example, run `logit treated age education`, `predict p, pr` and
`psbalance treated p age education, comsup`. Then try
`psmatch earnings treated p, nearest comsup` or
`psmatch earnings treated p, radius(0.01) comsup detail`.

Choose one method. Controls may be reused. Each matched treated unit
has equal weight in the primary contrast.

- `nearest` averages all controls at the minimum absolute distance,
  including ties on opposite sides.
- `radius(r)` averages controls strictly closer than r (0 < r <= 1).
  A second result weights controls by raw pair frequency. This can
  change the target and even the sign.
- `radius(r) fallback(nearest)` keeps the same strict radius. Where
  that set is empty, use the closest eligible controls. The report
  shows how many treated people use the fallback.
- `ties(all)` splits exact nearest ties equally by default. With
  `nearest` or `fallback(nearest)`, use `ties(first)` for the first
  tied control in active row order. This is order-sensitive. Both
  rules keep every partner strictly inside a nonempty radius.
- `kernel(h)` uses normalized Gaussian weights for each treated unit
  with bandwidth h > 0. Unrepresentable weights fail.
- `strata(k)` learns the `psbalance` grid on the complete sample with
  k initial blocks (1 to 256) and `alpha(0.005)` before restricting
  support. Compare within blocks with both arms.

Use distinct numeric outcome, exact 0/1 treatment and score in [0,1].
Exclude rows missing or nonfinite on any of these fields. At least two
per arm must be complete. `comsup` selects the inclusive treated score
range. Unmatched people receive zero weight. No matches fails. Limits
are 100,000 active rows, 5,000,000 candidate pairs after restriction
and 200,000 stored links for nearest or radius matching.

`detail` adds row-level weights, partner counts and matched means.
JSON always includes these, statuses and ordered sample indices. Current
data and estimates stay intact. Fallback and first-row tie selection
apply to supplied scores only. The matching bootstrap does not accept them.
The fixed-weight SE and descriptive
ratio ignore estimation of scores and selection. A contributing singleton
arm or kernel matching leaves the SE unavailable. No p-values, confidence
intervals or causal claims follow from this diagnostic.
