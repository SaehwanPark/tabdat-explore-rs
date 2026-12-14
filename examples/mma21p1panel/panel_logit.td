# Chapter 21 source-data extension. Condition on each person's years with disab=1.
use MOM.csv
isid source_row
panel id year
panel
sql """
SELECT CASE WHEN count(*)!=5320 OR count(DISTINCT id)!=532 OR count(*) FILTER (WHERE
    source_row IS NULL OR source_row!=floor(source_row) OR source_row NOT BETWEEN 1 AND 5320
    OR id!=floor(id) OR id NOT BETWEEN 1 AND 532
    OR year!=floor(year) OR year NOT BETWEEN 1979 AND 1988
    OR disab IS NULL OR disab NOT IN (0,1)
    OR lnhr IS NULL OR NOT isfinite(lnhr) OR lnwg IS NULL OR NOT isfinite(lnwg)
    OR kids IS NULL OR NOT isfinite(kids) OR ageh IS NULL OR NOT isfinite(ageh))>0
  THEN error('expected complete MOM person-years and binary disab')
  ELSE count(*) END AS person_years FROM active
"""
xtlogit disab lnhr lnwg kids ageh, fe
xtlogit disab lnhr lnwg kids ageh, fe robust
predict slope_index, xb
predict conditional, pr
predict response_error, residuals
sql """
WITH checks AS (
  SELECT id, sum(disab) AS observed, sum(conditional) AS predicted,
         count(conditional) AS available
  FROM active GROUP BY id
)
SELECT CASE WHEN count(*)!=532 OR count(*) FILTER (
  WHERE available!=10 OR abs(observed-predicted)>1e-10)>0
  THEN error('conditional totals do not match')
  ELSE count(*) END AS checked_units FROM checks
"""
export panel_logit.csv
