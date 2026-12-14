# MMA Table 25.4, NSW treated and PSID comparison households.
use nswpsid.csv
isid source_row
sql """
SELECT CASE WHEN count(*)!=2675 OR count(*) FILTER (WHERE treat=1)!=185
  OR count(*) FILTER (WHERE source_row IS NULL OR source_row!=floor(source_row)
    OR source_row NOT BETWEEN 1 AND 2675 OR treat IS NULL OR treat NOT IN (0,1)
    OR re75 IS NULL OR NOT isfinite(re75) OR re78 IS NULL OR NOT isfinite(re78))>0
  THEN error('expected complete NSW and PSID source earnings')
  ELSE count(*) END AS people FROM active
"""
sql """
SELECT source_row,1975 AS year,treat,0 AS post,re75 AS earnings FROM active
UNION ALL
SELECT source_row,1978 AS year,treat,1 AS post,re78 AS earnings FROM active
ORDER BY source_row,year
""" into earnings_panel
panel source_row year
panel
did earnings, treat(treat) post(post)
did earnings, treat(treat) post(post) robust
did earnings, treat(treat) post(post) cluster(source_row)
estat did
lincom did_interaction
test did_interaction = 0
predict treatment_component, xb
export did_earnings.csv
