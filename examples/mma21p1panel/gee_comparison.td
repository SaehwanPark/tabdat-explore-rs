# Compare working and raw entity-sandwich inference on one complete MOM cohort.
use MOM.csv
isid id year
isid source_row
sql """
SELECT CASE WHEN COUNT(*)=0 OR COUNT(*)>5320 OR MIN(source_row)!=1
  OR MAX(source_row)!=COUNT(*) OR COUNT(*) FILTER (
    WHERE NOT COALESCE(isfinite(id) AND id=floor(id) AND id BETWEEN 1 AND 532
      AND isfinite(year) AND year=floor(year) AND year BETWEEN 1979 AND 1988
      AND isfinite(source_row) AND source_row=floor(source_row)
      AND isfinite(lnhr) AND isfinite(lnwg), FALSE)
  )>0 THEN error('GEE comparison requires complete finite MOM model fields and exact keys')
  ELSE COUNT(*) END AS observations
FROM active
"""
sql """
SELECT CASE WHEN COUNT(*)<3 OR MIN(periods)!=10 OR MAX(periods)!=10
  THEN error('GEE comparison requires at least three complete ten-year entities')
  ELSE COUNT(*) END AS people
FROM (SELECT COUNT(*) AS periods FROM active GROUP BY id)
"""
xtgee lnhr lnwg, family(gaussian) link(identity) corr(independent) id(id)
estimates store ind_work, covariance(working)
estimates store ind_raw, covariance(sandwich)
predict ind_mean, xb
predict ind_residual, residuals
xtgee lnhr lnwg, family(gaussian) link(identity) corr(exchangeable) id(id)
estimates store exch_work, covariance(working)
estimates store exch_raw, covariance(sandwich)
predict exch_mean, xb
predict exch_residual, residuals
xtgee lnhr lnwg, family(gaussian) link(identity) corr(ar1) id(id) time(year)
estimates store ar1_work, covariance(working)
estimates store ar1_raw, covariance(sandwich)
predict ar1_mean, xb
predict ar1_residual, residuals
xtgee lnhr lnwg, family(gaussian) link(identity) corr(unstructured) id(id) time(year)
estimates store unstr_work, covariance(working)
estimates store unstr_raw, covariance(sandwich)
predict unstr_mean, xb
predict unstr_residual, residuals
estimates table ind_work ind_raw exch_work exch_raw
estimates table ar1_work ar1_raw unstr_work unstr_raw
export panel_gee_comparison_predictions.csv
