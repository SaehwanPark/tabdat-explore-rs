# MMA Table 21.2. The paired bootstrap estimates every transformation afresh.
run compact_fits.td
run bootstrap_matrices.td
use compact_fits
join panel_bootstrap_matrices on matrix_name
sql """
SELECT model, alpha, beta, robust_se, slope_se AS bootstrap_se, default_se,
  r2, rmse, rss, tss, sigma_u, sigma_e, theta, fit_n, residual_df, robust_df, robust_vce,
  replications, people_per_draw
FROM active ORDER BY model_index
""" into hours_panel
sql """
SELECT CASE WHEN count(*)=6 AND count(DISTINCT model)=6 AND count(*) FILTER
  (WHERE replications=500 AND people_per_draw=532 AND isfinite(bootstrap_se) AND bootstrap_se>0)=6
  THEN count(*) ELSE error('six complete whole-person bootstrap SEs required') END AS matched
FROM active
"""
sql """SELECT model,alpha,beta,robust_se,bootstrap_se,default_se,r2,rmse,rss,tss,sigma_u,sigma_e,theta,fit_n FROM active"""
export hours_panel.csv
