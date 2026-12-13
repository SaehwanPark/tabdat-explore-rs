# MMA §21.3, manual program rows 101–102, 139–151 and 331–332.
use MOM.csv
isid source_row
isid id year
sql """
SELECT CASE WHEN count(*)!=5320 OR count(DISTINCT id)!=532 OR count(*) FILTER (WHERE
    source_row IS NULL OR source_row!=floor(source_row) OR source_row NOT BETWEEN 1 AND 5320
    OR id IS NULL OR id!=floor(id) OR id NOT BETWEEN 1 AND 532
    OR year IS NULL OR year!=floor(year) OR year NOT BETWEEN 1979 AND 1988
    OR lnhr IS NULL OR NOT isfinite(lnhr) OR abs(lnhr)>20
    OR lnwg IS NULL OR NOT isfinite(lnwg) OR abs(lnwg)>20)>0
  THEN error('native Between comparison requires 532 complete ten-year people and finite log inputs')
  ELSE count(*) END AS person_years FROM active
"""
sort id year
# Keep the audited levels available for the full manual comparison.
sql """SELECT * FROM active ORDER BY id,year""" into manual_levels
xtreg lnhr lnwg, be id(id) time(year)
estimates store bextreg
lincom _cons + 2.5*lnwg
test lnwg = 0
predict between_xb, xb
predict between_e, residuals
xtreg lnhr lnwg, be id(id) time(year) robust
estimates store behc1
lincom intercept + 2.5*lnwg
test lnwg = 0
sql """
SELECT id, count(*) AS model_rows,
  avg(lnhr ORDER BY year) AS avelnhr, avg(lnwg ORDER BY year) AS avelnwg,
  avg(between_xb ORDER BY year) AS mean_native_xb,
  avg(between_e ORDER BY year) AS mean_native_e
FROM active GROUP BY id ORDER BY id
""" into between_means
regress avelnhr avelnwg
estimates store bebyols
regress avelnhr avelnwg, robust
estimates store behet
predict mean_ols_xb, xb
predict mean_ols_e, residuals
estimates table bextreg bebyols behet
estimates table behc1 behet
sql """
WITH centered AS (
  SELECT *, avelnhr-avg(avelnhr ORDER BY id) OVER () AS deviation FROM active
)
SELECT fsum(mean_ols_e^2 ORDER BY id) AS rss, fsum(deviation^2 ORDER BY id)-rss AS mss,
  sqrt(rss/(count(*)-2)) AS rmse, count(*)-2 AS df_r FROM centered
"""
export panel_native_between.csv
