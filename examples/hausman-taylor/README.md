# Hausman–Taylor error-components model

This benchmark illustrates the Chapter 22.4 panel estimator using the
Cornwell–Rupert wage panel distributed with R's `plm` package. It uses
4,165 observations from 595 units, each observed in the same seven periods.
The model treats education and five time-varying covariates as potentially
correlated with the unit effect.

```sh
cargo build --locked --bin tabdat-explore-rs
python3 examples/hausman-taylor/verify.py \
  target/debug/tabdat-explore-rs wages-audit
```

The audit creates the output directory and exports the original wage
design with numeric encodings for the binary indicators. Run these
commands from that directory to obtain the fitted model and predictions.

```text
use wages.csv
xtreg lwage wks south smsa married exp exp2 bluecol ind union sex black ed, id(unit) time(period) ht correlated(wks married exp exp2 union ed)
estat overid
predict fitted, xb
predict error, residuals
```

The fit selects jointly finite outcome and predictor rows after validating
unique, nonmissing unit and time keys. Retained units must share at least
two common periods. Within-unit variation in the selected sample
distinguishes varying from invariant covariates. The instrument pool
combines the within deviations of the varying covariates, unit means of
the varying covariates declared uncorrelated with the unit effect, and
the uncorrelated invariant covariates and intercept. All covariates
require orthogonality to the idiosyncratic disturbances.

The within pilot uses residual variance divided by rows minus units.
The variance-component fit uses the replicated unit outcomes net of
the within slopes and instruments the correlated invariant covariates
using raw uncorrelated varying covariates. The fit retains the raw
unit variance estimate and uses zero if that estimate is negative.
The final 2SLS regression uses the quasi-demeaned outcome and predictors.
It reports model-based covariance with residual degrees of freedom
`N − K` and standard normal coefficient tests. The Sargan test uses the
projected transformed residual norm divided by the residual norm,
multiplied by `N`, with an asymptotic chi-square reference. It assumes
strong identification and homoskedastic transformed errors.

The 16-instrument fit estimates an education coefficient of approximately
0.137944 with model-based SE 0.0212485. Theta is 0.939191. The Sargan test
has 3 degrees of freedom and statistic 5.229097 (p = 0.155770).
The audit compares 13 coefficients, all 169 covariance entries, the
pilot components and all 4,165 keyed level and transformed fits and
residuals against direct R QR calculations. R/plm 2.6.7 independently
confirms the coefficients, covariance and variance components. The
numeric audit uses absolute tolerance 2e-10 and relative tolerance 1e-8.

[plm's Hausman–Taylor benchmark](https://search.r-project.org/CRAN/refmans/plm/html/pht.html)
