# Active data contain one row per source spell and three modeled residuals.
isid source_row
sql """
SELECT CASE WHEN COUNT(*) = 0 OR COUNT(*) FILTER (WHERE NOT COALESCE(
  typeof(source_row) = 'BIGINT' AND source_row > 0 AND censor1 IN (0,1)
  AND isfinite(spell) AND spell > 0
  AND isfinite(exponential) AND exponential > 0
  AND isfinite(weibull) AND weibull > 0
  AND isfinite(weibull_ig) AND weibull_ig > 0, FALSE
)) > 0 THEN error('Cox–Snell curves require positive finite residuals, source keys and an exact binary event')
ELSE COUNT(*) END AS spells, SUM(censor1) AS full_time_events FROM active
"""
sort source_row
export cox_snell_residuals.csv

sql """
WITH residuals AS (
  SELECT 'exponential' AS model_name, exponential AS residual, censor1 FROM active
  UNION ALL
  SELECT 'weibull', weibull, censor1 FROM active
  UNION ALL
  SELECT 'weibull_ig', weibull_ig, censor1 FROM active
), exits AS (
  SELECT model_name, residual, COUNT(*) AS exits, SUM(censor1)::BIGINT AS failures
  FROM residuals GROUP BY model_name, residual
), risks AS (
  SELECT model_name, residual, exits, failures,
    SUM(exits) OVER (PARTITION BY model_name ORDER BY residual DESC)::BIGINT AS at_risk
  FROM exits
), hazards AS (
  SELECT model_name, residual, at_risk, failures, exits - failures AS censored,
    SUM(CASE WHEN failures < at_risk THEN -ln(1.0 - failures / at_risk) ELSE 0.0 END)
      OVER (PARTITION BY model_name ORDER BY residual) AS finite_hazard
  FROM risks
)
SELECT model_name, residual, at_risk, failures, censored,
  CASE WHEN failures = at_risk THEN 0.0 ELSE exp(-finite_hazard) END AS survivor,
  CASE WHEN failures < at_risk THEN finite_hazard END AS cumulative_hazard
FROM hazards ORDER BY model_name, residual
""" into cox_snell_curves
export cox_snell_curves.csv

# Censor-only times hold the previous value. Draw the event jumps and
# extend the last horizontal segment through the final observed residual.
sql """
WITH vertices AS (
  SELECT model_name, residual, failures, cumulative_hazard
  FROM active
  QUALIFY failures > 0 OR row_number() OVER (PARTITION BY model_name ORDER BY residual DESC) = 1
), steps AS (
  SELECT DISTINCT model_name, 0.0 AS residual, 0 AS phase,
    0.0 AS origin, 0.0 AS empirical, 0.0 AS reference_line FROM vertices
  UNION ALL
  SELECT model_name, residual, 1, NULL::DOUBLE,
    lag(cumulative_hazard, 1, 0.0) OVER (PARTITION BY model_name ORDER BY residual),
    residual FROM vertices
  UNION ALL
  SELECT model_name, residual, 2, NULL::DOUBLE, cumulative_hazard, residual
  FROM vertices WHERE failures > 0
)
SELECT * FROM steps ORDER BY model_name, residual, phase
""" into cox_snell_steps

use cox_snell_steps
sql """
SELECT residual, origin, empirical, reference_line
FROM active WHERE model_name = 'exponential' ORDER BY residual, phase
""" into cox_snell_exponential_plot
label variable residual "Cox–Snell residual"
label variable origin "Negative log Kaplan–Meier survivor"
label variable empirical "Kaplan–Meier cumulative hazard"
label variable reference_line "Unit-slope reference"
scatter origin residual, lines(empirical reference_line) title("Exponential Cox–Snell residuals") saving("figure_18_2.svg") noopen

use cox_snell_steps
sql """
SELECT residual, origin, empirical, reference_line
FROM active WHERE model_name = 'weibull' ORDER BY residual, phase
""" into cox_snell_weibull_plot
label variable residual "Cox–Snell residual"
label variable origin "Negative log Kaplan–Meier survivor"
label variable empirical "Kaplan–Meier cumulative hazard"
label variable reference_line "Unit-slope reference"
scatter origin residual, lines(empirical reference_line) title("Weibull Cox–Snell residuals") saving("figure_18_4.svg") noopen

use cox_snell_steps
sql """
SELECT residual, origin, empirical, reference_line
FROM active WHERE model_name = 'weibull_ig' ORDER BY residual, phase
""" into cox_snell_weibull_ig_plot
label variable residual "Cox–Snell residual"
label variable origin "Negative log Kaplan–Meier survivor"
label variable empirical "Kaplan–Meier cumulative hazard"
label variable reference_line "Unit-slope reference"
scatter origin residual, lines(empirical reference_line) title("Weibull with inverse-Gaussian frailty Cox–Snell residuals") saving("figure_18_5.svg") noopen
