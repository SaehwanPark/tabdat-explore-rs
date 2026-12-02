# Figures 9.5–9.7 on the archived 100-row equally spaced design.
use sample.csv
isid source_row
sql """
SELECT CASE WHEN COUNT(*) <> 100 OR MIN(source_row) <> 1 OR MAX(source_row) <> 100
  OR COUNT(*) FILTER (WHERE NOT coalesce(isfinite(y) AND isfinite(x)
    AND isfinite(source_row) AND source_row = floor(source_row) AND x = source_row,FALSE)) > 0
THEN error('Chapter 9 smoothing requires 100 finite rows with unique x = source_row = 1,...,100')
ELSE COUNT(*) END AS observations
FROM active
"""
sql """
SELECT source_row, y, x, x*x AS x_squared, x*x*x AS x_cubed
FROM active ORDER BY source_row
""" into design
regress y x
predict linear_fit, xb
regress y x x_squared x_cubed
predict cubic_fit, xb
lowess y x, gen(lowess_25) bandwidth=0.25

# The windows shrink at each boundary. The rectangular kernel uses distance.
sql """
WITH kernel AS (
  SELECT grid.x, AVG(observed.y) AS uniform_12
  FROM active grid JOIN active observed ON abs(observed.x - grid.x) <= 12
  GROUP BY grid.x
)
SELECT d.source_row, d.y, d.x,
  AVG(d.y) OVER neighborhood_5 AS knn_5,
  AVG(d.y) OVER neighborhood_25 AS knn_25,
  k.uniform_12,
  d.linear_fit, d.cubic_fit, d.lowess_25,
  (d.lowess_25 - LAG(d.lowess_25) OVER ordered) / (d.x - LAG(d.x) OVER ordered) AS lowess_difference,
  (d.cubic_fit - LAG(d.cubic_fit) OVER ordered) / (d.x - LAG(d.x) OVER ordered) AS cubic_difference,
  COUNT(*) OVER neighborhood_5 AS neighbors_5,
  COUNT(*) OVER neighborhood_25 AS neighbors_25
FROM active d JOIN kernel k USING (x)
WINDOW ordered AS (ORDER BY d.x),
  neighborhood_5 AS (ordered ROWS BETWEEN 2 PRECEDING AND 2 FOLLOWING),
  neighborhood_25 AS (ordered ROWS BETWEEN 12 PRECEDING AND 12 FOLLOWING)
ORDER BY d.source_row
""" into smoothing
export smoothing.csv

label variable x "Regressor x"
label variable y "Observed response"
label variable knn_5 "Running mean, k = 5"
label variable knn_25 "Running mean, k = 25"
label variable linear_fit "Linear OLS"
label variable cubic_fit "Cubic OLS"
label variable lowess_25 "LOWESS, span 0.25"
label variable lowess_difference "LOWESS backward slope"
label variable cubic_difference "Cubic OLS backward slope"
scatter y x, lines(knn_5 linear_fit knn_25) title("Centered Running Means and Linear OLS") saving("moving_averages.svg") noopen
scatter y x, lines(lowess_25 cubic_fit) title("LOWESS and Cubic OLS") saving("lowess_fit.svg") noopen
scatter lowess_difference x, lines(lowess_difference cubic_difference) title("Backward Slopes from LOWESS and Cubic OLS") saving("derivatives.svg") noopen
