# MMA 21.3, manual program comparisons. Use the same original MOM in each block.
run native_between.td
# Both mean regressions use the same complete (avelnhr, avelnwg) pairs.
sql """
SELECT id, CAST(isfinite(avelnhr) AND isfinite(avelnwg) AS TINYINT) AS _est_bebyols,
       CAST(isfinite(avelnhr) AND isfinite(avelnwg) AS TINYINT) AS _est_behet
FROM active ORDER BY id
""" into between_membership
isid id
use manual_levels
sql """
SELECT CASE WHEN count(*) FILTER (WHERE
  kids IS NULL OR ageh IS NULL OR agesq IS NULL OR disab IS NULL OR
  NOT isfinite(kids) OR NOT isfinite(ageh) OR NOT isfinite(agesq) OR NOT isfinite(disab))>0
  THEN error('MOM source summaries require complete covariates') ELSE count(*) END AS complete_rows
FROM active
"""
summarize lnhr lnwg kids ageh agesq disab id year
sql """
SELECT id,
  max(lnhr) FILTER (WHERE year=1979) AS lnhr1979,   max(lnwg) FILTER (WHERE year=1979) AS lnwg1979,
  max(lnhr) FILTER (WHERE year=1980) AS lnhr1980,   max(lnwg) FILTER (WHERE year=1980) AS lnwg1980,
  max(lnhr) FILTER (WHERE year=1981) AS lnhr1981,   max(lnwg) FILTER (WHERE year=1981) AS lnwg1981,
  max(lnhr) FILTER (WHERE year=1982) AS lnhr1982,   max(lnwg) FILTER (WHERE year=1982) AS lnwg1982,
  max(lnhr) FILTER (WHERE year=1983) AS lnhr1983,   max(lnwg) FILTER (WHERE year=1983) AS lnwg1983,
  max(lnhr) FILTER (WHERE year=1984) AS lnhr1984,   max(lnwg) FILTER (WHERE year=1984) AS lnwg1984,
  max(lnhr) FILTER (WHERE year=1985) AS lnhr1985,   max(lnwg) FILTER (WHERE year=1985) AS lnwg1985,
  max(lnhr) FILTER (WHERE year=1986) AS lnhr1986,   max(lnwg) FILTER (WHERE year=1986) AS lnwg1986,
  max(lnhr) FILTER (WHERE year=1987) AS lnhr1987,   max(lnwg) FILTER (WHERE year=1987) AS lnwg1987,
  max(lnhr) FILTER (WHERE year=1988) AS lnhr1988,   max(lnwg) FILTER (WHERE year=1988) AS lnwg1988
FROM active GROUP BY id ORDER BY id
""" into manual_wide
summarize
use manual_levels
xtreg lnhr lnwg, fe id(id) time(year)
estimates store fextreg
xtreg lnhr lnwg, re id(id) time(year)
estimates store reglsxtreg
predict lamdaregls, theta
xtreg lnhr lnwg, mle id(id) time(year)
estimates store remlextreg
predict lamdaremle, theta
join between_membership on id
isid id year
sql """
WITH means AS (
  SELECT source_row,id,year,lnhr,lnwg,
    avg(lnhr ORDER BY year) OVER w AS avelnhr,
    avg(lnwg ORDER BY year) OVER w AS avelnwg,
    _est_bebyols,_est_behet,lamdaregls,lamdaremle
  FROM active WINDOW w AS (PARTITION BY id)
)
SELECT *, lnhr-avelnhr AS mdlnhr, lnwg-avelnwg AS mdlnwg,
  lnhr-lamdaregls*avelnhr AS reglsdlnhr, lnwg-lamdaregls*avelnwg AS reglsdlnwg,
  lnhr-lamdaremle*avelnhr AS remledlnhr, lnwg-lamdaremle*avelnwg AS remledlnwg
FROM means ORDER BY id,year
""" into mom2
describe
sql """
SELECT CASE WHEN count(*)!=5320 OR count(*) FILTER (WHERE
  _est_bebyols!=1 OR _est_behet!=1 OR lamdaregls IS NULL OR lamdaremle IS NULL
  OR lamdaregls<0 OR lamdaregls>=1 OR lamdaremle<0 OR lamdaremle>=1)>0
  OR count(DISTINCT lamdaregls)!=1 OR count(DISTINCT lamdaremle)!=1
  THEN error('MOM2 requires both complete mean samples and common weights') ELSE count(*) END AS prepared_rows
FROM active
"""
summarize id year lnhr lnwg avelnhr avelnwg _est_bebyols _est_behet mdlnhr mdlnwg reglsdlnhr reglsdlnwg remledlnhr remledlnwg
export MOM2.csv
sql """
SELECT 'OLS on transformed rows uses a working error model. HC1 treats rows as independent. Cluster by person for dependence within each person.' AS covariance_scope
"""
regress mdlnhr mdlnwg
estimates store febyols
predict fe_aux_e, residuals
regress mdlnhr mdlnwg, cluster(id)
estimates store fepanel
regress mdlnhr mdlnwg, robust
estimates store fehet
regress reglsdlnhr reglsdlnwg
estimates store reglsbyols
predict gls_aux_e, residuals
regress reglsdlnhr reglsdlnwg, cluster(id)
estimates store reglspanel
regress reglsdlnhr reglsdlnwg, robust
estimates store reglshet
regress remledlnhr remledlnwg
estimates store remlebyols
predict ml_aux_e, residuals
regress remledlnhr remledlnwg, cluster(id)
estimates store remlepanel
# Preserve the published program's actual design at lines 302–303.
regress reglsdlnhr reglsdlnwg, robust
estimates store remlehet
sql """
SELECT 'Test the extra within wage term. The F statistic is the squared t statistic. The second fit uses independent people and allows dependence within person.' AS diagnostic_scope
"""
regress reglsdlnhr reglsdlnwg mdlnwg
test mdlnwg = 0
regress reglsdlnhr reglsdlnwg mdlnwg, cluster(id)
test mdlnwg = 0
predict augmented_e, residuals
sql """SELECT 'Centered auxiliary intercept equals zero by construction. Ignore its t and p, especially for the clustered column. fextreg uses the normalized level intercept.' AS intercept_note"""
estimates table fextreg febyols fehet fepanel
estimates table reglsxtreg reglsbyols reglshet reglspanel
sql """SELECT 'remlehet uses GLS theta and row HC1 as written at lines 302-303' AS design_note"""
estimates table remlextreg remlebyols remlehet remlepanel
# Recover the source RSS/MSS and FE overall TSS on the three designs.
sql """
WITH totals AS (
  SELECT count(*) AS n, count(DISTINCT id) AS g,
    var_pop(lnhr ORDER BY source_row)*n AS overall_tss,
    var_pop(mdlnhr ORDER BY source_row)*n AS within_tss,
    var_pop(reglsdlnhr ORDER BY source_row)*n AS gls_tss,
    var_pop(remledlnhr ORDER BY source_row)*n AS ml_tss,
    fsum(fe_aux_e^2 ORDER BY source_row) AS within_rss,
    fsum(gls_aux_e^2 ORDER BY source_row) AS gls_rss,
    fsum(ml_aux_e^2 ORDER BY source_row) AS ml_rss
  FROM active
), designs AS (
  SELECT n,g,1 AS ordinal,'FE' AS design,overall_tss,within_tss AS tss,within_rss AS rss FROM totals
  UNION ALL SELECT n,g,2,'GLS',NULL,gls_tss,gls_rss FROM totals
  UNION ALL SELECT n,g,3,'ML',NULL,ml_tss,ml_rss FROM totals
)
SELECT design, overall_tss, tss, rss, tss-rss AS mss, sqrt(rss/(n-2)) AS auxiliary_rmse,
  -0.5*n*(1+ln(2*pi()*rss/n)) AS auxiliary_log_likelihood,
  n-2 AS auxiliary_fit_df, g-1 AS cluster_inference_df
FROM designs ORDER BY ordinal
"""

