# MMA Table 22.2. Keep the exact common design and first stacked IV predictions.
run stacked_2sls.td
estimates store many_c
regress dlnhr dlnwg dkids dageh dagesq ddisab, noconstant
estimates store ols_d
regress dlnhr dlnwg dkids dageh dagesq ddisab, noconstant robust
estimates store ols_h
regress dlnhr dlnwg dkids dageh dagesq ddisab, noconstant cluster(id)
estimates store ols_c
ivregress 2sls dlnhr, endog(dlnwg dkids dageh dagesq ddisab) iv(kidsl1 agehl1 agesql1 disabl1 agehl2 kidsl2 agesql2 disabl2 lnwgl2) noconstant
estimates store base_d
ivregress 2sls dlnhr, endog(dlnwg dkids dageh dagesq ddisab) iv(kidsl1 agehl1 agesql1 disabl1 agehl2 kidsl2 agesql2 disabl2 lnwgl2) noconstant robust
estimates store base_h
ivregress 2sls dlnhr, endog(dlnwg dkids dageh dagesq ddisab) iv(kidsl1 agehl1 agesql1 disabl1 agehl2 kidsl2 agesql2 disabl2 lnwgl2) noconstant cluster(id)
estimates store base_c
ivregress 2sls dlnhr, endog(dlnwg dkids dageh dagesq ddisab) iv(z1y1 z2y1 z3y1 z4y1 z5y1 z6y1 z7y1 z8y1 z9y1 z1y2 z2y2 z3y2 z4y2 z5y2 z6y2 z7y2 z8y2 z9y2 z1y3 z2y3 z3y3 z4y3 z5y3 z6y3 z7y3 z8y3 z9y3 z1y4 z2y4 z3y4 z4y4 z5y4 z6y4 z7y4 z8y4 z9y4 z1y5 z2y5 z3y5 z4y5 z5y5 z6y5 z7y5 z8y5 z9y5 z1y6 z2y6 z3y6 z4y6 z5y6 z6y6 z7y6 z8y6 z9y6 z1y7 z2y7 z3y7 z4y7 z5y7 z6y7 z7y7 z8y7 z9y7 z1y8 z2y8 z3y8 z4y8 z5y8 z6y8 z7y8 z8y8 z9y8) noconstant
estimates store many_d
ivregress 2sls dlnhr, endog(dlnwg dkids dageh dagesq ddisab) iv(z1y1 z2y1 z3y1 z4y1 z5y1 z6y1 z7y1 z8y1 z9y1 z1y2 z2y2 z3y2 z4y2 z5y2 z6y2 z7y2 z8y2 z9y2 z1y3 z2y3 z3y3 z4y3 z5y3 z6y3 z7y3 z8y3 z9y3 z1y4 z2y4 z3y4 z4y4 z5y4 z6y4 z7y4 z8y4 z9y4 z1y5 z2y5 z3y5 z4y5 z5y5 z6y5 z7y5 z8y5 z9y5 z1y6 z2y6 z3y6 z4y6 z5y6 z6y6 z7y6 z8y6 z9y6 z1y7 z2y7 z3y7 z4y7 z5y7 z6y7 z7y7 z8y7 z9y7 z1y8 z2y8 z3y8 z4y8 z5y8 z6y8 z7y8 z8y8 z9y8) noconstant robust
estimates store many_h
estimates table ols_d ols_h ols_c base_d base_h base_c, into(short_iv)
estimates table many_d many_h many_c, into(long_iv)

