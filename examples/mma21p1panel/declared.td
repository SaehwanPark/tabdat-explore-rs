# MMA §21.3, MOM. Keep complete annual rows in their original order.
use MOM.csv
isid source_row
panel id year
panel
sql """
SELECT CASE WHEN count(*)!=5320 OR count(DISTINCT id)!=532 OR count(*) FILTER (WHERE
    source_row IS NULL OR source_row!=floor(source_row) OR source_row NOT BETWEEN 1 AND 5320
    OR id!=floor(id) OR id NOT BETWEEN 1 AND 532
    OR year!=floor(year) OR year NOT BETWEEN 1979 AND 1988
    OR lnhr IS NULL OR NOT isfinite(lnhr) OR abs(lnhr)>20
    OR lnwg IS NULL OR NOT isfinite(lnwg) OR abs(lnwg)>20)>0
  THEN error('expected the complete MOM wage panel')
  ELSE count(*) END AS person_years FROM active
"""
xtdata lnhr lnwg, within
xtdata lnhr lnwg, between
xtreg lnhr lnwg, fe
estimates store fe
xtreg lnhr lnwg, be
estimates store be
regress lnhr_within lnwg_within, noconstant
estimates store transformed
estimates table fe be transformed
export declared.csv
panel clear
panel
