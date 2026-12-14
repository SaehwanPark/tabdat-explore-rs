# Table 19.2. Keep all exits in each risk set up to the recorded spell.
run ../mma18p1heterogeneity/duration_source.td
sql """
SELECT CASE WHEN SUM(censor2) = 0 OR SUM(censor3) = 0
  THEN error('All three re-employment causes need observed events')
  ELSE SUM(censor1 + censor2 + censor3) END AS total_transitions
FROM active
"""

stset spell, failure(censor1)
streg reprate disrate ui rr_ui dr_ui logwage tenure slack abolpos explose stateur houshead married female child ychild nonwhite age schlt12 schgt12 smsa bluecoll mining constr transp trade fire services pubadmin year85 year87 year89 midatl encen wncen southatl escen wscen mountain pacific, dist(exponential) robust
predict plain_xb1, xb
predict plain_hazard1, hazard
predict plain_cumhaz1, cumhaz
predict plain_net1, survival
streg reprate disrate ui rr_ui dr_ui logwage tenure slack abolpos explose stateur houshead married female child ychild nonwhite age schlt12 schgt12 smsa bluecoll mining constr transp trade fire services pubadmin year85 year87 year89 midatl encen wncen southatl escen wscen mountain pacific, dist(exponential) frailty(invgauss) robust
predict ig_xb1, xb
predict ig_hazard1, hazard
predict ig_cumhaz1, cumhaz
predict ig_net1, survival

stset spell, failure(censor2)
streg reprate disrate ui rr_ui dr_ui logwage tenure slack abolpos explose stateur houshead married female child ychild nonwhite age schlt12 schgt12 smsa bluecoll mining constr transp trade fire services pubadmin year85 year87 year89 midatl encen wncen southatl escen wscen mountain pacific, dist(exponential) robust
predict plain_xb2, xb
predict plain_hazard2, hazard
predict plain_cumhaz2, cumhaz
predict plain_net2, survival
streg reprate disrate ui rr_ui dr_ui logwage tenure slack abolpos explose stateur houshead married female child ychild nonwhite age schlt12 schgt12 smsa bluecoll mining constr transp trade fire services pubadmin year85 year87 year89 midatl encen wncen southatl escen wscen mountain pacific, dist(exponential) frailty(invgauss) robust
predict ig_xb2, xb
predict ig_hazard2, hazard
predict ig_cumhaz2, cumhaz
predict ig_net2, survival

stset spell, failure(censor3)
streg reprate disrate ui rr_ui dr_ui logwage tenure slack abolpos explose stateur houshead married female child ychild nonwhite age schlt12 schgt12 smsa bluecoll mining constr transp trade fire services pubadmin year85 year87 year89 midatl encen wncen southatl escen wscen mountain pacific, dist(exponential) robust
predict plain_xb3, xb
predict plain_hazard3, hazard
predict plain_cumhaz3, cumhaz
predict plain_net3, survival
streg reprate disrate ui rr_ui dr_ui logwage tenure slack abolpos explose stateur houshead married female child ychild nonwhite age schlt12 schgt12 smsa bluecoll mining constr transp trade fire services pubadmin year85 year87 year89 midatl encen wncen southatl escen wscen mountain pacific, dist(exponential) frailty(invgauss) robust
predict ig_xb3, xb
predict ig_hazard3, hazard
predict ig_cumhaz3, cumhaz
predict ig_net3, survival

# The product of net survivor functions gives survival without any of the three exits.
sql """
SELECT *,
  plain_net1 * plain_net2 * plain_net3 AS plain_survival,
  ig_net1 * ig_net2 * ig_net3 AS ig_survival,
  plain_hazard1 + plain_hazard2 + plain_hazard3 AS plain_hazard,
  ig_hazard1 + ig_hazard2 + ig_hazard3 AS ig_hazard
FROM active ORDER BY source_row
""" into competing_predictions
summarize plain_survival ig_survival plain_hazard ig_hazard
export exponential_risks.csv
