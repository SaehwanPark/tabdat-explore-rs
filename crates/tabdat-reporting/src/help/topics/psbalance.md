# psbalance

`psbalance treatment score covariates [, blocks(#) alpha(#) comsup detail]`

Check treatment-group differences within strata of a supplied probability.
For example, after `logit treated age education` and `predict p, pr`, run
`psbalance treated p age education, comsup detail`. The data, current fit
and named estimates stay intact.

Use distinct numeric variables, 1 to 32 covariates and at most 100,000 active
rows. The joint finite sample must contain at least two treated (exactly 1)
and two controls (exactly 0), with scores in [0,1]. `comsup` restricts that
sample to the closed range of treated scores. Check for one-arm blocks even
after this restriction.

`blocks(5)` starts five equal intervals on [0,1] (allowed 1 to 256).
Cutpoints belong to the higher block and 1 belongs to the last. Split a block
at its midpoint while a pooled two-sided t test of its mean scores gives
p < `alpha(0.005)` (allowed 0 < alpha < 1). More than 512 final intervals
or 32 splits along one path fails. Empty intervals retain their numbers.

The same test compares covariates in each occupied block. Differences are
treated minus control. A missing arm, fewer than two per arm or zero pooled
within-arm variation leaves the test unavailable. `detail` shows means, SEs,
statistics, degrees of freedom and p-values. JSON always includes these,
the split history, ordered complete row indices (zero-based), final block
numbers (one-based, null outside support), and score summaries with type 2
percentiles, sample variance and standardized population moments.

Check the actual differences, sparse groups and overlap. These are descriptive
tests on the selected sample with fixed scores and no multiplicity adjustment.
Failure to reject does not establish balance or causal identification.
