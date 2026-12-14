# The household model uses the numeric codes as supplied by the authors.
use vietnam_ex1.dta
sql """
SELECT row_number() OVER () AS source_row, lhhex12m::DOUBLE AS lnexp12m,
  lhhexp1::DOUBLE AS lnhhexp, age::DOUBLE AS age, sex, hhsize, farm, comped98 AS educ, commune
FROM active
""" into households
isid source_row
sql """
SELECT CASE WHEN count(*) BETWEEN 1 AND 40000 AND count(lnexp12m)>0
  AND count(*) FILTER (WHERE NOT coalesce(
    (lnexp12m IS NULL OR isfinite(lnexp12m))
    AND isfinite(lnhhexp) AND isfinite(exp(lnhhexp)) AND exp(lnhhexp)>0
    AND isfinite(age) AND age>=0 AND sex IN (1,2)
    AND hhsize BETWEEN 1 AND 9007199254740991 AND hhsize=floor(hhsize)
    AND farm IN (0,1) AND educ BETWEEN 0 AND 12 AND educ=floor(educ)
    AND commune BETWEEN 1 AND 9007199254740991 AND commune=floor(commune),FALSE))=0
  THEN count(*) ELSE error('expected valid household data and some observed log expenditures')
  END AS households, count(lnexp12m) AS observed, count(*) FILTER (WHERE lnexp12m=0) AS log_zero,
  count(DISTINCT commune) AS communes
FROM active
"""
