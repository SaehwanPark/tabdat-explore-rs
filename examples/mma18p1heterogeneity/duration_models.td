# Tables 18.1-2. Preserve the authors' full-time event and PH coefficient order.
run duration_source.td
nbreg censor1 reprate disrate ui rr_ui dr_ui logwage tenure slack abolpos explose stateur houshead married female child ychild nonwhite age schlt12 schgt12 smsa bluecoll mining constr transp trade fire services pubadmin year85 year87 year89 midatl encen wncen southatl escen wscen mountain pacific, offset(log_spell) robust
predict gamma_survival, pmf(0)

stset spell, failure(censor1)
streg reprate disrate ui rr_ui dr_ui logwage tenure slack abolpos explose stateur houshead married female child ychild nonwhite age schlt12 schgt12 smsa bluecoll mining constr transp trade fire services pubadmin year85 year87 year89 midatl encen wncen southatl escen wscen mountain pacific, dist(weibull) robust
predict weibull_survival, survival
streg reprate disrate ui rr_ui dr_ui logwage tenure slack abolpos explose stateur houshead married female child ychild nonwhite age schlt12 schgt12 smsa bluecoll mining constr transp trade fire services pubadmin year85 year87 year89 midatl encen wncen southatl escen wscen mountain pacific, dist(weibull) frailty(invgauss) robust
predict weibull_ig_survival, survival
streg reprate disrate ui rr_ui dr_ui logwage tenure slack abolpos explose stateur houshead married female child ychild nonwhite age schlt12 schgt12 smsa bluecoll mining constr transp trade fire services pubadmin year85 year87 year89 midatl encen wncen southatl escen wscen mountain pacific, dist(exponential) frailty(invgauss) robust
predict ig_xb, xb
predict ig_hazard, hazard
predict ig_cumulative, cumhaz
predict ig_survival, survival

# Ten percentage points in the replacement rate when UI is one.
lincom 0.1 * reprate + 0.1 * rr_ui, hr
test reprate + rr_ui = 0
summarize gamma_survival weibull_survival weibull_ig_survival ig_survival
export duration_models.csv
