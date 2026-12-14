# xtabond

`xtabond y [xvars], id(unit) time(period) [lags(n) instlag(n) maxlag(n) collapse system twostep robust predetermined(varlist) endogenous(varlist) timeeffects]`

Declare `panel unit period` first to omit `id(unit) time(period)`. Supply
both options for a command-local override. Partial pairs fail.
Estimate a dynamic panel regression by Arellano–Bond difference GMM.
Panel keys must uniquely identify rows. Time records an integer period;
a difference uses two consecutive periods in the same unit.

The default specification includes one lag of the differenced outcome.
Outcome levels at lag two and earlier are instruments. When changing
`lags(n)`, set `instlag(n)` to a larger lag. `maxlag(n)` optionally ends
the instrument range. The default separates an instrument by equation
period and lag. `collapse` combines equation periods within each lag.
Strictly exogenous covariates use their current differences as instruments.
`predetermined(varlist)` uses levels from lag one and `endogenous(varlist)`
uses levels from lag two. These declarations apply to listed regressors.
`maxlag(n)` limits all lagged-level instruments.
`timeeffects` adds one shared coefficient for each retained difference
period, using the corresponding indicator as its instrument. With period
effects, prediction requires a period retained by the fit.

`system` adds the Blundell–Bond level equations. The level block uses
lag-one differences of the outcome and covariates declared as
predetermined or endogenous. Strictly exogenous covariates also enter
their own level instruments, which requires orthogonality to the unit
effect. The system's one-step covariance is unit robust. `twostep`
provides a Hansen test when overidentified. With `system timeeffects`,
`time[period]` reports one level coefficient per retained period and
the corresponding first difference enters the difference design.

The default uses one-step model-based covariance. Use `robust` for
unit-level sandwich covariance, `twostep` for the second-step estimate,
or both for Windmeijer's corrected two-step covariance. The report uses
a standard normal coefficient reference. JSON includes the design,
instrument values and transformed fitted changes and residuals.
The system JSON also includes the fitted structural level equations.
`estat abond` repeats the AR(1) and AR(2) residual tests, and
`estat overid` repeats the available overidentification test. Use
`predict fitted_change, xb` or `predict change_residual, residuals`
to add transformed predictions to the current data.

- `xtabond employment wage, id(firm) time(year) maxlag(5) collapse robust`
- `xtabond employment wage, id(firm) time(year) lags(2) instlag(3) maxlag(6) collapse twostep robust`
- `xtabond employment wage, id(firm) time(year) maxlag(5) collapse system twostep robust`
