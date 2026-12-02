# Table 19.2 exponential fits without frailty.
# The event/exposure likelihood uses one Poisson term per observed spell.

use duration.csv
isid source_row
sql """
SELECT CASE WHEN COUNT(*) <= 41 OR COUNT(*) FILTER (WHERE NOT COALESCE(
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
  THEN error('competing exponential needs positive complete times, the full finite design and all three nonoverlapping event indicators')
  ELSE COUNT(*) END AS spells,
  SUM(censor1) AS full_time_events, SUM(censor2) AS part_time_events,
  SUM(censor3) AS unknown_job_events, SUM(censor4) AS still_jobless,
  COUNT(*) FILTER (WHERE censor1 + censor2 + censor3 + censor4 = 0) AS uncoded_status,
  SUM(spell) AS intervals_at_risk,
  SUM(censor1 * ln(spell)) AS full_time_likelihood_offset,
  SUM(censor2 * ln(spell)) AS part_time_likelihood_offset,
  SUM(censor3 * ln(spell)) AS unknown_job_likelihood_offset
FROM active
"""
sql """
SELECT *, reprate * ui AS rr_ui, disrate * ui AS dr_ui, ln(spell) AS log_spell FROM active ORDER BY source_row
""" into competing_exponential_design

poisson censor1 reprate disrate ui rr_ui dr_ui logwage tenure slack abolpos explose stateur houshead married female child ychild nonwhite age schlt12 schgt12 smsa bluecoll mining constr transp trade fire services pubadmin year85 year87 year89 midatl encen wncen southatl escen wscen mountain pacific, offset(log_spell) robust
predict full_time_log_h, xb
predict full_time_h, n

poisson censor2 reprate disrate ui rr_ui dr_ui logwage tenure slack abolpos explose stateur houshead married female child ychild nonwhite age schlt12 schgt12 smsa bluecoll mining constr transp trade fire services pubadmin year85 year87 year89 midatl encen wncen southatl escen wscen mountain pacific, offset(log_spell) robust
predict part_time_log_h, xb
predict part_time_h, n

poisson censor3 reprate disrate ui rr_ui dr_ui logwage tenure slack abolpos explose stateur houshead married female child ychild nonwhite age schlt12 schgt12 smsa bluecoll mining constr transp trade fire services pubadmin year85 year87 year89 midatl encen wncen southatl escen wscen mountain pacific, offset(log_spell) robust
predict unknown_job_log_h, xb
predict unknown_job_h, n

sql """
SELECT source_row, spell, censor1, censor2, censor3, censor4,
  full_time_log_h - log_spell AS full_time_xb, full_time_h, exp(-full_time_h) AS full_time_survival,
  part_time_log_h - log_spell AS part_time_xb, part_time_h, exp(-part_time_h) AS part_time_survival,
  unknown_job_log_h - log_spell AS unknown_job_xb, unknown_job_h, exp(-unknown_job_h) AS unknown_job_survival
FROM active ORDER BY source_row
""" into competing_exponential_predictions
export competing_exponential_predictions.csv
