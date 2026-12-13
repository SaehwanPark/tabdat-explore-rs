# MMA 4.5.3. The supplied y uses signed x in the mean.
use weighted.csv
isid id
sql """SELECT CASE WHEN count(*)=0 OR count(*) FILTER (WHERE x IS NULL OR x=0 OR NOT isfinite(x) OR y IS NULL OR NOT isfinite(y) OR NOT isfinite(1/abs(x)) OR x*x=0 OR NOT isfinite(x*x))>0 THEN error('expected finite observations with nonzero x and usable weights') ELSE count(*) END AS n FROM active"""
sql """SELECT *, 1/abs(x) AS precision, x*x AS variance_scale FROM active ORDER BY id""" into weighted
summarize y x e u
regress y x
estimates store olsusual
regress y x, robust
estimates store olsrobust
regress y x, wls(precision)
estimates store wlsusual
regress y x, wls(precision) robust
estimates store wlsrobust
regress y x, gls(variance_scale)
estimates store glsusual
regress y x, gls(variance_scale) robust
estimates store glsrobust
predict gls_mean, xb
generate y_div_x = y / x
generate one_div_x = 1 / x
generate unit = x / x
regress y_div_x unit one_div_x, noconstant
estimates table olsusual olsrobust wlsusual wlsrobust glsusual glsrobust
export weighted_predictions.csv
