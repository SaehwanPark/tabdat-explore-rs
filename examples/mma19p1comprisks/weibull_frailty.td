# Table 19.3 Weibull fits with unshared inverse-Gaussian frailty.

use duration.csv
isid source_row
sql """
SELECT CASE WHEN COUNT(*) <= 43 OR COUNT(*) FILTER (WHERE NOT COALESCE(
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
  THEN error('competing Weibull frailty needs positive complete times, the full finite design and all three nonoverlapping event indicators')
  ELSE COUNT(*) END AS spells,
  SUM(censor1) AS full_time_events, SUM(censor2) AS part_time_events,
  SUM(censor3) AS unknown_job_events, SUM(censor4) AS still_jobless,
  COUNT(*) FILTER (WHERE censor1 + censor2 + censor3 + censor4 = 0) AS uncoded_status,
  SUM(spell) AS intervals_at_risk
FROM active
"""
sql """
SELECT *, reprate * ui AS rr_ui, disrate * ui AS dr_ui FROM active ORDER BY source_row
""" into competing_weibull_frailty_design

streg spell reprate disrate ui rr_ui dr_ui logwage tenure slack abolpos explose stateur houshead married female child ychild nonwhite age schlt12 schgt12 smsa bluecoll mining constr transp trade fire services pubadmin year85 year87 year89 midatl encen wncen southatl escen wscen mountain pacific, failure(censor1) dist(weibull) frailty(invgauss) robust
predict full_time_xb, xb
predict full_time_hazard, hazard
predict full_time_h, cumhaz
predict full_time_survival, survival

streg spell reprate disrate ui rr_ui dr_ui logwage tenure slack abolpos explose stateur houshead married female child ychild nonwhite age schlt12 schgt12 smsa bluecoll mining constr transp trade fire services pubadmin year85 year87 year89 midatl encen wncen southatl escen wscen mountain pacific, failure(censor2) dist(weibull) frailty(invgauss) robust
predict part_time_xb, xb
predict part_time_hazard, hazard
predict part_time_h, cumhaz
predict part_time_survival, survival

streg spell reprate disrate ui rr_ui dr_ui logwage tenure slack abolpos explose stateur houshead married female child ychild nonwhite age schlt12 schgt12 smsa bluecoll mining constr transp trade fire services pubadmin year85 year87 year89 midatl encen wncen southatl escen wscen mountain pacific, failure(censor3) dist(weibull) frailty(invgauss) robust
predict unknown_job_xb, xb
predict unknown_job_hazard, hazard
predict unknown_job_h, cumhaz
predict unknown_job_survival, survival

sql """
SELECT source_row, spell, censor1, censor2, censor3, censor4,
  full_time_xb, full_time_hazard, full_time_h, full_time_survival,
  part_time_xb, part_time_hazard, part_time_h, part_time_survival,
  unknown_job_xb, unknown_job_hazard, unknown_job_h, unknown_job_survival
FROM active ORDER BY source_row
""" into competing_weibull_frailty_predictions
export competing_weibull_frailty_predictions.csv
