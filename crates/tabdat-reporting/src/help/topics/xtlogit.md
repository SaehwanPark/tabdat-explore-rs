# xtlogit

`xtlogit y xvars, fe [robust]`

Estimate a bounded fixed-effects binary logit model after `panel id time`.
Use numeric predictors that vary within units. Both keys must be unique
as a pair. A unit may have unequal spacing or fewer periods than others.

Conditional likelihood fixes the observed number of ones in each unit
and integrates over all allocations of that size. No unit intercept is
estimated. A coefficient describes a change in log odds comparing periods
in the same unit, holding other predictors fixed. The interpretation
requires strict exogeneity and a correctly specified conditional model.

Missing or nonfinite numeric inputs are excluded jointly. All remaining
outcomes must be exactly zero or one. Only units with both outcomes enter
the fit. The report distinguishes complete and informative rows and units.
Default standard errors use inverse conditional information. `robust` uses
one score per informative unit and G/(G-1), requiring many independent
units for asymptotic normal inference. There is no residual t reference.

```
panel firm_id year
xtlogit promoted training tenure, fe robust
predict index, xb
predict conditional, pr
predict error, residuals
```

`xb` gives the slope index. `pr` uses the current complete outcomes and
predictors under the fitted panel declaration. Unit totals determine the
probability sum, including exact zeros or ones for constant outcomes.
`residuals` gives y minus this probability. These conditional probabilities
require observed totals and cannot forecast an unconditional event rate.

The limits are 40,000 candidate rows, 32 slopes and 20,000,000 work units
summed as T min(m,T-m) (p+1)^2 over complete units with T rows, m events
and p slopes. Check within-unit rank and separation if estimation fails.
See `examples/mma21p1panel/panel_logit.md` for a complete analysis.
