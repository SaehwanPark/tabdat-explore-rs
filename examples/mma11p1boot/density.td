# Figure 11.1. Studentized z coefficient and standard normal reference.
use replicates.csv
sql """
SELECT CASE WHEN count(*) BETWEEN 2 AND 2000 AND count(*) FILTER (WHERE isfinite(t_z)) = count(*)
  AND isfinite(stddev_samp(t_z)) AND stddev_samp(t_z) > 0.0
  THEN count(*) ELSE error('density requires 2 through 2000 finite, nonconstant z pivots') END AS replications
FROM active
"""
sql """
WITH summaries AS (
  SELECT count(*) AS b,
    stddev_samp(t_z) AS sd, quantile_cont(t_z, 0.75) - quantile_cont(t_z, 0.25) AS iqr,
    min(t_z) AS min_pivot, max(t_z) AS max_pivot
  FROM active
), scales AS (
  SELECT *, CASE WHEN iqr > 0.0 THEN least(sd, iqr / 1.349) ELSE sd END AS scale
  FROM summaries
), bandwidth AS (
  SELECT *, 0.9 * scale / pow(b, 0.2) AS h
  FROM scales
), grid AS (
  SELECT min_pivot + (max_pivot - min_pivot) * CAST(points.i AS DOUBLE) / 49.0 AS pivot_value,
    points.i, h
  FROM bandwidth CROSS JOIN range(0, 50) AS points(i)
)
SELECT pivot_value AS "pivot", avg(greatest(0.0, 1.0 - pow((pivot_value - t_z) / h, 2) / 5.0)) * 3.0 / (4.0 * sqrt(5.0) * h) AS kde,
  exp(-0.5 * pivot_value * pivot_value) / sqrt(2.0 * pi()) AS standard_normal, h AS bandwidth
FROM grid CROSS JOIN active
GROUP BY i, pivot_value, h ORDER BY i
""" into bootstrap_density
export density.csv
sql """
SELECT *, CASE WHEN row_number() OVER (ORDER BY "pivot") = 1 THEN kde END AS density
FROM active ORDER BY "pivot"
""" into bootstrap_density_plot
label variable pivot "Bootstrap t statistic for z"
label variable density "Density"
label variable kde "Bootstrap estimate"
label variable standard_normal "Standard normal"
scatter density pivot, lines(kde standard_normal) title("Bootstrap density of the t statistic") saving("figure_11_1.svg") noopen
