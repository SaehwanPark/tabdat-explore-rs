# Figure 9.4, four author kernels on a shared declared evaluation grid.
run prepare.td
sql """
WITH moments AS (
  SELECT MIN(lnhwage) AS min_x, MAX(lnhwage) AS max_x, COUNT(*) AS n,
    least(stddev_samp(lnhwage),
      (quantile_cont(lnhwage,0.75)-quantile_cont(lnhwage,0.25))/1.349) AS scale
  FROM active
), factor AS (
  SELECT min_x,max_x, CASE WHEN isfinite(scale) AND scale>0
    THEN 1.3643*scale/pow(n,0.2)
    ELSE error('PSID kernel comparison requires positive finite bandwidth') END AS h
  FROM moments
), widths AS (
  SELECT min_x,max_x,1.7188*h AS he,0.7764*h AS hg,2.0362*h AS hb,0.5*1.3510*h AS hr
  FROM factor
), grid AS (
  SELECT r.range AS grid_index,
    min_x-pad+(max_x-min_x+2*pad)*r.range/511.0 AS log_wage_grid,
    he,hg,hb,hr
  FROM (SELECT *,greatest(he,6*hg,hb,hr) AS pad FROM widths) CROSS JOIN range(512) r
), differences AS (
  SELECT grid.*, (log_wage_grid-lnhwage)/he AS ue, (log_wage_grid-lnhwage)/hg AS ug,
    (log_wage_grid-lnhwage)/hb AS ub, (log_wage_grid-lnhwage)/hr AS ur
  FROM grid CROSS JOIN active
)
SELECT grid_index,log_wage_grid,
  he AS bandwidth_epanechnikov,hg AS bandwidth_gaussian,
  hb AS bandwidth_biweight,hr AS bandwidth_rectangular,
  AVG(CASE WHEN abs(ue)<1 THEN 0.75*(1-ue*ue) ELSE 0.0 END)/he AS density_epanechnikov,
  AVG(exp(-0.5*ug*ug)/sqrt(2*pi()))/hg AS density_gaussian,
  AVG(CASE WHEN abs(ub)<1 THEN 0.9375*pow(1-ub*ub,2) ELSE 0.0 END)/hb AS density_biweight,
  AVG(CASE WHEN abs(ur)<1 THEN 0.5 ELSE 0.0 END)/hr AS density_rectangular
FROM differences GROUP BY grid_index,log_wage_grid,he,hg,hb,hr ORDER BY grid_index
""" into kernel_curves
export psid_kernels.csv
label variable log_wage_grid "Log hourly wage"
label variable density_epanechnikov "Density (Epanechnikov points)"
label variable density_gaussian "Gaussian"
label variable density_biweight "Biweight"
label variable density_rectangular "Rectangular"
scatter density_epanechnikov log_wage_grid, lines(density_gaussian density_biweight density_rectangular) title("Log-Wage Density Across Four Kernels") saving("psid_kernels.svg") noopen
