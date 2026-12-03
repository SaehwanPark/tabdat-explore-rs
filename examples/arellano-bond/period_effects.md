# Period effects in difference GMM

Add `timeeffects` to fit one unrestricted period contribution shared by
units in the transformed equation. Each retained difference contributes one
indicator for its equation period. TabDat uses the same indicators as
strictly exogenous instruments. The output reports `D.time[period]` terms
in ascending period order.

```text
xtabond y wage, id(firm) time(year) maxlag(5) collapse timeeffects twostep robust
estat abond
predict fitted_change, xb
```

Fitted changes add the estimated effect for their current period. A
period outside the retained set receives a missing prediction. The
usual exact-period rules for lagged outcome and covariate differences
also apply.

The independent EmplUK reference uses the two-way effect design in
`plm`. Its time terms enter the differenced equation through differences
of indicators. The audit transforms the coefficients and full covariance
into the direct contribution for each equation period before comparison.

```sh
cargo build --locked --bin tabdat-explore-rs
python3 examples/arellano-bond/verify_periods.py \
  target/debug/tabdat-explore-rs empluk-period-audit
```

The original sample retains 751 equations in 140 firms. It has 12
instrument columns and seven period contributions for 1978 through
1984. The audit compares every coefficient, covariance entry, retained
prediction and residual, along with Hansen and residual serial tests.

[plm reference manual](https://cran.r-project.org/web/packages/plm/refman/plm.html#pgmm)
