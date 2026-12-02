# Reproduce the Chapter 19 Weibull inverse-Gaussian frailty regressions

Fit one unshared, mean-one inverse-Gaussian frailty per spell for the three
Table 19.3 causes. Keep the same original cohort, predictor design and event
rules as the established Weibull workflow. Estimate the PH coefficients,
log shape and log frailty variance jointly, with full observed-information
or independent-spell sandwich covariance.

Expose the model through `streg ..., dist(weibull) frailty(invgauss)`. The
retained fit supports its conditional linear predictor and marginal hazards,
cumulative hazards and survivors at current times and predictors. Preserve
the output of the existing non-frailty spell workflows. Reject a full fit
when a regular interior variance estimate cannot be established.

Check numerical derivatives, the zero-variance limit, covariance and
prediction against independent calculations. Fit the author's complete
3,343-row designs with a separate R likelihood and compare the printed Stata
tables and exports. Exercise the existing stale-fit invalidation contract
on failed estimation, plus preservation of source data and an occupied
export file.

[Stata survival methods](https://www.stata.com/manuals/ststreg.pdf)
[Author program](https://cameron.econ.ucdavis.edu/mmabook/mma19p1comprisks.do)
