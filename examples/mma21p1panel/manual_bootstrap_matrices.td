# MMA Chapter 21 manual program, source lines 154–155, 249–251, 273–275,
# 297–299 and 341–346. Keep original person means and both fitted weights.
run manual_comparisons.td

# The Between block has no seed reset in the author file. Choose a reproducible seed.
use between_means
sort id
bootstrap avelnhr avelnwg, reps(200) seed(10001) coefdraws(be_draws)
use mom2
sort id year
sql """
SELECT 'Keep the original transformations fixed. The centered FE intercept and its bootstrap error are zero up to roundoff. Ignore their ratio.' AS resampling_scope
"""
bootstrap mdlnhr mdlnwg, cluster(id) reps(500) seed(10001) coefdraws(fe_draws)
bootstrap reglsdlnhr reglsdlnwg, cluster(id) reps(500) seed(10001) coefdraws(gls_draws)
bootstrap remledlnhr remledlnwg, cluster(id) reps(500) seed(10001) coefdraws(ml_draws)

# The draws share the same person order and seeded stream. The first 200
# person draws also apply to the mean regressions.
use be_draws
sql """
SELECT replicate, coefficient_index, observation_count AS be_n, term AS be_term, estimate AS be_value
FROM active ORDER BY replicate,coefficient_index
""" into be_pairs
use gls_draws
sql """
SELECT replicate, coefficient_index, observation_count AS gls_n, term AS gls_term, estimate AS gls_value
FROM active ORDER BY replicate,coefficient_index
""" into gls_pairs
use ml_draws
sql """
SELECT replicate, coefficient_index, observation_count AS ml_n, term AS ml_term, estimate AS ml_value
FROM active ORDER BY replicate,coefficient_index
""" into ml_pairs
use fe_draws
sql """SELECT * FROM active ORDER BY replicate,coefficient_index""" into aligned_draws
join gls_pairs on replicate coefficient_index
join ml_pairs on replicate coefficient_index
join be_pairs on replicate coefficient_index, how=left
isid replicate coefficient_index

sql """
WITH draws AS (
  SELECT 1 AS seq, 'bebootse' AS matrix_name, replicate, coefficient_index,
    be_n AS n, be_term AS parameter, be_value AS value FROM active WHERE replicate<=200
  UNION ALL SELECT 2, 'febootse', replicate, coefficient_index, observation_count, term, estimate FROM active
  UNION ALL SELECT 3, 'remlebootse', replicate, coefficient_index, ml_n, ml_term, ml_value FROM active
  UNION ALL SELECT 4, 'reglsbootse', replicate, coefficient_index, gls_n, gls_term, gls_value FROM active
)
SELECT seq, matrix_name, replicate, min(n) AS observation_count,
  max(parameter) FILTER (WHERE coefficient_index=1) AS slope_name,
  max(value) FILTER (WHERE coefficient_index=1) AS slope,
  max(value) FILTER (WHERE coefficient_index=0 AND parameter='intercept') AS intercept
FROM draws GROUP BY seq,matrix_name,replicate ORDER BY seq,replicate
""" into manual_bootstrap_draws
sql """
SELECT CASE WHEN count(*)!=1700 OR count(*) FILTER (WHERE
  replicate NOT BETWEEN 1 AND (CASE WHEN seq=1 THEN 200 ELSE 500 END)
  OR observation_count IS NULL OR observation_count!=(CASE WHEN seq=1 THEN 532 ELSE 5320 END)
  OR slope_name IS NULL OR slope_name!=(CASE seq WHEN 1 THEN 'avelnwg' WHEN 2 THEN 'mdlnwg'
    WHEN 3 THEN 'remledlnwg' ELSE 'reglsdlnwg' END)
  OR slope IS NULL OR NOT isfinite(slope) OR intercept IS NULL OR NOT isfinite(intercept))>0
  THEN error('incomplete or misaligned manual bootstrap') ELSE count(*) END AS paired_fits
FROM active
"""
export panel_manual_bootstrap_draws.csv
sql """
SELECT matrix_name, stddev_samp(slope ORDER BY replicate) AS slope_se,
  stddev_samp(intercept ORDER BY replicate) AS intercept_se,
  slope_name, min(observation_count) AS observations, count(*) AS replications
FROM active GROUP BY seq,matrix_name,slope_name ORDER BY seq
""" into manual_bootstrap_matrices
sql """SELECT * FROM active"""
export panel_manual_bootstrap_matrices.csv
