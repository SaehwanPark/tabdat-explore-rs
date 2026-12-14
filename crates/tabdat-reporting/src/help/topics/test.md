# test

After `ivregress gmm`, `test (lrprice = -1) (lrincome = 0)` uses the
full fixed-weight sandwich for a Wald chi-square test of independent
restrictions. The reference assumes strongly identifying instruments.

After `xtgee` with `covariance(working)` or `covariance(sandwich)`,
`test (_cons + 1.5 * logr = 3) (logr = 0.55)` jointly tests an index
and a slope. Use independent restrictions on the linear predictor scale.
The Wald chi-square uses the selected covariance with no denominator
df or extra group adjustment. See `help xtgee`.

After `qreg`, `test farm hhsize` jointly tests two slopes at one
conditional quantile. The Wald chi-square uses the full selected
covariance with one df per independent restriction and no denominator
df. Clustered fits require fewer restrictions than groups. A singular
restriction covariance fails. See `help sqreg` to compare quantiles.

After `sqreg`, `test (q25__x = q50__x) (q50__x = q75__x)` tests equality
of three slopes. Use the displayed equation and coefficient names. The
approximate Wald F uses paired draws, with denominator df N−K per
equation or G−1 under cluster resampling. Supply fewer independent
restrictions than draws and, if clustered, fewer than groups.

After `streg` or `stcox`, `test` uses the full fitted covariance for a
joint Wald chi-square test. For example `test rr_ui dr_ui` tests two
interactions at once. Constraints apply to PH coefficients on the log
scale. `test lnshape` tests Weibull shape = 1. `test gamma` tests the
Gompertz exponential limit. `test lnfrailty` tests frailty variance = 1.
The zero-variance boundary needs a different test. Give independent
restrictions with positive, nonsingular covariance. A grouped covariance
requires fewer restrictions than retained groups.

After `sureg`, use `outcome__variable` or `outcome__intercept`.
For example, `test y1__x1 y2__x2` jointly tests two slopes using the full
system covariance and a Wald chi-square reference.

After `svy: regress`, `svy: logit`, `svy: logistic`, `svy: probit` or `svy: poisson`, `test age age2` tests both coefficients jointly.
Binary restrictions apply to the fitted index coefficients, including
log odds after `svy: logistic`. Survey Poisson restrictions use the log mean.
For q independent restrictions, design df d (PSUs minus strata) and Wald
quadratic W, adjusted F equals (d−q+1)W/(qd) on q and d−q+1 degrees of
freedom. Singular restriction covariance and q greater than d fail.
Use `intercept` or `_cons` to name the constant.

After `did`, use `did_interaction` and any fitted control names.
The absorbed effects are excluded. Unit CR1 uses G−1 degrees of freedom.

After `xtreg ..., re` or `mle`, `test farm hhsize` tests two population
slopes with a Wald chi-square reference. Use `intercept` or an unclaimed
`_cons` for the population constant. Restrictions require a nonsingular
covariance and, for unit clustering, fewer restrictions than units.
Variance components and individual effects are excluded.

After `xtreg ..., be`, both `intercept` and `_cons` name the constant.
Inference uses the selected classical or HC1 mean-row covariance and
G-p-1 denominator df for G retained units and p slopes.

How to invoke:
`test <coefficient names or affine restrictions>`

What it does:
Test linear restrictions on the retained fit. After a supported linear
regression, the command reports a Wald F statistic, the number of restrictions
as numerator degrees of freedom, denominator degrees of freedom, and
an upper-tail p-value. After logit or probit, it uses the covariance selected
for that fit and reports an asymptotic Wald chi-square statistic with degrees
of freedom equal to the number of restrictions; residual degrees of freedom are
not supplied. After `xtpoisson`, `test lag1 lag2` uses the full retained
covariance with two chi-square degrees of freedom. FE supplies only slopes.
RE adds `_cons` and either `lnalpha` (gamma) or `lnsigma2` (normal).
A zero restriction on either log variance tests variance one.
After Poisson or NB2, it likewise uses the selected covariance and
reports an asymptotic Wald chi-square test without residual degrees of freedom.
NB2 restrictions apply to mean coefficients using the mean block of the full
joint beta/lnalpha covariance; `lnalpha` is not a mean restriction. A bare
coefficient name tests it against zero.
Native classical within FE supports `_cons` common-intercept and slope
restrictions with full joint covariance/denominator DF N-G-p. Unit-cluster FE
supports slopes only/G-1 DF; common and individual unit-effect inference are
withheld. No individual unit-effect restrictions are added.
Restrictions use the retained fit, not current-row refitting. Binary and count
clustered tests use an asymptotic chi-square reference and do not provide a
few-cluster correction or guarantee.

Examples:
- `test x`
- `test x1 x2`
- `test x1 = x2`
- `test (x1 = x2) (intercept = 1)`

An applicable prior fit is required. Linear-model F tests require positive
residual degrees of freedom; binary/count chi-square tests do not use a residual
denominator. Unknown coefficients, nonlinear or collinear/singular restrictions
fail without changing the fitted model or active data. A new failed regression
clears the prior model. This does not implement tests for parser-only estimator families.
