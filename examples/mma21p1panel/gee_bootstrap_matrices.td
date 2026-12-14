# MMA 21 P4. Keep the unstructured comparison and reproduce the three
# successful matrix listings. The source skips unstructured resampling.
run gee_p4.td

# Independent working correlation gives the pooled OLS coefficients.
# Use one first-seen ordering for all three whole-person refits.
sort id year
bootstrap lnhr lnwg, cluster(id) seed(10001) reps(500) coefdraws(ind_draws)
bootstrap lnhr lnwg, model(gaussian_exchangeable_gee) cluster(id) seed(10001) reps(500) coefdraws(exch_draws)
bootstrap lnhr lnwg, model(gaussian_ar1_gee) cluster(id) time(year) seed(10001) reps(500) coefdraws(ar1_draws)

use exch_draws
sql """
SELECT replicate, coefficient_index, observation_count AS exch_n, term AS exch_term, estimate AS exch_value
FROM active ORDER BY replicate,coefficient_index
""" into exch_pairs
use ar1_draws
sql """
SELECT replicate, coefficient_index, observation_count AS ar1_n, term AS ar1_term, estimate AS ar1_value
FROM active ORDER BY replicate,coefficient_index
""" into ar1_pairs
use ind_draws
sql """SELECT * FROM active ORDER BY replicate,coefficient_index""" into gee_pairs
join exch_pairs on replicate coefficient_index
join ar1_pairs on replicate coefficient_index
isid replicate coefficient_index
sql """
WITH draws AS (
  SELECT 1 AS seq, 'indbootse' AS matrix_name, replicate, coefficient_index,
    observation_count AS n, term AS parameter, estimate AS value FROM active
  UNION ALL SELECT 2,'exchbootse',replicate,coefficient_index,exch_n,exch_term,exch_value FROM active
  UNION ALL SELECT 3,'ar1bootse',replicate,coefficient_index,ar1_n,ar1_term,ar1_value FROM active
)
SELECT seq,matrix_name,replicate,min(n) AS observation_count,
  max(parameter) FILTER (WHERE coefficient_index=1) AS slope_name,
  max(value) FILTER (WHERE coefficient_index=1) AS slope,
  max(value) FILTER (WHERE coefficient_index=0 AND parameter=CASE WHEN seq=1 THEN 'intercept' ELSE '_cons' END) AS intercept
FROM draws GROUP BY seq,matrix_name,replicate
HAVING count(*)=2 AND min(n)=max(n)
ORDER BY seq,replicate
""" into gee_bootstrap_draws
sql """
SELECT CASE WHEN count(*)!=1500 OR count(*) FILTER (WHERE
  replicate NOT BETWEEN 1 AND 500 OR observation_count IS NULL OR observation_count!=5320
  OR slope_name IS NULL OR slope_name!='lnwg' OR slope IS NULL OR NOT isfinite(slope)
  OR intercept IS NULL OR NOT isfinite(intercept))>0
  THEN error('incomplete or misaligned GEE bootstrap') ELSE count(*) END AS paired_fits
FROM active
"""
export panel_gee_bootstrap_draws.csv
sql """
SELECT matrix_name, stddev_samp(slope ORDER BY replicate) AS slope_se,
  stddev_samp(intercept ORDER BY replicate) AS intercept_se,
  slope_name, min(observation_count) AS observations, count(*) AS replications
FROM active GROUP BY seq,matrix_name,slope_name ORDER BY seq
""" into gee_bootstrap_matrices
sql """SELECT * FROM active"""
export panel_gee_bootstrap_matrices.csv
sql """SELECT 'unstrbootse was not estimated in the source program (r(111)).' AS source_note"""
