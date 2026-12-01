# Native Chapter 21 AR(1)-working Gaussian GEE

P4-AR1 in the [source inventory](../../examples/mma21p1panel/gls_inventory.md)
currently runs a SQL composition that retains pooled OLS. Add native
`xtgee lnhr lnwg, family(gaussian) link(identity) corr(ar1) id(id) time(year)`
with owned predictions and both normal-reference covariance reports.

Require a complete balanced panel on a shared grid of 2–10 consecutive finite
integer time values and the existing bounded numeric additive design with an
intercept. Align sorted time within group and preserve the original data order
in sample provenance, stored fitted means and active-row predictions. Use
Pearson RSS/N and adjacent within-group products divided by their count and
scale, starting at pooled QR and iterating weighted QR to a certified score.
Reject invalid dates, duplicate or incomplete group grids, rank failure,
singular correlation, invalid scale/covariance and nonconvergence. Preserve
previous estimation and data on failure.

Report working covariance and the native uncorrected group-score sandwich
with normal z/intervals and Wald chi-square. The P4 composition uses a distinct
G/(G−1) multiplier for historical comparison. Validate the full original MOM
sample, coefficients, rho, scale, covariances, inference and predictions against
an independent dense R reference. Cover signed rho and invalid time/group
layouts, and verify named reports, current-row prediction and serialization.
The separate B500 refit/bootstrap and mixed report remain tracked by the
inventory.

Implemented and tested through the native command, named reports and
current-row predictions. The [reproduction note](../../examples/mma21p1panel/native_ar1_gee.md)
records the original-sample and signed-correlation reference checks.
