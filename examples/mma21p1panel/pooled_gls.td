# MMA Table 21.7. First run the four marginal fits and the three source resampling designs.
run gee_bootstrap_matrices.td
# Carry forward the absent fourth matrix as NULL, even when a diagnostic is available.
sql """
SELECT matrix_name, slope_se AS bootstrap_se, replications FROM active
UNION ALL SELECT 'unstrbootse', NULL, NULL
""" into gee_boot
isid matrix_name

# Diagnose refit stability separately. Recreate the same first-seen person order.
use MOM.csv
sort id year
bootstrap lnhr lnwg, model(gaussian_pooled_pivot_gee) diagnose cluster(id) time(year) seed(10001) reps(500)

estimates table ind exch ar1 unstr, into(gee_working)
estimates table indrob exchrob ar1rob unstrrob, into(gee_adjusted)
use gee_adjusted
sql """
SELECT model_index, model AS adjusted, estimate AS adjusted_slope,
  standard_error AS robust_se, p_value AS robust_p, cluster_count AS people
FROM active WHERE term='lnwg' ORDER BY model_index
""" into gee_sandwich
isid model_index
use gee_working
sql """
SELECT model_index, model, model||'bootse' AS matrix_name, observation_count AS n,
  max(estimate) FILTER (WHERE term='intercept') AS alpha,
  max(estimate) FILTER (WHERE term='lnwg') AS beta,
  max(standard_error) FILTER (WHERE term='lnwg') AS default_se
FROM active GROUP BY model_index,model,observation_count ORDER BY model_index
""" into gee_points
isid model_index
join gee_sandwich on model_index
join gee_boot on matrix_name
sql """
SELECT model, alpha, CASE WHEN adjusted=model||'rob' AND adjusted_slope=beta THEN beta
  ELSE error('coefficient axes differ between covariance reports') END AS beta,
  robust_se, bootstrap_se, default_se, robust_p, n, people, replications
FROM active ORDER BY model_index
""" into pooled_gls
sql """
SELECT CASE WHEN count(*)=4 AND count(alpha)=4 AND count(robust_se)=4 AND count(default_se)=4
  AND count(*) FILTER (WHERE model='unstr' AND bootstrap_se IS NULL AND replications IS NULL)=1
  AND count(*) FILTER (WHERE model!='unstr' AND bootstrap_se>0 AND replications=500)=3
  THEN count(*) ELSE error('expected four complete designs and three paired SEs') END AS designs
FROM active
"""
sql """SELECT * FROM active"""
export pooled_gls.csv
