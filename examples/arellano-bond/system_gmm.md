# Blundell–Bond system GMM

The EmplUK benchmark fits a dynamic employment model with one outcome lag
and log wage. The system combines 751 first-difference equations and 891
level equations from 1,031 original observations across 140 firms.

```sh
cargo build --locked --bin tabdat-explore-rs
python3 examples/arellano-bond/verify_system.py \
  target/debug/tabdat-explore-rs empluk-system-audit
```

The audit uses R with `plm` and creates the output directory. In that
directory, run the generated example interactively or as a script.

```text
use empluk.csv
xtabond y wage, id(firm) time(year) maxlag(5) collapse system twostep robust
estat abond
estat overid
predict fitted_change, xb
predict difference_residual, residuals
```

The level equation uses the lagged outcome and current covariates.
The additional moment conditions require orthogonality between lagged
outcome changes and the unit effect. Lag-one differences also instrument
the level terms declared as predetermined or endogenous, under the
corresponding additional orthogonality conditions. A strictly exogenous
covariate instruments itself in levels, which requires orthogonality to
both the unit effect and the idiosyncratic disturbance. Instruments in the
difference block use the lag and timing rules of difference GMM.

The first step uses the inverse of the sum of the unit `Z'HZ` matrices.
Each working metric `H` has the adjacent-period first-difference covariance
and a separate identity level block, the `"GI"` choice in `plm::pgmm`.
The second-step weight uses the outer products of complete stacked moments
by unit. The first-step covariance uses the unit sandwich. The two-step
options report inverse-information or Windmeijer-corrected covariance.
The overidentified two-step fit reports Hansen J. The AR(1) and AR(2)
moments use difference residual pairs at exact periods and the variance
correction uses the fitted system's full unit moments.

A level equation requires the observed level outcome, its exact model
lags and current covariates. Missing history for a level instrument
sets its entry to zero. `timeeffects` uses one common level effect per
retained period and the corresponding indicator difference in the
difference design. The fit's JSON includes two source-ordered equation
arrays, including structural level fitted values and residuals.
The `predict` commands above materialize differences.

The audit checks all 11,494 instrument entries against their exact keys and
recomputes the first-step weight independently. R/plm provides the fit and
covariances for three modes, all 1,642 fitted rows, the Hansen statistic and
the eight-period extension. A dense R reconstruction checks the system
AR(1) and AR(2) variance formulas for each mode. Numeric comparisons use
absolute tolerance 5e-10 and relative tolerance 5e-9. For the specification
above, the two-step lag coefficient is 1.363735, the wage coefficient is
−0.125954 and Hansen J is 15.933802 with five degrees of freedom
(p = 0.007036).

[Blundell and Bond (1998)](https://doi.org/10.1016/S0304-4076%2898%2900009-8) ·
[plm reference manual](https://cran.r-project.org/web/packages/plm/refman/plm.html#pgmm)
