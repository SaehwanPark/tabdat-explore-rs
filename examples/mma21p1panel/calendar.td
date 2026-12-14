# Chapter 21, Table 21.2. Compute changes on the raw panel first.
use MOM.csv
isid id year
panel id year
sql """
SELECT CASE WHEN count(*)!=5320 OR count(DISTINCT id)!=532 OR count(*) FILTER (
  WHERE id!=floor(id) OR id NOT BETWEEN 1 AND 532 OR year!=floor(year)
  OR year NOT BETWEEN 1979 AND 1988 OR lnhr IS NULL OR lnwg IS NULL
  OR NOT isfinite(lnhr) OR NOT isfinite(lnwg))>0
  THEN error('expected the complete MOM panel')
  ELSE count(*) END AS observations FROM active
"""
xtdata source_row year lnhr lnwg, lag(1)
xtdata lnhr lnwg, diff(1)
xtdata lnhr lnwg, lead(1)
xtdata lnwg, diff(3)
regress lnhr_diff1 lnwg_diff1
estimates store fd_classical
test lnwg_diff1 = 0
lincom lnwg_diff1
regress lnhr_diff1 lnwg_diff1, robust
estimates store fd_hc1
test lnwg_diff1 = 0
lincom lnwg_diff1
regress lnhr_diff1 lnwg_diff1, cluster(id)
estimates store fd_cluster
test lnwg_diff1 = 0
lincom lnwg_diff1
estimates table fd_classical fd_hc1 fd_cluster
predict fd_fitted, xb
predict fd_residual, residuals
summarize lnhr_diff1 lnwg_diff1 fd_fitted fd_residual
export calendar.csv
