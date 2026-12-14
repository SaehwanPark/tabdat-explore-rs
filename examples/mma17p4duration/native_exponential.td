# Table 17.8, exponential proportional hazards for full-time re-employment.
use duration.csv
isid source_row
sql """
SELECT CASE WHEN COUNT(*)<=41 OR SUM(censor1)<=0 OR COUNT(*) FILTER (WHERE NOT coalesce(
  isfinite(source_row) AND source_row>0 AND source_row=floor(source_row)
  AND isfinite(spell) AND spell>0
  AND isfinite(censor1) AND isfinite(censor2) AND isfinite(censor3) AND isfinite(censor4)
  AND censor1 IN (0,1) AND censor2 IN (0,1) AND censor3 IN (0,1) AND censor4 IN (0,1)
  AND censor1+censor2+censor3+censor4<=1 AND ui IN (0,1)
  AND isfinite(ui) AND isfinite(reprate) AND isfinite(disrate) AND isfinite(logwage)
  AND isfinite(tenure) AND isfinite(slack) AND isfinite(abolpos) AND isfinite(explose)
  AND isfinite(stateur) AND isfinite(houshead) AND isfinite(married) AND isfinite(female)
  AND isfinite(child) AND isfinite(ychild) AND isfinite(nonwhite) AND isfinite(age)
  AND isfinite(schlt12) AND isfinite(schgt12) AND isfinite(smsa) AND isfinite(bluecoll)
  AND isfinite(mining) AND isfinite(constr) AND isfinite(transp) AND isfinite(trade)
  AND isfinite(fire) AND isfinite(services) AND isfinite(pubadmin)
  AND isfinite(year85) AND isfinite(year87) AND isfinite(year89) AND isfinite(midatl)
  AND isfinite(encen) AND isfinite(wncen) AND isfinite(southatl) AND isfinite(escen)
  AND isfinite(wscen) AND isfinite(mountain) AND isfinite(pacific),FALSE))>0
THEN error('Exponential workflow requires N>41, positive complete finite times, finite full design including stateur, valid source_row/ui, nonoverlapping censor1..4 (all-zero allowed) and observed full-time events')
ELSE COUNT(*) END AS spells,SUM(censor1) AS full_time_events,SUM(spell) AS intervals_at_risk,
  'Exponential full-time cause-specific hazard, not all-cause survival or causal UI effect' AS analysis
FROM active
"""
sql """SELECT *, reprate*ui AS rr_ui,disrate*ui AS dr_ui,ui AS original_ui FROM active ORDER BY source_row""" into exponential_design
stset spell, fail(censor1=1)
streg reprate disrate ui rr_ui dr_ui logwage tenure slack abolpos explose stateur houshead married female child ychild nonwhite age schlt12 schgt12 smsa bluecoll mining constr transp trade fire services pubadmin year85 year87 year89 midatl encen wncen southatl escen wscen mountain pacific, nohr robust dist(exponential)
predict log_hazard, xb
predict hazard, hazard
predict cumulative_hazard, cumhaz
predict net_survival, survival

# Vary UI and both interaction terms together. Restore every source row.
replace ui = 0
replace rr_ui = reprate*ui
replace dr_ui = disrate*ui
predict ui0_hazard, hazard
replace ui = 1
replace rr_ui = reprate*ui
replace dr_ui = disrate*ui
predict ui1_hazard, hazard
replace ui = original_ui
replace rr_ui = reprate*ui
replace dr_ui = disrate*ui
sql """
SELECT *,1/hazard AS mean_net_duration,ui1_hazard/ui0_hazard AS ui_hazard_ratio,
  exp(-10*hazard) AS net_survival_10,exp(-10*ui0_hazard) AS ui0_net_survival_10,
  exp(-10*ui1_hazard) AS ui1_net_survival_10,
  censor1-cumulative_hazard AS event_score_residual
FROM active ORDER BY source_row
""" into exponential_points
export exponential_points.csv
sql """SELECT ui,COUNT(*) AS spells,SUM(censor1) AS full_time_events,SUM(cumulative_hazard) AS fitted_integrated_events,SUM(event_score_residual) AS score_balance FROM active GROUP BY ui ORDER BY ui"""
