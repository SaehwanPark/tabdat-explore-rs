# Table 27.1. Treat the stated percentages as inputs to equation 27.19.
use mi_scenarios.csv
isid imputations missing_percent
sql """
SELECT CASE WHEN count(*)=0 OR count(*) FILTER (WHERE NOT coalesce(
  typeof(imputations)='BIGINT' AND imputations>=2
  AND typeof(missing_percent)='BIGINT' AND missing_percent BETWEEN 0 AND 100,FALSE))>0
THEN error('use whole imputation counts from 2 and whole percentages from 0 to 100')
ELSE count(*) END AS scenarios FROM active
"""
sql """
WITH inputs AS (
  SELECT imputations,missing_percent,imputations::HUGEINT*100 AS units FROM active
), ratios AS (
  SELECT *,units+missing_percent AS total FROM inputs
)
SELECT imputations,missing_percent,units/total AS efficiency,
       ((1000*units // total)/1000)::DECIMAL(4,3) AS truncated,
       (((2000*units+total) // (2*total))/1000)::DECIMAL(4,3) AS rounded,
       units>=19*missing_percent AS at_least_95,
       greatest(2,(19*missing_percent+99) // 100) AS minimum_m_for_95
FROM ratios ORDER BY imputations,missing_percent
""" into mi_efficiency
head 9
export mi_efficiency.csv
