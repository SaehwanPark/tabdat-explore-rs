# Figure 7.2. Density of the null probit Wald pivot.
use replicates.csv
sql """
SELECT wald FROM active WHERE stage = 'null' AND status = 'ok' ORDER BY replication
""" into null_pivots
sql """
SELECT CASE WHEN count(*) BETWEEN 2 AND 20000 AND count(*) FILTER (WHERE isfinite(wald)) = count(*)
  AND isfinite(stddev_samp(wald)) AND stddev_samp(wald) > 0.0
  THEN count(*) ELSE error('density requires 2 through 20000 finite nonconstant null Wald pivots') END AS usable
FROM active
"""
sql """
WITH stats AS (
  SELECT count(*) AS n, stddev_samp(wald) AS sd,
    (quantile_cont(wald, 0.75) - quantile_cont(wald, 0.25)) / 1.349 AS iqr_scale
  FROM active
), grid AS (
  SELECT CAST(i AS DOUBLE) / 20.0 AS wald_value,
    0.9 * CASE WHEN iqr_scale > 0.0 THEN least(sd, iqr_scale) ELSE sd END / pow(n, 0.2) AS bandwidth
  FROM stats CROSS JOIN range(-60, 61) AS points(i)
)
SELECT wald_value, avg(greatest(0.0, 1.0 - pow((wald_value - wald) / bandwidth, 2) / 5.0))
    * 3.0 / (4.0 * sqrt(5.0) * bandwidth) AS kde,
  exp(-0.5 * wald_value * wald_value) / sqrt(2.0 * pi()) AS standard_normal, bandwidth
FROM grid CROSS JOIN active
GROUP BY wald_value, bandwidth ORDER BY wald_value
""" into wald_density
export density.csv
sql """
SELECT *, CASE WHEN wald_value = -3.0 THEN kde END AS density FROM active ORDER BY wald_value
""" into probit_wald_plot
label variable wald_value "Signed Wald statistic"
label variable density "Density"
label variable kde "Monte Carlo"
label variable standard_normal "Standard normal"
scatter density wald_value, lines(kde standard_normal) title("Null distribution of the probit Wald statistic") saving("figure_7_2.svg") noopen
