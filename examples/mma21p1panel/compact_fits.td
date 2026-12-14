# MMA Table 21.2. Reuse the balanced sample gate, means and both Between reports.
run native_between.td
use manual_levels
regress lnhr lnwg
estimates store pols
regress lnhr lnwg, cluster(id)
estimates store pols_cr

xtreg lnhr lnwg, fe id(id) time(year)
estimates store within
predict unit_effect, u
xtreg lnhr lnwg, re id(id) time(year)
estimates store gls
predict gls_weight, theta
xtreg lnhr lnwg, mle id(id) time(year)
estimates store ml
predict ml_weight, theta

# The annual difference uses both endpoints within the worker.
sql """
WITH centered AS (
  SELECT *, avg(lnwg ORDER BY year) OVER w AS mx, avg(lnhr ORDER BY year) OVER w AS my
  FROM active WINDOW w AS (PARTITION BY id)
)
SELECT id, year, unit_effect, gls_weight, ml_weight,
  lnhr-my AS wy, lnwg-mx AS wx,
  lnhr-lag(lnhr) OVER w AS dlnhr, lnwg-lag(lnwg) OVER w AS dlnwg,
  lnhr-gls_weight*my AS gy, lnwg-gls_weight*mx AS gx,
  lnhr-ml_weight*my AS my_star, lnwg-ml_weight*mx AS mx_star
FROM centered WINDOW w AS (PARTITION BY id ORDER BY year)
ORDER BY id,year
""" into panel_designs
regress dlnhr dlnwg
estimates store fd
regress dlnhr dlnwg, cluster(id)
estimates store fd_cr
# Table sandwich SEs use regressions on the given transformed data.
# In particular, keep both estimated RE weights fixed for this calculation.
regress wy wx, cluster(id)
estimates store within_cr
regress gy gx, cluster(id)
estimates store gls_cr
regress my_star mx_star, cluster(id)
estimates store ml_cr

estimates table pols bextreg within fd gls ml, into(model_terms)
estimates table pols_cr behc1 within_cr fd_cr gls_cr ml_cr, into(sandwich_terms)
sql """
SELECT 1 AS match_all, stddev_samp(unit_effect ORDER BY id) AS unit_sd,
  min(gls_weight) AS wg, min(ml_weight) AS wm
FROM active WHERE year=1979
""" into panel_weights

# Select slopes by the saved axis. Model order is identical for both calls.
use sandwich_terms
sql """
SELECT model_index, estimate AS check_slope, standard_error AS robust_se,
  covariance AS robust_vce, inference_df AS robust_df,
  r_squared AS aux_r2, root_mse AS aux_rmse, total_ss AS aux_tss, residual_ss AS aux_rss
FROM active WHERE coefficient_index=1 ORDER BY model_index
""" into sandwich_slopes
isid model_index
use model_terms
sql """
WITH coefs AS (
  SELECT *, max(estimate) FILTER (WHERE term='intercept') OVER (PARTITION BY model) AS alpha,
    max(root_mse) FILTER (WHERE ss_basis='within') OVER () AS within_scale
  FROM active
)
SELECT model_index, model, 1 AS match_all, alpha, estimate AS beta,
  standard_error AS default_se, residual_df, observation_count,
  r_squared, root_mse, total_ss, residual_ss, ss_count, within_scale
FROM coefs WHERE coefficient_index=1 ORDER BY model_index
""" into model_slopes
isid model_index
join panel_weights on match_all
join sandwich_slopes on model_index
sql """
WITH scales AS (
  SELECT *, CASE model
    WHEN 'pols' THEN 0.0 WHEN 'within' THEN 1.0
    WHEN 'gls' THEN wg WHEN 'ml' THEN wm END AS theta,
    CASE model WHEN 'pols' THEN root_mse WHEN 'within' THEN within_scale
      WHEN 'gls' THEN within_scale WHEN 'ml' THEN sqrt(aux_rss/observation_count) END AS sigma_e
  FROM active
)
SELECT model_index, model,
  CASE model WHEN 'pols' THEN 'polsbootse' WHEN 'bextreg' THEN 'bebootse'
    WHEN 'within' THEN 'febootse' WHEN 'fd' THEN 'fdiffbootse'
    WHEN 'gls' THEN 'reglsbootse' WHEN 'ml' THEN 'remlebootse' END AS matrix_name,
  alpha, CASE WHEN abs(beta-check_slope)<1e-10 THEN beta
    ELSE error('transformed regression disagrees with stored slope') END AS beta,
  robust_se, default_se, coalesce(r_squared,aux_r2) AS r2,
  coalesce(root_mse,aux_rmse) AS rmse, coalesce(residual_ss,aux_rss) AS rss,
  coalesce(total_ss,aux_tss) AS tss,
  CASE model WHEN 'pols' THEN 0.0 WHEN 'within' THEN unit_sd
    WHEN 'gls' THEN sigma_e*sqrt((1/(1-theta)^2-1)/10)
    WHEN 'ml' THEN sigma_e*sqrt((1/(1-theta)^2-1)/10) END AS sigma_u,
  sigma_e, theta, coalesce(ss_count,observation_count) AS fit_n, residual_df, robust_df, robust_vce
FROM scales ORDER BY model_index
""" into compact_fits
isid matrix_name
sql """
SELECT CASE WHEN count(*)=6 AND count(alpha)=6 AND count(robust_se)=6 AND count(default_se)=6
  AND count(theta)=4 AND count(sigma_u)=4 AND count(sigma_e)=4
  AND count(*) FILTER (WHERE abs(r2-(1-rss/tss))<1e-10 AND abs(rmse^2-rss/residual_df)<1e-10)=6
  THEN count(*) ELSE error('six identified panel fits and matching variance scales required') END AS designs
FROM active
"""
sql """SELECT model,alpha,beta,robust_se,default_se,r2,rmse,rss,tss,sigma_u,sigma_e,theta,fit_n FROM active ORDER BY model_index"""
