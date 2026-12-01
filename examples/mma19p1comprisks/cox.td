# Table 19.3 cause-specific Cox fits and Figure 19.2 cumulative hazards.
use duration.csv
isid source_row
sql """
SELECT CASE WHEN COUNT(*) <= 40 OR COUNT(*) FILTER (WHERE NOT COALESCE(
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
  OR SUM(censor1) < 1 OR SUM(censor2) < 1 OR SUM(censor3) < 1
  THEN error('competing Cox needs positive complete times, the full finite design and all three nonoverlapping event indicators')
  ELSE COUNT(*) END AS spells,
  SUM(censor1) AS full_time_events, SUM(censor2) AS part_time_events,
  SUM(censor3) AS unknown_job_events, SUM(censor4) AS still_jobless,
  COUNT(*) FILTER (WHERE censor1 + censor2 + censor3 + censor4 = 0) AS uncoded_status,
  SUM(spell) AS intervals_at_risk
FROM active
"""
sql """
SELECT *, reprate * ui AS rr_ui, disrate * ui AS dr_ui FROM active ORDER BY source_row
""" into competing_cox_design
sql """
SELECT spell, 0.0::DOUBLE AS reprate, 0.0 AS disrate, 0.0 AS ui,
  0.0 AS rr_ui, 0.0 AS dr_ui, 0.0 AS logwage, 0.0 AS tenure,
  0.0 AS slack, 0.0 AS abolpos, 0.0 AS explose, 0.0 AS stateur,
  0.0 AS houshead, 0.0 AS married, 0.0 AS female, 0.0 AS child,
  0.0 AS ychild, 0.0 AS nonwhite, 0.0 AS age, 0.0 AS schlt12,
  0.0 AS schgt12, 0.0 AS smsa, 0.0 AS bluecoll, 0.0 AS mining,
  0.0 AS constr, 0.0 AS transp, 0.0 AS trade, 0.0 AS fire,
  0.0 AS services, 0.0 AS pubadmin, 0.0 AS year85, 0.0 AS year87,
  0.0 AS year89, 0.0 AS midatl, 0.0 AS encen, 0.0 AS wncen,
  0.0 AS southatl, 0.0 AS escen, 0.0 AS wscen, 0.0 AS mountain, 0.0 AS pacific
FROM (SELECT spell FROM active UNION SELECT 0.0) AS times ORDER BY spell
""" into zero_covariates

use competing_cox_design
stcox spell reprate disrate ui rr_ui dr_ui logwage tenure slack abolpos explose stateur houshead married female child ychild nonwhite age schlt12 schgt12 smsa bluecoll mining constr transp trade fire services pubadmin year85 year87 year89 midatl encen wncen southatl escen wscen mountain pacific, failure(censor1) robust
predict full_time_xb, xb
predict full_time_h, cumhaz
use zero_covariates
predict full_time, cumhaz

use competing_cox_design
stcox spell reprate disrate ui rr_ui dr_ui logwage tenure slack abolpos explose stateur houshead married female child ychild nonwhite age schlt12 schgt12 smsa bluecoll mining constr transp trade fire services pubadmin year85 year87 year89 midatl encen wncen southatl escen wscen mountain pacific, failure(censor2) robust
predict part_time_xb, xb
predict part_time_h, cumhaz
use zero_covariates
predict part_time, cumhaz

use competing_cox_design
stcox spell reprate disrate ui rr_ui dr_ui logwage tenure slack abolpos explose stateur houshead married female child ychild nonwhite age schlt12 schgt12 smsa bluecoll mining constr transp trade fire services pubadmin year85 year87 year89 midatl encen wncen southatl escen wscen mountain pacific, failure(censor3) robust
predict unknown_job_xb, xb
predict unknown_job_h, cumhaz
use zero_covariates
predict unknown_job, cumhaz

use competing_cox_design
sql """
SELECT source_row, spell, censor1, censor2, censor3, censor4,
  full_time_xb, full_time_h, part_time_xb, part_time_h, unknown_job_xb, unknown_job_h
FROM active ORDER BY source_row
""" into competing_cox_predictions
export competing_cox_predictions.csv

use zero_covariates
sql """
SELECT spell, full_time, part_time, unknown_job FROM active ORDER BY spell
""" into competing_cox_baselines
export competing_cox_baselines.csv
sql """
WITH previous AS (
  SELECT *, lag(full_time) OVER (ORDER BY spell) AS prior_full,
    lag(part_time) OVER (ORDER BY spell) AS prior_part,
    lag(unknown_job) OVER (ORDER BY spell) AS prior_unknown
  FROM active
), steps AS (
  SELECT spell, 0 AS phase, prior_full AS full_time, prior_part AS part_time,
    prior_unknown AS unknown_job, NULL::DOUBLE AS origin FROM previous WHERE spell > 0
  UNION ALL
  SELECT spell, 1, full_time, part_time, unknown_job,
    CASE WHEN spell = 0 THEN 0.0 ELSE NULL END FROM previous
)
SELECT * FROM steps ORDER BY spell, phase
""" into competing_cox_steps
label variable spell "Unemployment duration (two-week intervals)"
label variable origin "Baseline cumulative hazard at zero covariates"
label variable full_time "Full-time job"
label variable part_time "Part-time job"
label variable unknown_job "Unknown job type"
scatter origin spell, lines(full_time part_time unknown_job) title("Cause-specific Cox baseline cumulative hazards") saving("figure_19_2.svg") noopen
