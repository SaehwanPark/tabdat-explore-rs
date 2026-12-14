# MMA §4.8.8. Estimate the structural relation on all saved observations.
use iv.csv
isid id
sql """
SELECT CASE WHEN count(*)=10000 AND bool_and(coalesce(
  isfinite(y) AND isfinite(x) AND isfinite(z*z*z), false))
  THEN count(*) ELSE error('expected 10000 finite author records') END AS cohort
FROM active
"""
generate zcube = z * z * z
ivregress 2sls y, endog(x) iv(z zcube) robust
estimates store pilot
estat firststage
estat overid
ivregress gmm y, endog(x) iv(z zcube) robust
estimates store twostep
estimates table pilot twostep
estat overid
lincom intercept + 2 * x - 1
test (intercept = 0) (x = 0.5)
predict gmm_fit, xb interval level(90)
predict gmm_se, stdp
predict gmm_residual, residuals
export iv_gmm.csv
