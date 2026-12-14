# Extension of MMA Table 25.4 on the same NSW and PSID sample.
use nswpsid.csv
isid source_row
sql """
SELECT CASE WHEN count(*)!=2675 OR count(*) FILTER (WHERE treat=1)!=185
  OR count(*) FILTER (WHERE source_row IS NULL OR source_row!=floor(source_row)
    OR source_row NOT BETWEEN 1 AND 2675 OR treat IS NULL OR treat NOT IN (0,1)
    OR re75 IS NULL OR NOT isfinite(re75) OR re78 IS NULL OR NOT isfinite(re78)
    OR age IS NULL OR educ IS NULL OR black IS NULL OR hisp IS NULL OR marr IS NULL
    OR re74 IS NULL OR NOT isfinite(age+educ+black+hisp+marr+re74))>0
  THEN error('expected complete NSW and PSID earnings and baseline covariates')
  ELSE count(*) END AS people FROM active
"""
sql """
SELECT source_row,1975 AS year,treat,0 AS post,re75 AS earnings,
  age,educ,black,hisp,marr,re74 FROM active
UNION ALL
SELECT source_row,1978 AS year,treat,1 AS post,re78 AS earnings,
  age,educ,black,hisp,marr,re74 FROM active
ORDER BY source_row,year
""" into earnings_panel
panel source_row year
drdid earnings age educ black hisp marr re74, treat(treat) post(post) method(or)
estat drdid
drdid earnings age educ black hisp marr re74, treat(treat) post(post) method(ipw)
estat drdid
drdid earnings age educ black hisp marr re74, treat(treat) post(post) robust
estat drdid
drdid earnings age educ black hisp marr re74, treat(treat) post(post) bootstrap(200) seed(10101)
estat drdid
