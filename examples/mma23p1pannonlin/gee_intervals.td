# Chapter 23. All 346 firms, including firms with zero total patents.
use patents.csv
isid id year
sql """
SELECT CASE WHEN count(*)=1730 AND bool_and(coalesce(
  id BETWEEN 1 AND 346 AND id=floor(id) AND year BETWEEN 1975 AND 1979
  AND year=floor(year) AND pat BETWEEN 0 AND 1000 AND pat=floor(pat)
  AND isfinite(logr), false)) THEN count(*)
  ELSE error('expected 346 complete five-year patent panels') END AS rows_used
FROM active
"""

# Compare log mean at LOGR 1.5 to 3 and jointly test elasticity 0.55.
xtgee pat logr, family(poisson) link(log) corr(exchangeable) id(id) covariance(working)
lincom _cons + 1.5 * logr - 3
test (_cons + 1.5 * logr = 3) (logr = 0.55)
predict pois_w_eta, xb interval level(90)
predict pois_w_stdp, stdp
predict pois_w, mu interval level(90)
predict pois_w_se, mu se
estimates store pois_w, covariance(working)
xtgee pat logr, family(poisson) link(log) corr(exchangeable) id(id) covariance(sandwich)
lincom _cons + 1.5 * logr - 3
test (_cons + 1.5 * logr = 3) (logr = 0.55)
predict pois_s_eta, xb interval level(90)
predict pois_s_stdp, stdp
predict pois_s, mu interval level(90)
predict pois_s_se, mu se
estimates store pois_s, covariance(sandwich)

xtgee pat logr, family(gaussian) link(log) corr(independent) id(id) covariance(working)
lincom _cons + 1.5 * logr - 3
test (_cons + 1.5 * logr = 3) (logr = 0.55)
predict gauss_w_eta, xb interval level(90)
predict gauss_w_stdp, stdp
predict gauss_w, mu interval level(90)
predict gauss_w_se, mu se
estimates store gauss_w, covariance(working)
xtgee pat logr, family(gaussian) link(log) corr(independent) id(id) covariance(sandwich)
lincom _cons + 1.5 * logr - 3
test (_cons + 1.5 * logr = 3) (logr = 0.55)
predict gauss_s_eta, xb interval level(90)
predict gauss_s_stdp, stdp
predict gauss_s, mu interval level(90)
predict gauss_s_se, mu se
estimates store gauss_s, covariance(sandwich)

# Named reports select their covariance separately.
estimates table pois_w pois_s gauss_w gauss_s
export patent_intervals.csv
