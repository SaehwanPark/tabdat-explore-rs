# Additional NSW benchmark. Keep source row numbers within the two files.
use nswre74_control.dta
sql """SELECT row_number() OVER () AS file_row,* FROM active ORDER BY file_row""" into controls
use nswre74_treated.dta
sql """SELECT row_number() OVER () AS file_row,* FROM active ORDER BY file_row""" into treated
append controls
sql """
SELECT CASE WHEN count(*)<>445 OR count(*) FILTER (WHERE NOT coalesce(
    (CASE WHEN position<=185 THEN treat=1 AND file_row=position
      ELSE treat=0 AND file_row=position-185 END) AND
    treat IN (0,1) AND isfinite(age) AND age>0 AND age=floor(age)
    AND isfinite(edu) AND edu>=0 AND edu=floor(edu)
    AND black IN (0,1) AND hisp IN (0,1) AND married IN (0,1)
    AND nodegree=(edu<12)::INTEGER AND isfinite(re74) AND re74>=0
    AND isfinite(re75) AND re75>=0 AND isfinite(re78) AND re78>=0
    AND u74=(re74>0)::INTEGER AND u75=(re75>0)::INTEGER, FALSE))>0
  THEN error('Expected 185 NSW treated and 260 NSW control rows in file order with complete source indicators')
  ELSE count(*) END AS observations
FROM (SELECT row_number() OVER () AS position,* FROM active)
"""
sql """SELECT * FROM active ORDER BY treat,file_row""" into trial
isid treat file_row
summarize treat age edu black hisp married nodegree re74 re75 re78 u74 u75
summarize treat age edu black hisp married nodegree re74 re75 re78 u74 u75 if treat == 0
summarize treat age edu black hisp married nodegree re74 re75 re78 u74 u75 if treat == 1
sql """
WITH means AS (
  SELECT re78,avg(re78) OVER () AS overall,avg(re78) OVER (PARTITION BY treat) AS arm FROM active
)
SELECT count(*) AS n, sum((arm-overall)^2) AS model_ss, sum((re78-arm)^2) AS residual_ss,
  sum((re78-overall)^2) AS total_ss, sum((re78-arm)^2)/(count(*)-2) AS residual_ms,
  sum((re78-overall)^2)/(count(*)-1) AS total_ms FROM means
"""
regress re78 treat
test treat = 0
lincom treat
lincom intercept
estimates store benchmark
predict fitted, xb
regress re78 treat, robust
lincom treat
estimates store hc1
estimates table benchmark hc1
# Export the exact binary32 earnings as binary64 values for CSV consumers.
sql """
SELECT file_row,treat,age,edu,black,hisp,married,nodegree,
  re74::DOUBLE AS re74,re75::DOUBLE AS re75,re78::DOUBLE AS re78,
  u74,u75,fitted FROM active ORDER BY treat,file_row
""" into trial_report
export trial_predictions.csv
