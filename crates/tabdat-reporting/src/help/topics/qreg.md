# qreg

Installed syntax:
`qreg y xvars [, quantile(value) robust | cluster(unit) noconstant]`

Fit an unweighted linear conditional quantile, minimizing the check loss
`sum(r * (tau - I[r < 0]))`. The default is the median (`tau=0.5`); supported
finite quantiles range from 0.05 through 0.95. Coefficients describe conditional
quantiles, not means. An intercept is included unless `noconstant` is requested.

Examples:
- `qreg cost age bmi`
- `qreg cost age bmi, quantile(0.25)`
- `qreg cost age bmi, quantile(0.25) robust`
- `qreg cost age bmi, quantile(0.25) cluster(household)`
- `lincom _cons + 45 * age + 25 * bmi`
- `test age bmi`
- `predict center, xb interval level(90)`
- `predict uncertainty, stdp`
- `predict fitted_quantile`
- `predict residual, residuals`
- `export predictions.csv`

The joint complete-finite-case sample follows current row order. The response
and predictors must be numeric. A cluster key can be numeric, text or boolean.
Missing and nonfinite keys drop those rows only for a clustered fit. Weights,
factors, interactions and survey inference are unsupported. A failed new fit
clears previous inference. Data, labels and named reports stay unchanged.

All three covariance choices give asymptotic standard normal z tests and 95%
intervals. There is no finite-sample or cluster degrees of freedom correction.

- The default assumes IID location errors with a common density independent
  of the design. Hall–Sheather local residual spacing median regression and
  `tau*(1-tau)*sparsity^2*inv(X'X)` match R quantreg
  `summary.rq(se="iid", hs=TRUE)` covariance.
- `robust` uses independent observation scores and permits heteroskedasticity.
- `cluster(unit)` sums scores within each distinct retained unit. At least two
  clusters are required. Inference assumes many independent clusters and may
  be unreliable with few clusters. The key is unnecessary for prediction.

Both sandwich choices use a uniform kernel. Let `h` be the Hall–Sheather
probability bandwidth, `u` a residual, `s` the raw residual MAD and `Q` the
standard normal inverse CDF. Use half-width `d=s*(Q(tau+h)-Q(tau-h))`.
The Jacobian is the design cross-product for `abs(u)<=d` divided by `2*d`.
Scores use `x*(tau-I[u<0])`, treating `abs(u)<=sqrt(eps)*s` as zero.
Sandwich this score outer-product sum between inverse Jacobians. The marginal
reciprocal density `2*d*N/local_count` is descriptive. An endpoint outside
the open unit interval, zero MAD, deficient local rank or degenerate SE fails.

Separate fits do not supply cross-quantile covariance. For a retained
joint fit use `sqreg y x, quantiles(.25 .5 .75) seed(7)` followed by
`test q25__x = q75__x`. See `help sqreg` for the approximate t and F
references. For a read-only report use
`bootstrap y x, quantiles(.25 .75) seed(7) coefdraws(refits)` to save
paired coefficients for each draw. See `help bootstrap`. The optional
`bootstrap ..., quantiles(...) contrast(variable)` report supports one
higher-minus-lower coefficient contrast for exactly two quantiles, with shared
IID-row or whole-cluster pairs and asymptotic normal inference. Add
`cluster(unit)` to request whole-cluster resampling. That separate report assumes
many independent sampled clusters and preserves the active fit.

The sparse dual LP uses Clarabel 0.11.1 with QR polishing and explicit numerical
optimality checks. If the first active rows lack full rank, identical
outcome and design rows can jointly establish an active constraint.
The final score, gap, full-rank and residual checks still apply.
Limits: N>K, N<=10,000, K<=32 including the intercept,
N*K²<=10,000,000; 200 LP iterations and 10 seconds per solve. Unresolved or
nonisolated solutions, rank deficiency, insufficient residual spacing and
nonpositive/overflowing sparsity or uncertainty fail rather than returning an
approximate successful fit. Runtime is not guaranteed at the numerical limits.

Within one retained quantile, `lincom` estimates an affine combination
with a two-sided normal test and a 95% confidence interval. `test` uses
the Wald chi-square with one df per independent restriction. Both use the
full selected covariance without residual df. Use `intercept` for a fitted
constant. `_cons` works unless it names a predictor. Zero-variance
contrasts and singular tests fail. Clustered tests require fewer
restrictions than groups.

`predict` uses retained coefficients on current rows. Bare xb returns the
conditional quantile. Residuals subtract it from the current outcome.
These point operations retain linear SQL NULL, NaN and infinity behavior.
`stdp` and `xb se` give the standard error of the fitted quantile.
`xb interval [level(95)]` gives the estimate and pointwise normal limits,
holding X fixed. Missing or nonfinite predictors yield NULL in uncertainty
columns. No outcome or cluster key is required. Errors preserve data and
model state. These limits do not cover future observations or the entire
curve. See `examples/mma04p2qreg/inference.md`. Named estimate storage
and `estat margins` remain unavailable.

Pseudo R² is `1 - check_loss/null_check_loss`; the null model uses an empirical
unconditional quantile and is absent without an intercept. Check loss at the
median is half the absolute-deviation sum; it is not a likelihood.

See `examples/mma04p2qreg/README.md` for the original-source household workflow,
independent references and historical Stata input/convention differences.
`examples/mma04p2qreg/sandwich.md` compares all three SEs using commune keys.

For heteroskedastic IID-row or whole-cluster pairs uncertainty and
cross-quantile covariance, see
`help bootstrap`: `bootstrap y x, quantiles(.25 .5 .75) seed(10101)` or
`bootstrap y x, quantiles(.25 .5 .75) cluster(unit) seed(10101)`.
This separate read-only report preserves qreg's retained fit and does not change
its covariance, prediction behavior or post-estimation support.
