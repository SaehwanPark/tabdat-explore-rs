# hettest

Test constant error variance after unweighted, nonrobust OLS with an
intercept. Both `hettest` and `estat hettest` use the original fitted
values, residuals and estimation rows, even after later edits.

```
regress lnmed age income
hettest
estat hettest, iid
estat hettest, rhs fstat
```

Regress squared residuals divided by RSS/N on a constant and the retained
fitted values. Specify `rhs` to use all expanded slopes instead. All tests
are joint across the chosen directions.

- Default Breusch-Pagan / Cook-Weisberg score under normal errors uses
  half the explained sum of squares and a chi-squared reference.
- `iid` requests Koenker's N times auxiliary R-squared, also chi-squared.
- `fstat` reports the auxiliary F test with q and N minus q minus one
  degrees of freedom. Both alternatives assume independent, identically
  distributed errors under the null. Choose at most one.

Neither alternative accounts for clustered errors. Rejection does not
identify a unique variance model. Check the fitted mean and inspect
residuals too. `sktest` is available for distribution diagnostics.

Limits are 100,000 rows, 64 directions, and N times (q+1) squared at
most 200 million. A constant direction, rank loss, zero residual scale,
or undefined requested statistic fails without changing the fit.