# Partial out the GLS quasi wage and intercept. Use full augmented residuals
# and the same three-column correction for the person-cluster contrast.
sql """
WITH projection AS (
  SELECT regr_slope(mdlnwg,reglsdlnwg ORDER BY source_row) AS b,
    regr_intercept(mdlnwg,reglsdlnwg ORDER BY source_row) AS a FROM active
), partial AS (
  SELECT *,mdlnwg-a-b*reglsdlnwg AS z FROM active CROSS JOIN projection
), scores AS (
  SELECT id, count(*) AS t, min(lamdaregls) AS gtheta, min(lamdaremle) AS mtheta,
    fsum(z*reglsdlnhr ORDER BY year) AS yz, fsum(z*z ORDER BY year) AS zz,
    fsum(z*augmented_e ORDER BY year) AS score, fsum(augmented_e^2 ORDER BY year) AS rss
  FROM partial GROUP BY id
), moments AS (
  SELECT count(*) AS g, sum(t) AS n, min(gtheta) AS lamdaregls, min(mtheta) AS lamdaremle,
    fsum(yz ORDER BY id) AS yz, fsum(zz ORDER BY id) AS zz,
    fsum(score^2 ORDER BY id) AS meat, fsum(rss ORDER BY id) AS rss FROM scores
)
SELECT lamdaregls, lamdaremle,
  CASE WHEN zz<=0 OR rss<=0 OR meat<=0 THEN error('undefined Hausman contrast')
    ELSE yz^2/(zz*rss/(n-3)) END AS Hnonrobust,
  yz^2/(meat*g/(g-1)*(n-1)/(n-3)) AS Hrobust
FROM moments
"""
