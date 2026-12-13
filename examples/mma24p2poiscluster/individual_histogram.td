# MMA §24.7, companion lines 81–82. Keep the full available PHARVIS sample.
use vietnam_individual.csv
isid source_row
sql """
SELECT CASE WHEN count(*) BETWEEN 1 AND 40000 AND count(DISTINCT pharvis) >= 2
  AND count(*) FILTER (WHERE typeof(source_row)<>'BIGINT'
    OR source_row NOT BETWEEN 1 AND 9007199254740991
    OR (pharvis IS NOT NULL AND (typeof(pharvis)<>'BIGINT' OR pharvis<0)))=0
  THEN count(*) ELSE error('invalid source keys or pharmacy visit counts') END AS source_n,
  count(pharvis) AS pharvis_n, count(DISTINCT pharvis) AS observed_levels
FROM active
"""
label variable pharvis "Pharmacy visits"
histogram pharvis, discrete kdensity saving("pharmacy_visits.svg") noopen
