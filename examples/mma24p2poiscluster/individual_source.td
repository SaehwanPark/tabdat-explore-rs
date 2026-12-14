# Preserve physical input order, including the single wholly missing record.
use vietnam_ex2.dta
sql """
SELECT row_number() OVER () AS source_row,
  PHARVIS AS pharvis, lnhhinc AS lnhhexp, AGE AS age, SEX AS sex, MARRIED AS married,
  COMPED98 AS educ, ILLDUM AS illness, INJDUM AS injury, ILLDAYS AS illdays,
  ACTDAYS AS actdays, HLTHINS AS insurance, commune,
  PHARVIS IS NULL AND lnhhinc IS NULL AND AGE IS NULL AND SEX IS NULL
    AND MARRIED IS NULL AND COMPED98 IS NULL AND ILLDUM IS NULL AND INJDUM IS NULL
    AND ILLDAYS IS NULL AND ACTDAYS IS NULL AND HLTHINS IS NULL AND commune IS NULL AS blank_row
FROM active
""" into individual_source
sql """
SELECT CASE WHEN count(*) BETWEEN 3 AND 40000
  AND count(*) FILTER (WHERE blank_row)=1
  AND min(source_row) FILTER (WHERE blank_row) BETWEEN 2 AND count(*)-1
  AND count(*) FILTER (WHERE NOT blank_row AND NOT coalesce(
    isfinite(pharvis) AND pharvis BETWEEN 0 AND 9007199254740991 AND pharvis=floor(pharvis)
    AND isfinite(lnhhexp) AND isfinite(age) AND sex IN (0,1) AND married IN (0,1)
    AND isfinite(educ) AND isfinite(illness) AND injury IN (0,1)
    AND isfinite(illdays) AND isfinite(actdays) AND insurance IN (0,1)
    AND commune BETWEEN 1 AND 9007199254740991 AND commune=floor(commune),FALSE))=0
  THEN count(*) ELSE error('expected one interior blank row and complete individual data on both sides')
  END AS source_n, min(source_row) FILTER (WHERE blank_row) AS blank_position
FROM active
"""
sql """
SELECT source_row, CASE WHEN blank_row THEN 'blank'
  WHEN source_row < min(source_row) FILTER (WHERE blank_row) OVER () THEN 'before'
  ELSE 'after' END AS segment,
  pharvis::BIGINT AS pharvis, lnhhexp::DOUBLE AS lnhhexp, age::DOUBLE AS age,
  sex, married, educ, illness, injury, illdays, actdays, insurance, commune::BIGINT AS commune
FROM active ORDER BY source_row
""" into individuals
isid source_row
