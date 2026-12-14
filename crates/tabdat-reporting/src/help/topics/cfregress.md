# cfregress

`cfregress y [exog...], endog(x) iv(z...) [robust|cluster(var)] [noconstant]`

Fit a linear control function with one endogenous regressor. On the same
complete finite rows, regress x on the included variables and all excluded
instruments, then regress y on the included variables, observed x and the
estimated first-stage residual. `noconstant` removes both intercepts.
A missing cluster key on an otherwise usable row fails. Each design must
have full rank and positive residual degrees of freedom. Perfect fits and
numerically degenerate equations fail.

Structural point estimates equal linear 2SLS on this sample. The augmented
R² measures fit including the control. Its coefficient measures the change
associated with an extra unit of unexplained x holding the other terms fixed.
The generated term uses the last coefficient position. Its default label
`cf_residual` gains a suffix if it would collide with a predictor name.

The stacked estimating equations propagate first-stage uncertainty.
The default assumes system homoskedasticity, orthogonal errors and independent
rows, using residual sums of squares divided by N without a degrees-of-freedom
correction. `robust` uses independent row scores with N/(N−1).
`cluster(g)` sums both scores by group with G/(G−1) and requires at least
two groups. Reliable cluster inference requires many independent groups.
Estimates include asymptotic normal z tests and 95% intervals.

Use `estat firststage` for first-stage estimates and fit. `estat endogenous`
tests whether the control coefficient is zero. These results require valid
instruments, strong identification and the linear residual-inclusion model.
They cannot establish validity or rule out weak identification. Use the
corresponding `ivregress 2sls` fit for weak-instrument diagnostics and
applicable Anderson–Rubin inference.

`predict fitted, xb` (default) recomputes the control from current included
variables, x and instruments. `predict e, residuals` also uses current y.
Missing inputs produce missing values. No internal residual column is added.

```
cfregress y w, endog(x) iv(z q) cluster(id)
estat firststage
estat endogenous
predict fitted
predict e, residuals
```

See `examples/mma04linear/control_function.md` for assumptions and checks.
