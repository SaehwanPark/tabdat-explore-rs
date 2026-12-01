# Chapter 21 whole-person exchangeable Gaussian GEE bootstrap

Implement the [P4-EXCH-BOOT](../../examples/mma21p1panel/gls_inventory.md)
resampling target with 500 native-stream draws on the original MOM panel.
The historical log shows 72 usable entries per coefficient after requesting
500. The original RNG and reason for that shortfall remain unresolved.

`bootstrap lnhr lnwg, model(gaussian_exchangeable_gee) cluster(id) reps(500) seed(10001)`
resamples the selected complete-case entities in first-seen order. Distinct
copies keep all their selected rows and separately contribute their group
moments. Each draw begins from its own pooled QR point and refits the exchangeable
Pearson correlation, Pearson scale and marginal coefficients. Preserve the
active dataset, current fit and named snapshots on success and failure.

Report the original and ordered replicate points, rho, scale, group draws,
replicate sample sizes, B−1 covariance and type-7 percentile 95% intervals.
A failed point fit aborts without omitting or redrawing a replicate. No time
key is used for exchangeable moments. Check all 500 MOM refits against an
independent dense R solve, all 266,000 draw positions against the Python
oracle, and cover unbalanced, repeated-copy, singular and read-only cases.
