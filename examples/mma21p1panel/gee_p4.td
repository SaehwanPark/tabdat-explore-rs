# MMA Chapter 21, fourth program. All four working structures on one MOM cohort.
use MOM.csv
isid source_row
isid id year
sql """
SELECT CASE WHEN count(*)=0 OR count(*)>5320 OR min(source_row)!=1
  OR max(source_row)!=count(*) OR count(*) FILTER (WHERE NOT coalesce(
    isfinite(source_row) AND source_row=floor(source_row)
    AND isfinite(id) AND id=floor(id) AND id BETWEEN 1 AND 532
    AND isfinite(year) AND year=floor(year) AND year BETWEEN 1979 AND 1988
    AND isfinite(lnhr) AND isfinite(lnwg) AND isfinite(kids) AND isfinite(ageh)
    AND isfinite(agesq) AND isfinite(disab), FALSE))>0
  THEN error('P4 requires complete finite MOM source rows and exact keys')
  ELSE count(*) END AS observations
FROM active
"""
sql """
SELECT CASE WHEN count(*)<3 OR min(periods)!=10 OR max(periods)!=10
  THEN error('P4 requires a common ten-year grid for each person')
  ELSE count(*) END AS people
FROM (SELECT count(*) AS periods FROM active GROUP BY id)
"""
describe
summarize lnhr lnwg kids ageh agesq disab id year

# One marginal fit per structure. The group multiplier changes only the sandwich.
xtgee lnhr lnwg, family(gaussian) link(identity) corr(independent) id(id) sandwich(adjusted)
estimates store ind, covariance(working)
estimates store indrob, covariance(sandwich)
predict ind_mean, xb
predict ind_residual, residuals
xtgee lnhr lnwg, family(gaussian) link(identity) corr(exchangeable) id(id) sandwich(adjusted)
estimates store exch, covariance(working)
estimates store exchrob, covariance(sandwich)
predict exch_mean, xb
predict exch_residual, residuals
xtgee lnhr lnwg, family(gaussian) link(identity) corr(ar1) id(id) time(year) sandwich(adjusted)
estimates store ar1, covariance(working)
estimates store ar1rob, covariance(sandwich)
predict ar1_mean, xb
predict ar1_residual, residuals
xtgee lnhr lnwg, family(gaussian) link(identity) corr(unstructured) id(id) time(year) moments(pooledpivot) sandwich(adjusted)
estimates store unstr, covariance(working)
estimates store unstrrob, covariance(sandwich)
predict unstr_mean, xb
predict unstr_residual, residuals
estimates table ind indrob exch exchrob
estimates table ar1 ar1rob unstr unstrrob
export panel_gee_p4_predictions.csv
