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
SELECT 'exponential' AS model_name, exponential AS residual, censor1 FROM active
UNION ALL
SELECT 'weibull', weibull, censor1 FROM active
UNION ALL
SELECT 'weibull_ig', weibull_ig, censor1 FROM active
""" into cox_snell_long
run km_tables.td
use cox_snell_curves
export cox_snell_curves.csv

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
