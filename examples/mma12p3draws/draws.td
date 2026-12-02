# Figures 12.2 and 12.3. Inverse transformation and the accept-reject envelope.
use inverse_draw.csv
sql """
WITH supplied AS (
  SELECT try_cast(uniform_value AS DOUBLE) AS u FROM active
), validated AS (
  SELECT CASE WHEN count(*) = 1 AND count(*) FILTER (WHERE u > 0 AND u < 1) = 1
    THEN min(u) ELSE error('inverse transformation requires one uniform value strictly between zero and one')
    END AS uniform_value
  FROM supplied
), complement AS (
  SELECT uniform_value, 1.0 - uniform_value AS p FROM validated
), quantile AS (
  SELECT uniform_value, CASE WHEN p = 1.0 THEN uniform_value
    ELSE -ln(p) * (uniform_value / (1.0 - p)) END AS exponential_quantile
  FROM complement
)
SELECT uniform_value, exponential_quantile, round(exponential_quantile, 2) AS displayed_quantile,
  1.0 - exp(-round(exponential_quantile, 2)) AS cdf_at_displayed_quantile
FROM quantile
""" into inverse_summary
export inverse_summary.csv

sql """
WITH grid AS (
  SELECT CAST(i AS DOUBLE) / 20.0 AS x, i FROM range(1, 101) AS points(i)
  UNION ALL SELECT exponential_quantile, 101 FROM active
  UNION ALL SELECT exponential_quantile, 102 FROM active
)
SELECT x, CASE WHEN i <= 100 THEN 1.0 - exp(-x) ELSE uniform_value END AS cdf,
  uniform_value AS uniform_guide,
  CASE WHEN i = 101 THEN 0.0 WHEN i = 102 THEN 1.0 END AS quantile_guide,
  CASE WHEN i = 101 THEN uniform_value END AS probability, i
FROM grid CROSS JOIN active ORDER BY x, i
""" into inverse_plot
sql """SELECT x, cdf FROM active WHERE i <= 100 ORDER BY i""" into inverse_grid
export inverse_grid.csv
use inverse_plot
label variable x "Random variable x"
label variable probability "Transformed draw"
label variable cdf "Standard exponential CDF"
label variable uniform_guide "Uniform draw"
label variable quantile_guide "Exponential quantile"
scatter probability x, lines(cdf uniform_guide quantile_guide) title("Inverse transformation method") saving("figure_12_2.svg") noopen

sql """
WITH grid AS (
  SELECT CAST(i AS DOUBLE) / 10.0 - 0.05 AS x FROM range(1, 102) AS points(i)
), target AS (
  SELECT x, exp(-0.5 * pow(x - 4.0, 2)) / sqrt(2.0 * pi()) AS target_density FROM grid
), curves AS (
  SELECT x, target_density, 1.5 * target_density + 0.005 AS envelope FROM target
)
SELECT x, target_density, envelope, target_density / envelope AS acceptance_ratio
FROM curves ORDER BY x
""" into envelope_grid
export envelope_grid.csv
sql """
SELECT *, CASE WHEN row_number() OVER (ORDER BY x) = 1 THEN target_density END AS density
FROM active ORDER BY x
""" into envelope_plot
label variable x "Random variable x"
label variable density "Density at first grid point"
label variable target_density "Target density"
label variable envelope "Envelope"
scatter density x, lines(target_density envelope) title("Accept-reject method") saving("figure_12_3.svg") noopen
