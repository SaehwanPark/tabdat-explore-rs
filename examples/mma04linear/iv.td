# MMA 4.8.8. The manual second-stage OLS uses the wrong residual for IV inference.
use iv.csv
isid id
sql """SELECT CASE WHEN count(*)=0 OR count(*) FILTER (WHERE x IS NULL OR NOT isfinite(x) OR y IS NULL OR NOT isfinite(y) OR z IS NULL OR NOT isfinite(z*z*z))>0 THEN error('expected complete finite IV sample') ELSE count(*) END AS n FROM active"""
generate zcube = z * z * z
summarize y x z u v
regress y x
regress y x, robust
estimates store olswrong
ivregress 2sls y, endog(x) iv(z)
ivregress 2sls y, endog(x) iv(z) robust
estimates store iv
predict structural, xb
regress y z
regress x z
sql """SELECT regr_slope(y,z)/regr_slope(x,z) AS iv_ratio FROM active"""
predict xhat, xb
regress y xhat
regress y xhat, robust
estimates store twosls
ivregress 2sls y, endog(x) iv(zcube)
ivregress 2sls y, endog(x) iv(zcube) robust
estimates store ivineff
estimates table olswrong iv twosls ivineff
export iv_predictions.csv
