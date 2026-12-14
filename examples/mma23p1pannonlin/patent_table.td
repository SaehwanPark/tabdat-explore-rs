# Table 23.1. Start with patents_decade.csv and a fresh directory.
# Construct the pre-sample lags once and retain the four separate sums.
run distributed_lags.td
use lag_sums
sql """
SELECT substr(model,4) AS method, n, elasticity AS six_term_sum
FROM active ORDER BY method
""" into lag_lookup
isid method

# The five simple models must use the very same counts and current log R&D.
use patents_decade.csv
sql """
SELECT id,year,cusip,ardssic,scisect,logk,sumpat,logr,pat FROM active
WHERE year BETWEEN 1975 AND 1979 ORDER BY id,year
""" into simple_panel
export patents.csv

xtgee pat logr, family(gaussian) link(log) corr(independent) id(id)
estimates store nls_usual, covariance(working)
estimates store nls_panel, covariance(sandwich)
poisson pat logr
estimates store pool_usual
poisson pat logr, cluster(id)
estimates store pool_panel
xtgee pat logr, family(poisson) link(log) corr(exchangeable) id(id)
estimates store gee_usual, covariance(working)
estimates store gee_panel, covariance(sandwich)
xtpoisson pat logr, re id(id)
estimates store gamma_panel
xtpoisson pat logr, fe id(id)
estimates store fe_panel
estimates table nls_panel nls_usual pool_panel pool_usual gee_panel gee_usual gamma_panel fe_panel, into(simple_terms)
use simple_terms
sql """
WITH named AS (
  SELECT split_part(model,'_',1) AS method, split_part(model,'_',2) AS role,
    model_index, observation_count AS n, term, estimate, standard_error, covariance
  FROM active
)
SELECT min(model_index) AS position, method, n,
  max(estimate) FILTER (WHERE role='panel' AND term='intercept') AS intercept,
  max(estimate) FILTER (WHERE role='panel' AND term='logr') AS elasticity,
  max(standard_error) FILTER (WHERE role='panel' AND term='logr') AS panel_se,
  max(covariance) FILTER (WHERE role='panel') AS panel_covariance,
  max(standard_error) FILTER (WHERE term='logr' AND
    (role='usual' OR method IN ('gamma','fe'))) AS usual_se
FROM named GROUP BY method,n ORDER BY position
""" into simple_estimates
isid method

# Each selected firm contributes five observations, including repeated copies.
run bootstrap_matrices.td
run exponential_nls_bootstrap.td

# Reduce the long copy files to one slope per replicate.
use exponential_nls_bootstrap_draws
sql """
SELECT DISTINCT 'nls' AS method, replicate::BIGINT AS replicate,
  firms_per_draw::BIGINT AS firms, replicate_slope AS slope
FROM active
""" into draws_nls
use pooled_poisson_bootstrap_draws
sql """
SELECT DISTINCT 'pool' AS method, replicate::BIGINT AS replicate,
  firms_per_draw::BIGINT AS firms, replicate_slope AS slope
FROM active
""" into draws_pool
use exchangeable_gee_bootstrap_draws
sql """
SELECT DISTINCT 'gee' AS method, replicate::BIGINT AS replicate,
  firms_per_draw::BIGINT AS firms, replicate_slope AS slope
FROM active
""" into draws_gee
use gamma_re_bootstrap_draws
sql """
SELECT DISTINCT 'gamma' AS method, replicate::BIGINT AS replicate,
  firms_per_draw::BIGINT AS firms, replicate_slope AS slope
FROM active
""" into draws_gamma
use conditional_fe_bootstrap_draws
sql """
SELECT DISTINCT 'fe' AS method, replicate::BIGINT AS replicate,
  firms_per_draw::BIGINT AS firms, replicate_beta AS slope
FROM active
""" into draws_fe
append draws_gamma
append draws_gee
append draws_pool
append draws_nls
sql """
SELECT method, CASE WHEN count(*)=500 AND count(DISTINCT replicate)=500
  AND min(replicate)=1 AND max(replicate)=500
  AND count(*) FILTER (WHERE isfinite(slope) AND
      firms=CASE WHEN method='fe' THEN 324 ELSE 346 END)=500
  THEN stddev_samp(slope ORDER BY replicate)
  ELSE error('expected 500 finite whole-firm fits per method') END AS bootstrap_se
FROM active GROUP BY method ORDER BY method
""" into bootstrap_errors
isid method

# The panel SE is the model-based SE for both RE and FE.
use simple_estimates
join bootstrap_errors on method, how=left
join lag_lookup on method n, how=left
sql """
SELECT CASE WHEN count(*)=5 AND count(DISTINCT method)=5
  AND count(elasticity+panel_se+bootstrap_se+usual_se)=5
  AND count(intercept)=4 AND count(six_term_sum)=4
  AND count(*) FILTER (WHERE (method='nls')=(six_term_sum IS NULL)
    AND (method='fe')=(intercept IS NULL))=5 THEN count(*)
  ELSE error('incomplete patent table') END AS models
FROM active
"""
sql """
SELECT method,intercept,elasticity,panel_se,bootstrap_se,usual_se,
  six_term_sum,n,panel_covariance
FROM active ORDER BY position
""" into patent_table
sql """SELECT * FROM active"""
export patent_table.csv
