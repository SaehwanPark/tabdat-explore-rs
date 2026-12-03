# Dynamic-panel system GMM

Combine a first-difference equation and a level equation per unit. The
level moments require an additional initial-condition restriction.
Instrument lagged outcome levels with the corresponding lagged first
difference. A covariate used as its own instrument in the level
equation requires orthogonality to both the unit effect and the
idiosyncratic disturbance.

The EmplUK reference uses `plm::pgmm` with a `"GI"` first-step metric.
This weights the first-difference block with the adjacent-period
difference covariance and the level block with identity, with zero
cross-block weight. The second step uses the outer products of complete
stacked moments by firm. Keep the equation kind explicit throughout
sample construction, residual reporting and diagnostics.

Run `Rscript examples/arellano-bond/reference_system.R new-output` to
produce the 1,031 original level records and the reference outputs.
The runnable benchmark keeps 751 differences and 891 level equations
with seven instruments. It also checks the first-step estimate against
a direct dense reconstruction of the unit weights.

[Blundell and Bond (1998)](https://doi.org/10.1016/S0304-4076%2898%2900009-8)
