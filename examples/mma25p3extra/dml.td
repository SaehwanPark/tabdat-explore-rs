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
# Use original source order within arms. Express earnings in thousands.
sql """
SELECT file_row,treat,age/10.0 AS age10,edu/10.0 AS edu10,black,hisp,married,nodegree,
  re74::DOUBLE/1000.0 AS y74,re75::DOUBLE/1000.0 AS y75,re78::DOUBLE/1000.0 AS y78
FROM active ORDER BY treat,file_row
""" into prepared
dml linear y78 age10 edu10 black hisp married nodegree y74 y75, treat(treat) folds(5) alpha(0.01) seed(42)
dml linear y78 age10 edu10 black hisp married nodegree y74 y75, treat(treat) folds(5) alpha(0.01) seed(42) robust
estat dml
dml linear y78 age10 edu10 black hisp married nodegree y74 y75, treat(treat) folds(5) alpha(0.01) seed(2025)
dml linear y78 age10 edu10 black hisp married nodegree y74 y75, treat(treat) folds(5) alpha(0.01) seed(2025) robust
estat dml
dml linear y78 age10 edu10 black hisp married nodegree y74 y75, treat(treat) folds(5) alpha(0.05) seed(42)
dml linear y78 age10 edu10 black hisp married nodegree y74 y75, treat(treat) folds(5) alpha(0.05) seed(42) robust
estat dml
