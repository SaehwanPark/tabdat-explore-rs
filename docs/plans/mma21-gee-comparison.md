# Chapter 21 named Gaussian GEE comparison

Implement the coefficient and covariance-report portion of the
[P4-REPORT source block](../../examples/mma21p1panel/gls_inventory.md). On a
single guarded MOM panel, fit the four installed Gaussian working structures
and store both working and uncorrected entity-sandwich inference for each.
Present the eight named reports in two source-ordered tables. Export each fit's
marginal predictions and residuals in active row order.

Use the existing independent, exchangeable, AR(1) and period-standardized
unstructured estimators and immutable estimate-store semantics. Preserve the
method-specific scale and covariance tags. The native sandwich uses multiplier
one; the first three historical comparison compositions use G/(G−1). The
unstructured method is a period-standardized variant. Additional bootstrap
and historical parity requirements remain in the source inventory.

Validate the original cohort, every stored coefficient/SE and full covariance
matrix and all original prediction rows against independent dense R references.
Exercise guard failure, export collision and readability of both table formats.

The [comparison workflow](../../examples/mma21p1panel/gee_comparison.md)
records the native estimates and reproduction steps.