ivregress gmm dlnhr, endog(dlnwg dkids dageh dagesq ddisab) iv(kidsl1 agehl1 agesql1 disabl1 agehl2 kidsl2 agesql2 disabl2 lnwgl2) noconstant cluster(id)
estat gmmcompare, into(base_gmm)
estat overid
ivregress gmm dlnhr, endog(dlnwg dkids dageh dagesq ddisab) iv(z1y1 z2y1 z3y1 z4y1 z5y1 z6y1 z7y1 z8y1 z9y1 z1y2 z2y2 z3y2 z4y2 z5y2 z6y2 z7y2 z8y2 z9y2 z1y3 z2y3 z3y3 z4y3 z5y3 z6y3 z7y3 z8y3 z9y3 z1y4 z2y4 z3y4 z4y4 z5y4 z6y4 z7y4 z8y4 z9y4 z1y5 z2y5 z3y5 z4y5 z5y5 z6y5 z7y5 z8y5 z9y5 z1y6 z2y6 z3y6 z4y6 z5y6 z6y6 z7y6 z8y6 z9y6 z1y7 z2y7 z3y7 z4y7 z5y7 z6y7 z7y7 z8y7 z9y7 z1y8 z2y8 z3y8 z4y8 z5y8 z6y8 z7y8 z8y8 z9y8) noconstant cluster(id)
estat gmmcompare, into(many_gmm)
estat overid

# Assemble the three OLS and 2SLS covariance conventions at full precision.
use short_iv
append long_iv
isid model term
sql """
WITH wage AS (
  SELECT split_part(model,'_',1) AS design, * FROM active WHERE term='dlnwg'
)
SELECT CASE design WHEN 'ols' THEN 1 WHEN 'base' THEN 2 ELSE 4 END::BIGINT AS position,
  upper(estimator) AS method, observation_count AS n, max(cluster_count) AS people,
  CASE WHEN count(*)=3 AND min(estimate)=max(estimate) AND min(root_mse)=max(root_mse)
    THEN min(estimate) ELSE error('covariance reports disagree') END AS beta,
  max(standard_error) FILTER (WHERE covariance='cluster(id)') AS panel_se,
  max(standard_error) FILTER (WHERE covariance='robust') AS hc1_se,
  max(standard_error) FILTER (WHERE covariance='nonrobust') AS default_se,
  min(root_mse) AS rmse,
  CASE design WHEN 'ols' THEN 5 WHEN 'base' THEN 9 ELSE 72 END::BIGINT AS instruments,
  NULL::DOUBLE AS updated_j, NULL::BIGINT AS df, NULL::DOUBLE AS updated_p,
  NULL::DOUBLE AS fixed_se, NULL::DOUBLE AS fixed_j, NULL::DOUBLE AS fixed_p
FROM wage GROUP BY design, estimator, observation_count ORDER BY position
""" into linear_hours
# The author program updates the moment weight at the final structural residuals.
use base_gmm
append many_gmm
isid instrument_count term
sql """
SELECT CASE instrument_count WHEN 9 THEN 3 WHEN 72 THEN 5 END::BIGINT AS position,
  '2SGMM' AS method, observation_count AS n, cluster_count AS people, estimate AS beta,
  author_updated_standard_error AS panel_se, NULL::DOUBLE AS hc1_se,
  NULL::DOUBLE AS default_se, root_mse AS rmse, instrument_count AS instruments,
  author_updated_j AS updated_j, overidentification_df AS df, author_updated_j_p_value AS updated_p,
  fixed_weight_standard_error AS fixed_se, fixed_weight_j AS fixed_j, fixed_weight_j_p_value AS fixed_p
FROM active WHERE term='dlnwg' ORDER BY position
""" into gmm_hours
append linear_hours
isid position
sql """
SELECT CASE WHEN count(*)=5 AND count(beta)=5 AND count(panel_se)=5 AND count(rmse)=5
  AND count(hc1_se)=3 AND count(default_se)=3 AND count(updated_j)=2 AND count(fixed_j)=2
  AND count(*) FILTER (WHERE n=4256 AND people=532)=5
  THEN count(*) ELSE error('expected five complete hours designs on 532 workers') END AS designs
FROM active
"""
sql """SELECT * EXCLUDE(position) FROM active ORDER BY position""" into hours
sql """SELECT * FROM active"""
export hours.csv
