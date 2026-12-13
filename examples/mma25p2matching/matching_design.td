# NSW/PSID. Keep source indicators for provenance and rebuild both zero-earnings flags.
use nswpsid.csv
isid source_row
sql """
SELECT CASE WHEN count(*) <= 16 OR count(*) > 10000
  OR count(*) FILTER (WHERE typeof(source_row) <> 'BIGINT' OR source_row <> position OR NOT coalesce(
    treat IN (0,1) AND isfinite(age) AND isfinite((age/10)*(age/10))
    AND isfinite(educ) AND isfinite((educ/10)*(educ/10))
    AND black IN (0,1) AND hisp IN (0,1) AND marr IN (0,1)
    AND isfinite(re74) AND re74 >= 0 AND isfinite(re75) AND re75 >= 0 AND isfinite(re78)
    AND isfinite((re74/10000)*(re74/10000)) AND isfinite((re75/10000)*(re75/10000)), FALSE)) > 0
  OR count(*) FILTER (WHERE treat=1) < 2 OR count(*) FILTER (WHERE treat=0) < 2
THEN error('NSW score analysis requires ordered source rows, finite variables, nonnegative baseline earnings and both treatment groups')
ELSE count(*) END AS observations
FROM (SELECT *,row_number() OVER () AS position FROM active)
"""
sql """
SELECT *, age/10 AS age_s, (age/10)*(age/10) AS age_s2,
  educ/10 AS educ_s, (educ/10)*(educ/10) AS educ_s2, (educ < 12)::INTEGER AS nodegree,
  re74/10000 AS re74_s, re75/10000 AS re75_s,
  (re74/10000)*(re74/10000) AS re74_s2, (re75/10000)*(re75/10000) AS re75_s2,
  (re74=0)::INTEGER AS u74, (re75=0)::INTEGER AS u75,
  (re74=0)::INTEGER*hisp AS u74hisp, (re74=0)::INTEGER*black AS u74black
FROM active ORDER BY source_row
""" into nsw_matching_design
