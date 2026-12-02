# Chapter 6 nonlinear two-stage least squares comparison

Table 6.4 in §6.5.4 uses the generated model `y = β x² + u` and all 200
published rows. The structural mean is nonlinear in `x` and linear in
`β`, so the IV calculation can use the existing linear 2SLS estimator.
The supplied `xsq` and `zsq` columns retain their archived precision. Both
instrument columns are ones, and every regression omits an intercept.

```sh
curl -fLO https://cameron.econ.ucdavis.edu/mmabook/mma06p1nl2sls.asc
cargo run --locked --release -p tabdat-stats --example mma06_nonlinear_two_stage -- \
  mma06p1nl2sls.asc nl2sls-results
```

Use a fresh output directory. `source.csv` keeps the original fields and row
order. `fits.csv` reports coefficients, standard errors, two-sided Student
t tests with 199 residual degrees of freedom, residual sums of squares and
both centered and uncentered R². `fitted.csv` preserves every fitted value
and residual in the space of its regression.

| Rows in `fits.csv` | Design |
| --- | --- |
| `ols`, `ols_hc1` | Regress the response on `xsq`, with classical and HC1 covariance |
| `iv_z`, `iv_zsq` | Instrument `xsq` with `z` or `zsq`, keeping structural residuals calculated from the original `xsq` |
| `first_x`, `first_xsq` | Regress `x` or `xsq` on `z` |
| `plugin_squared_fit` | Regress the response on the square of the first-stage fitted `x`, the inconsistent comparison |
| `projected_xsq` | Regress the response on the fitted `xsq`, recovering the IV point estimate with a projected-space OLS standard error |

The direct OLS, IV and squared-prediction coefficients are approximately
1.189495, 0.969258 and 1.642466. The IV coefficient follows the archived
program and its correction note. The main IV standard error uses the
structural residual variance divided by 199 and the projected-design
bread. `diagnostics.csv` also gives the historical LIMDEP standard error
using 200 as the divisor. The Stata log uses uncentered R² for the
through-origin regressions. The LIMDEP log also shows centered R² and a
separate squared correlation computed from the plug-in coefficient times
`x`. The diagnostics report that correlation and the squared correlation
obtained using `xsq`.

Download the five author files linked below into one folder for the
independent base R and historical audits.

```sh
cargo build --locked --release -p tabdat-stats --example mma06_nonlinear_two_stage
python3 examples/mma06p1nl2sls/verify_comparison.py \
  target/release/examples/mma06_nonlinear_two_stage author-files nl2sls-audit
```

The independent R comparison covers all eight fits, 1,600 fitted and
residual rows and four diagnostics. The largest absolute difference was
`2.14e-12` on the sum of squared residuals and `3.20e-14` on a row
residual. The audit checks the original source order, both historical logs,
replay, malformed data, rank failure and preservation of existing output.

[Author LIMDEP program](https://cameron.econ.ucdavis.edu/mmabook/mma06p1nl2sls.lim) ·
[LIMDEP log](https://cameron.econ.ucdavis.edu/mmabook/mma06p1nl2sls.out) ·
[Original sample](https://cameron.econ.ucdavis.edu/mmabook/mma06p1nl2sls.asc) ·
[Author Stata program](https://cameron.econ.ucdavis.edu/mmabook/mma06p2twostage.do) ·
[Stata log](https://cameron.econ.ucdavis.edu/mmabook/mma06p2twostage.txt)
