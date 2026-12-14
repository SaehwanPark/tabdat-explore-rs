# MMA §4.8.8 method extension. Original values, all 10000 rows, same intercept.
use iv.csv
isid id
sql """SELECT CASE WHEN count(*) <> 10000 OR count(*) FILTER (WHERE x IS NULL OR NOT isfinite(x) OR y IS NULL OR NOT isfinite(y) OR z IS NULL OR NOT isfinite(z*z*z))>0 THEN error('expected original complete IV sample') ELSE count(*) END AS n FROM active"""
generate zcube = z * z * z

ivregress 2sls y, endog(x) iv(z)
estat firststage
cfregress y, endog(x) iv(z)
cfregress y, endog(x) iv(z) robust
estat firststage
estat endogenous
predict single_xb
predict single_e, residuals

ivregress 2sls y, endog(x) iv(zcube)
estat firststage
cfregress y, endog(x) iv(zcube)
cfregress y, endog(x) iv(zcube) robust
estat firststage
estat endogenous
predict cubic_xb
predict cubic_e, residuals

ivregress 2sls y, endog(x) iv(z zcube)
estat firststage
cfregress y, endog(x) iv(z zcube)
cfregress y, endog(x) iv(z zcube) robust
estat firststage
estat endogenous
predict both_xb
predict both_e, residuals

export cf_predictions.csv
