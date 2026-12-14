# ivprobit

`ivprobit y [exog...], endog(x) iv(z) [robust|cluster(var)] [noconstant]`

Fit a joint Gaussian structural probit with one continuous endogenous
regressor and one excluded instrument. Use numeric variables and an exact
binary response. Supply included controls before the comma. Both equations
include an intercept unless `noconstant` is requested.

```text
ivprobit event age, endog(x) iv(z) robust
estat firststage
estat endogenous
predict fixed, pr interval
predict conditional, prcond interval
predict error, prcond se
predict fitted_x, firststage
```

The instrument must shift x after controls and be exogenous and excluded
from the outcome equation. The two disturbances are jointly normal with
structural variance one and constant correlation rho. The common sample
excludes missing or nonfinite numeric inputs. A requested cluster key must
be present on each otherwise complete row. Two or more groups are required.

Default inference uses inverse joint observed information. `robust` uses
the full row score sandwich with N/(N-1). `cluster` groups the joint
scores with G/(G-1). Coefficient inference is asymptotic normal.
`estat firststage` reports the excluded slope Wald test. `estat endogenous`
tests atanh(rho) = 0. Neither provides weak-instrument-robust inference or
a test of instrument validity. A negligible first stage, deficient design
or failed conditional probit clears the active fit.

For current rows, `xb` is the structural index and `pr` its probability
when x is held fixed. Both require the included variables and x.
`prcond` also requires z and conditions on the observed first-stage residual.
`firststage` needs only the included variables and z. Both probabilities
support `se` or `interval [level(95)]` for pointwise uncertainty.
Missing predictors yield NULL. See `help predict` and
`examples/mma04linear/iv_probit.md` for the Chapter 4 extension.
