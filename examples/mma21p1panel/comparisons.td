# MMA 21.3, author program lines 327–331. Keep all 11 snapshots across cohorts.
use MOM.csv
isid source_row
isid id year
sql """
SELECT CASE WHEN count(*) != 5320 OR count(DISTINCT id) != 532
  OR count(*) FILTER (WHERE
    source_row IS NULL OR NOT isfinite(source_row) OR source_row != floor(source_row) OR source_row NOT BETWEEN 1 AND 5320
    OR id IS NULL OR NOT isfinite(id) OR id != floor(id) OR id NOT BETWEEN 1 AND 532
    OR year IS NULL OR NOT isfinite(year) OR year != floor(year) OR year NOT BETWEEN 1979 AND 1988
    OR lnhr IS NULL OR NOT isfinite(lnhr) OR abs(lnhr)>20
    OR lnwg IS NULL OR NOT isfinite(lnwg) OR abs(lnwg)>20)>0
  THEN error('MOM comparisons require 532 complete ten-year people with finite bounded log hours and wages')
  ELSE count(*) END AS person_years
FROM active
"""
sql """SELECT source_row, id, year, lnhr, lnwg FROM active ORDER BY id, year""" into levels
regress lnhr lnwg
estimates store polsiid
regress lnhr lnwg, robust
estimates store polshet
regress lnhr lnwg, cluster(id)
estimates store polspanel
predict pooled_xb, xb
predict pooled_e, residuals
xtreg lnhr lnwg, fe id(id) time(year)
estimates store feiid
predict fe_xbu, xbu
predict fe_e, residuals
xtreg lnhr lnwg, re id(id) time(year)
estimates store reglsiid
predict gls_xb, xb
xtreg lnhr lnwg, mle id(id) time(year)
estimates store remleiid
predict ml_xb, xb
xtgee lnhr lnwg, family(gaussian) link(identity) corr(exchangeable) id(id)
estimates store paiid, covariance(working)
predict pa_xb, xb


# Each person supplies one equally weighted pair of means.
sql """
SELECT id, avg(lnhr ORDER BY year) AS lnhr, avg(lnwg ORDER BY year) AS lnwg
FROM active GROUP BY id ORDER BY id
""" into person_means
regress lnhr lnwg
estimates store beiid
predict between_xb, xb
predict between_e, residuals
sql """SELECT id, lnhr AS mean_lnhr, between_xb, between_e FROM active ORDER BY id""" into fitted_means

# Fixed keys and complete years guarantee adjacent annual differences.
use levels
sql """
SELECT source_row, id, year, lnhr-lag(lnhr) OVER w AS dlnhr, lnwg-lag(lnwg) OVER w AS dlnwg
FROM active WINDOW w AS (PARTITION BY id ORDER BY year)
ORDER BY id, year
""" into differences
regress dlnhr dlnwg
estimates store fdiffiid
regress dlnhr dlnwg, robust
estimates store fdiffhet
regress dlnhr dlnwg, cluster(id)
estimates store fdiffpanel
predict fd_xb, xb
predict fd_e, residuals


estimates table polsiid polshet polspanel beiid feiid
estimates table fdiffiid fdiffhet fdiffpanel reglsiid remleiid
estimates table paiid

# Missing 1979 differences stay outside all three FD fits. Join the
# predictions back by key, then use one row per person for Between sums.
use levels
join fitted_means on id
join differences on source_row id year
sort id year
# Complement the native reports. Clustered inference uses G-1 while its
# root MSE divides by n-2. Only the historical FE column prints overall TSS.
sql """
WITH centered AS (
  SELECT *, lnhr-avg(lnhr ORDER BY id,year) OVER () AS overall,
    lnhr-avg(lnhr ORDER BY year) OVER (PARTITION BY id) AS within_y
  FROM active
), sums AS (
  SELECT count(*) AS n, count(DISTINCT id) AS g,
    fsum(overall*overall ORDER BY id,year) AS overall_ss,
    fsum(within_y*within_y ORDER BY id,year) AS within_ss,
    fsum(pooled_e*pooled_e ORDER BY id,year) AS pooled_rss,
    fsum(fe_e*fe_e ORDER BY id,year) AS fe_rss FROM centered
), bases AS (
  SELECT 1 AS seq, 'pooled' AS basis, n AS source_n, n AS fit_n, overall_ss AS basis_ss,
    pooled_rss AS rss, n-2 AS rmse_df, g-1 AS cluster_df, NULL AS printed_tss FROM sums
  UNION ALL
  SELECT 2, 'between', (SELECT n FROM sums), count(*), var_pop(mean_lnhr ORDER BY id)*count(*),
    fsum(between_e*between_e ORDER BY id), count(*)-2, NULL, NULL FROM active WHERE year=1979
  UNION ALL
  SELECT 3, 'within', n, n, within_ss, fe_rss, n-g-1, NULL, overall_ss FROM sums
  UNION ALL
  SELECT 4, 'differences', count(*), count(*), var_pop(dlnhr ORDER BY id,year)*count(*),
    fsum(fd_e*fd_e ORDER BY id,year), count(*)-2, count(DISTINCT id)-1, NULL FROM active WHERE year>1979
)
SELECT basis, source_n, fit_n, -0.5*fit_n*(1+ln(2*pi())+ln(rss/fit_n)) AS gaussian_profile_ll,
  1-rss/nullif(basis_ss,0) AS r_squared, printed_tss, basis_ss, rss, basis_ss-rss AS model_ss,
  sqrt(rss/rmse_df) AS rmse, rmse_df, cluster_df
FROM bases ORDER BY seq
"""
export panel_comparison_predictions.csv
