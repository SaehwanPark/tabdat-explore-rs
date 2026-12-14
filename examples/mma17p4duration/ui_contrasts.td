# Compare UI receipt at r = 0.5 and d = 0.1 on the Table 17.9 design.
use duration.csv
isid source_row
sql """
SELECT CASE WHEN COUNT(*)<=42 OR SUM(censor1)<=0 OR COUNT(*) FILTER (WHERE NOT coalesce(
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
THEN error('Hazard ratios require N>42, positive complete finite times, finite full design including stateur, valid source_row/ui, nonoverlapping censor1..4 (all-zero allowed) and observed full-time events')
ELSE COUNT(*) END AS spells,SUM(censor1) AS full_time_events,SUM(spell) AS intervals_at_risk,
  'Full-time cause-specific hazard, not all-cause survival or causal UI effect' AS analysis
FROM active
"""
sql """SELECT *, reprate*ui AS rr_ui,disrate*ui AS dr_ui FROM active ORDER BY source_row""" into hazard_design
stset spell, fail(censor1=1)
streg reprate disrate ui rr_ui dr_ui logwage tenure slack abolpos explose stateur houshead married female child ychild nonwhite age schlt12 schgt12 smsa bluecoll mining constr transp trade fire services pubadmin year85 year87 year89 midatl encen wncen southatl escen wscen mountain pacific, hr robust dist(exponential)
lincom ui + 0.5 * rr_ui + 0.1 * dr_ui, hr
test rr_ui dr_ui
test ui rr_ui dr_ui
streg reprate disrate ui rr_ui dr_ui logwage tenure slack abolpos explose stateur houshead married female child ychild nonwhite age schlt12 schgt12 smsa bluecoll mining constr transp trade fire services pubadmin year85 year87 year89 midatl encen wncen southatl escen wscen mountain pacific, hr robust dist(weibull)
lincom ui + 0.5 * rr_ui + 0.1 * dr_ui, hr
test rr_ui dr_ui
test ui rr_ui dr_ui
streg reprate disrate ui rr_ui dr_ui logwage tenure slack abolpos explose stateur houshead married female child ychild nonwhite age schlt12 schgt12 smsa bluecoll mining constr transp trade fire services pubadmin year85 year87 year89 midatl encen wncen southatl escen wscen mountain pacific, hr robust dist(gompertz)
lincom ui + 0.5 * rr_ui + 0.1 * dr_ui, hr
test rr_ui dr_ui
test ui rr_ui dr_ui
stcox reprate disrate ui rr_ui dr_ui logwage tenure slack abolpos explose stateur houshead married female child ychild nonwhite age schlt12 schgt12 smsa bluecoll mining constr transp trade fire services pubadmin year85 year87 year89 midatl encen wncen southatl escen wscen mountain pacific, hr robust
lincom ui + 0.5 * rr_ui + 0.1 * dr_ui, hr
test rr_ui dr_ui
test ui rr_ui dr_ui
