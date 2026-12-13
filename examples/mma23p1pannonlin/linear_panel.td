# Log-patents pooled, within-FE and RE-GLS linear panels.
use patents.csv
isid id year
sql """SELECT CASE WHEN COUNT(*)=0 OR COUNT(DISTINCT id)<2 OR COUNT(*) FILTER (WHERE id IS NULL OR year IS NULL OR pat IS NULL OR logr IS NULL OR NOT isfinite(id) OR NOT isfinite(year) OR NOT isfinite(pat) OR NOT isfinite(logr) OR id!=floor(id) OR id<1 OR id>346 OR year!=floor(year) OR year<1975 OR year>1979 OR pat<0 OR pat!=floor(pat) OR pat>1000 OR ABS(logr)>20)>0 THEN error('invalid log-patents panel data') ELSE COUNT(*) END AS observations,COUNT(DISTINCT id) AS firms FROM active"""
sql """SELECT CASE WHEN COUNT(*)=0 OR MIN(n)!=5 OR MAX(n)!=5 THEN error('each firm requires all five years 1975–79') ELSE COUNT(*) END AS firms FROM (SELECT id,COUNT(*) AS n FROM active GROUP BY id)"""
# DuckDB identifiers are case-insensitive; reject all output-name collisions before mutation.
sql """SELECT CASE WHEN COUNT(*)=0 OR COUNT(*) FILTER (WHERE lower(column_name) IN ('lpat','pooled_xb','pooled_residual','fe_xb','fe_xbu','fe_u','fe_residual','re_xb','re_residual'))>0 THEN error('log-patents output column already exists') ELSE COUNT(*) END AS source_columns FROM information_schema.columns WHERE table_schema='main' AND table_name='active'"""
generate lpat = 0
sql """SELECT * EXCLUDE(lpat),LN(CASE WHEN pat=0 THEN 0.5 ELSE pat END) AS lpat FROM active""" into linear_panel_data
summarize pat logr lpat
regress lpat logr, cluster(id)
estimates store linolspan
lincom logr
test logr = 0
predict pooled_xb, xb
predict pooled_residual, residuals
xtreg lpat logr, fe id(id) time(year)
estimates store linfe
lincom logr
test logr = 0
predict fe_xb, xb
predict fe_xbu, xbu
predict fe_u, u
predict fe_residual, residuals
xtreg lpat logr, re id(id) time(year)
estimates store linre
estimates table linolspan linfe linre
predict re_xb, xb
predict re_residual, residuals
summarize pooled_xb pooled_residual fe_xbu fe_residual re_xb re_residual
# Companion diagnostics on the common sample. FE uses conditional residuals
# and within variation. RE-GLS has no comparable likelihood or decomposition.
sql """
WITH centered AS (
  SELECT id, year, pooled_residual, fe_residual,
    lpat - avg(lpat ORDER BY id,year) OVER () AS overall_y,
    lpat - avg(lpat ORDER BY year) OVER (PARTITION BY id) AS within_y
  FROM active
), sums AS (
  SELECT count(*) AS n, count(DISTINCT id) AS g,
    fsum(overall_y*overall_y ORDER BY id,year) AS total_ss,
    fsum(within_y*within_y ORDER BY id,year) AS within_ss,
    fsum(pooled_residual*pooled_residual ORDER BY id,year) AS pooled_rss,
    fsum(fe_residual*fe_residual ORDER BY id,year) AS fe_rss
  FROM centered
), compared AS (
  SELECT 1 AS seq, 'linolspan' AS estimate, n, 'overall' AS basis,
    total_ss, total_ss AS basis_ss, pooled_rss AS rss, n-2 AS rmse_df, g-1 AS inference_df
    FROM sums
  UNION ALL
  SELECT 2, 'linfe', n, 'within', total_ss, within_ss, fe_rss, n-g-1, n-g-1 FROM sums
  UNION ALL
  SELECT 3, 'linre', n, 'quasi-GLS', NULL, NULL, NULL, NULL, NULL FROM sums
)
SELECT estimate, n, basis,
  CASE WHEN rss>0 THEN -0.5*n*(1+ln(2*pi())+ln(rss/n)) END AS gaussian_profile_ll,
  1-rss/nullif(basis_ss,0) AS r_squared, total_ss, basis_ss, rss,
  basis_ss-rss AS model_ss, sqrt(rss/rmse_df) AS rmse, rmse_df, inference_df
FROM compared ORDER BY seq
"""
sort id year
export linear_panel_predictions.csv
