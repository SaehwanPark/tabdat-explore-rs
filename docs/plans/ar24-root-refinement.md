# Refine robust AR boundaries near zero in scaled coordinates

The release workspace regression for the secondary 24-instrument one-way
CR1 design rejects a boundary root after bisection. Verify the cause at the
root solver, then recover the two independently bracketed confidence bounds
while retaining the existing residual and ambiguity checks. Recheck shared
scalar and projection boundaries and the independently validated neighboring
AR designs.

## Observed regression and fix

An absolute width cutoff in the unit interval could return a bracket midpoint
whose residual was still large relative to the polynomial terms at a small
scaled root. Bisection now retains both bracket residuals and chooses the
smaller after reaching adjacent floating-point endpoints or the iteration
limit. The residual, simple-root, region-sign and direct Wald checks keep
their existing thresholds.

The secondary CR1 fixture returns `[1.2031956849880285, 1.2133360218803717]`
through the packaged CLI. The larger endpoint difference from the independent
R bracket is `1.62e-13`. All four q=24 design/covariance combinations pass
the unchanged release reference test. The focused small-root regression, 36
IV confidence unit tests, 12 adjacent stats tests, five packaged CLI cases
and current workspace doctest compilation pass.

The unchanged q=23 and q=25 release reference tests also pass all of their
HC1 and CR1 designs. The two tests ran serially in 489.47 seconds.
