# MMA §23.3 lines 310–313. Use a fresh directory with patents.csv.
# Each component checks its sample, refits all 500 draws and saves the draws.
run pooled_poisson_bootstrap.td
run conditional_fe_bootstrap.td
run gamma_re_bootstrap.td
run exchangeable_gee_bootstrap.td

# One row per fitted replicate, irrespective of the number of sampled copies.
# The source displays LOGR first. FE has no intercept. The gamma fit also
# estimates lnalpha and GEE updates rho, both outside these coefficient lists.
use pooled_poisson_bootstrap_draws
sql """
WITH fits AS (
  SELECT DISTINCT replicate, firms_per_draw, replicate_slope AS b, replicate_intercept AS a
  FROM active
)
SELECT 'poisbootse' AS matrix_name,
  STDDEV_SAMP(b ORDER BY replicate) AS logr,
  STDDEV_SAMP(a ORDER BY replicate) AS _cons,
  MIN(firms_per_draw) AS firms_per_draw,
  CASE WHEN COUNT(*) = 500 AND COUNT(DISTINCT replicate) = 500
    AND MIN(replicate) = 1 AND MAX(replicate) = 500
    AND MIN(firms_per_draw) = MAX(firms_per_draw)
    AND COUNT(*) FILTER (WHERE isfinite(b) AND isfinite(a)) = 500
    THEN 500 ELSE error('poisbootse needs 500 complete distinct replicate fits') END AS replications
FROM fits
"""
use conditional_fe_bootstrap_draws
sql """
WITH fits AS (
  SELECT DISTINCT replicate, firms_per_draw, replicate_beta AS b
  FROM active
)
SELECT 'poisfebootse' AS matrix_name,
  STDDEV_SAMP(b ORDER BY replicate) AS logr,
  MIN(firms_per_draw) AS firms_per_draw,
  CASE WHEN COUNT(*) = 500 AND COUNT(DISTINCT replicate) = 500
    AND MIN(replicate) = 1 AND MAX(replicate) = 500
    AND MIN(firms_per_draw) = MAX(firms_per_draw)
    AND COUNT(*) FILTER (WHERE isfinite(b)) = 500
    THEN 500 ELSE error('poisfebootse needs 500 complete distinct replicate fits') END AS replications
FROM fits
"""
use gamma_re_bootstrap_draws
sql """
WITH fits AS (
  SELECT DISTINCT replicate, firms_per_draw, replicate_slope AS b, replicate_intercept AS a
  FROM active
)
SELECT 'poisrebootse' AS matrix_name,
  STDDEV_SAMP(b ORDER BY replicate) AS logr,
  STDDEV_SAMP(a ORDER BY replicate) AS _cons,
  MIN(firms_per_draw) AS firms_per_draw,
  CASE WHEN COUNT(*) = 500 AND COUNT(DISTINCT replicate) = 500
    AND MIN(replicate) = 1 AND MAX(replicate) = 500
    AND MIN(firms_per_draw) = MAX(firms_per_draw)
    AND COUNT(*) FILTER (WHERE isfinite(b) AND isfinite(a)) = 500
    THEN 500 ELSE error('poisrebootse needs 500 complete distinct replicate fits') END AS replications
FROM fits
"""
use exchangeable_gee_bootstrap_draws
sql """
WITH fits AS (
  SELECT DISTINCT replicate, firms_per_draw, replicate_slope AS b, replicate_intercept AS a
  FROM active
)
SELECT 'poispabootse' AS matrix_name,
  STDDEV_SAMP(b ORDER BY replicate) AS logr,
  STDDEV_SAMP(a ORDER BY replicate) AS _cons,
  MIN(firms_per_draw) AS firms_per_draw,
  CASE WHEN COUNT(*) = 500 AND COUNT(DISTINCT replicate) = 500
    AND MIN(replicate) = 1 AND MAX(replicate) = 500
    AND MIN(firms_per_draw) = MAX(firms_per_draw)
    AND COUNT(*) FILTER (WHERE isfinite(b) AND isfinite(a)) = 500
    THEN 500 ELSE error('poispabootse needs 500 complete distinct replicate fits') END AS replications
FROM fits
"""
