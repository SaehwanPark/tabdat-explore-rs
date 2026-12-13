# Source order defines reproducible draw and prediction positions.
use propensity_cps.dta
sql """
SELECT CASE WHEN count(*)<>16177 OR count(*) FILTER (WHERE NOT coalesce(
    (CASE WHEN position<=185 THEN treat=1 ELSE treat=0 END) AND
    treat IN (0,1) AND isfinite(age) AND age>0 AND age=floor(age)
    AND isfinite(edu) AND edu>=0 AND edu=floor(edu)
    AND black IN (0,1) AND hisp IN (0,1) AND married IN (0,1)
    AND nodegree=(edu<12)::INTEGER AND isfinite(re74) AND re74>=0
    AND isfinite(re75) AND re75>=0 AND isfinite(re78) AND re78>=0
    AND u74=(re74>0)::INTEGER AND u75=(re75>0)::INTEGER, FALSE))>0
  THEN error('Expected 185 NSW treated followed by 15992 CPS controls in source order')
  ELSE count(*) END AS observations
FROM (SELECT row_number() OVER () AS position,* FROM active)
"""
# Rebuild the zero-earnings indicators. Preserve original binary32 products
# at the author program's generated-column boundary, then scale in double.
sql """
SELECT row_number() OVER () AS source_row,treat,age,edu,black,hisp,married,nodegree,
  re74::DOUBLE AS re74,re75::DOUBLE AS re75,re78::DOUBLE AS re78,
  u74 AS u74_raw,u75 AS u75_raw,(re74=0)::INTEGER AS u74,(re75=0)::INTEGER AS u75,
  age*age AS age2,age*age*age AS age3,edu*edu AS edu2,
  (edu*re74)::FLOAT::DOUBLE AS edure74,
  (edu*re74*age*age*age)::FLOAT::DOUBLE AS edre74age3,
  (re74::DOUBLE*re74)::FLOAT::DOUBLE AS re742,
  (re75::DOUBLE*re75)::FLOAT::DOUBLE AS re752
FROM active ORDER BY source_row
""" into cps_source
isid source_row
sql """
SELECT *,age/10 AS age_s,age2/100 AS age_s2,age3/1000 AS age_s3,
  edu/10 AS edu_s,edu2/100 AS edu_s2,edure74/100000 AS edu_re74,
  re74/10000 AS re74_s,re75/10000 AS re75_s,
  re742/1e8 AS re74_s2,re752/1e8 AS re75_s2,black*u74 AS blacku74
FROM active ORDER BY source_row
""" into cps_design
