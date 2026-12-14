# MMA pp. 794–795. Construct the full history before selecting 1975–1979.
run decade_preparation.td
sql """
SELECT CASE WHEN count(*)=1730 AND count(DISTINCT id)=346
  AND count(logr+logrl1+logrl2+logrl3+logrl4+logrl5)=1730
  THEN count(*) ELSE error('expected 346 complete histories with five lags') END AS observations
FROM active
"""

poisson pat logr logrl1 logrl2 logrl3 logrl4 logrl5, cluster(id)
estimates store dl_pool
lincom logr + logrl1 + logrl2 + logrl3 + logrl4 + logrl5
test logrl1 logrl2 logrl3 logrl4 logrl5
predict fitted_pool, n

xtgee pat logr logrl1 logrl2 logrl3 logrl4 logrl5, family(poisson) link(log) corr(exchangeable) id(id) covariance(sandwich)
estimates store dl_gee, covariance(sandwich)
lincom logr + logrl1 + logrl2 + logrl3 + logrl4 + logrl5
test logrl1 logrl2 logrl3 logrl4 logrl5
predict fitted_gee, n

xtpoisson pat logr logrl1 logrl2 logrl3 logrl4 logrl5, re id(id)
estimates store dl_gamma
lincom logr + logrl1 + logrl2 + logrl3 + logrl4 + logrl5
test logrl1 logrl2 logrl3 logrl4 logrl5
predict fitted_gamma, n

xtpoisson pat logr logrl1 logrl2 logrl3 logrl4 logrl5, fe id(id)
estimates store dl_fe
lincom logr + logrl1 + logrl2 + logrl3 + logrl4 + logrl5
test logrl1 logrl2 logrl3 logrl4 logrl5
predict fitted_fe, n
sql """
SELECT id,year,pat,logr,logrl1,logrl2,logrl3,logrl4,logrl5,
  fitted_pool,fitted_gee,fitted_gamma,fitted_fe
FROM active ORDER BY id,year
""" into lag_predictions
export lag_predictions.csv

# Keep individual estimates and identify the six-term sum. Its uncertainty
# comes from lincom with full covariance in the four reports above.
estimates table dl_pool dl_gee dl_gamma dl_fe, into(lag_terms)
use lag_terms
sql """
SELECT model, observation_count AS n,
  max(estimate) FILTER (WHERE term='logr') AS current_slope,
  CASE WHEN count(*)=6 THEN sum(estimate ORDER BY coefficient_index)
    ELSE error('expected six R&D coefficients') END AS elasticity
FROM active WHERE term IN ('logr','logrl1','logrl2','logrl3','logrl4','logrl5')
GROUP BY model_index,model,observation_count ORDER BY model_index
""" into lag_sums
sql """SELECT * FROM active"""
export lag_sums.csv
