# Table 18.1 and Figure 18.3. The 0/1 NB2 event/exposure likelihood is exact.

use duration.csv
isid source_row
sql """
SELECT CASE WHEN COUNT(*) <= 42 OR COUNT(*) FILTER (WHERE NOT COALESCE(
  typeof(source_row) = 'BIGINT' AND source_row > 0 AND isfinite(spell) AND spell > 0
  AND censor1 IN (0,1) AND censor2 IN (0,1) AND censor3 IN (0,1) AND censor4 IN (0,1)
  AND censor1 + censor2 + censor3 + censor4 <= 1 AND ui IN (0,1)
  AND list_bool_and(list_transform(list_value(
    reprate, disrate, logwage, tenure, slack, abolpos, explose, stateur,
    houshead, married, female, child, ychild, nonwhite, age, schlt12, schgt12,
    smsa, bluecoll, mining, constr, transp, trade, fire, services, pubadmin,
    year85, year87, year89, midatl, encen, wncen, southatl, escen, wscen,
    mountain, pacific
  ), x -> x IS NOT NULL AND isfinite(x))), FALSE)) > 0
  OR SUM(censor1) < 1
  THEN error('exponential-gamma needs positive complete spell times, the full finite design and valid event indicators')
  ELSE COUNT(*) END AS spells,
  SUM(censor1) AS full_time_events, SUM(censor2) AS part_time_events,
  SUM(censor3) AS unknown_job_events, SUM(censor4) AS still_jobless,
  COUNT(*) FILTER (WHERE censor1 + censor2 + censor3 + censor4 = 0) AS uncoded_status,
  SUM(spell) AS intervals_at_risk,
  SUM(censor1 * ln(spell)) AS likelihood_offset
FROM active
"""
sql """
SELECT *, reprate * ui AS rr_ui, disrate * ui AS dr_ui, ln(spell) AS log_spell FROM active ORDER BY source_row
""" into exponential_gamma_design

nbreg censor1 reprate disrate ui rr_ui dr_ui logwage tenure slack abolpos explose stateur houshead married female child ychild nonwhite age schlt12 schgt12 smsa bluecoll mining constr transp trade fire services pubadmin year85 year87 year89 midatl encen wncen southatl escen wscen mountain pacific, offset(log_spell) robust
predict conditional_cumulative_hazard, n
predict survivor, pmf(0)

sql """
SELECT CASE WHEN COUNT(*) FILTER (WHERE NOT COALESCE(
  isfinite(conditional_cumulative_hazard) AND conditional_cumulative_hazard > 0
  AND isfinite(survivor) AND survivor > 0 AND survivor < 1, FALSE
)) > 0 THEN error('exponential-gamma requires finite positive hazards and representable residuals')
ELSE COUNT(*) END AS prediction_count FROM active
"""
sql """
SELECT source_row, spell, censor1, conditional_cumulative_hazard, survivor,
  -ln(survivor) AS exponential_gamma
FROM active ORDER BY source_row
""" into cox_snell_exponential_gamma_residuals
export cox_snell_exponential_gamma_residuals.csv

sql """
SELECT 'exponential_gamma' AS model_name, exponential_gamma AS residual, censor1 FROM active
""" into cox_snell_long
run km_tables.td
use cox_snell_curves
export cox_snell_exponential_gamma_curves.csv

use cox_snell_steps
label variable residual "Cox–Snell residual"
label variable origin "Negative log Kaplan–Meier survivor"
label variable empirical "Kaplan–Meier cumulative hazard"
label variable reference_line "Unit-slope reference"
scatter origin residual, lines(empirical reference_line) title("Exponential with gamma frailty Cox–Snell residuals") saving("figure_18_3.svg") noopen
