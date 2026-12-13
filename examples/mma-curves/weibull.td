# MMA Figure 17.2. Parameterization S(t) = exp(-rate * t^shape).
use weibull_grid.csv
sql """
SELECT CASE WHEN count(*)=1 AND count(*) FILTER (
  WHERE spacing>0 AND shape>0 AND rate>0 AND isfinite(spacing)
    AND isfinite(shape) AND isfinite(rate)
) = 1 THEN min(spacing) ELSE error('expected a single positive finite spacing, shape and rate') END AS step
FROM active
"""
sql """
WITH grid AS (
  SELECT i, i*spacing AS t, shape, rate FROM active CROSS JOIN range(1,801) AS points(i)
), hazards AS (
  SELECT *, rate*t^shape AS cumulative, rate*shape*t^(shape-1) AS hazard
  FROM grid
)
SELECT t, exp(-cumulative) AS survival, hazard*exp(-cumulative) AS density,
       hazard, cumulative FROM hazards ORDER BY i
""" into weibull_curves
sql """
SELECT CASE WHEN count(*) FILTER (
  WHERE t>0 AND isfinite(t) AND survival>0 AND survival<=1 AND density>0
    AND isfinite(density) AND hazard>0 AND isfinite(hazard)
    AND cumulative>0 AND isfinite(cumulative)
) = 800 THEN count(*) ELSE error('unrepresentable Weibull grid') END AS n FROM active
"""
label variable t "Duration"
label variable survival "Survival probability"
label variable density "Density"
label variable hazard "Instantaneous hazard"
label variable cumulative "Cumulative hazard"
line density t, title("Weibull density") saving("figure_17_2a.svg") noopen
line survival t, title("Weibull survival function") saving("figure_17_2b.svg") noopen
line hazard t, title("Weibull hazard") saving("figure_17_2c.svg") noopen
line cumulative t, title("Weibull cumulative hazard") saving("figure_17_2d.svg") noopen
export weibull_curves.csv
