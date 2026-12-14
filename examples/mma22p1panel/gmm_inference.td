use panel_gmm_design.csv
isid id year
ivregress gmm dlnhr, endog(dlnwg dkids dageh dagesq ddisab) iv(kidsl1 agehl1 agesql1 disabl1 agehl2 kidsl2 agesql2 disabl2 lnwgl2) noconstant cluster(id)
estimates store base
estat overid
lincom 0.1*dlnwg + dkids
test (dlnwg=0.1) (dkids=0)
predict se, stdp
predict fit, xb interval
export panel_profiles.csv
use stacked_gmm_design.csv
isid id year
ivregress gmm dlnhr, endog(dlnwg dkids dageh dagesq ddisab) iv(z1y1 z2y1 z3y1 z4y1 z5y1 z6y1 z7y1 z8y1 z9y1 z1y2 z2y2 z3y2 z4y2 z5y2 z6y2 z7y2 z8y2 z9y2 z1y3 z2y3 z3y3 z4y3 z5y3 z6y3 z7y3 z8y3 z9y3 z1y4 z2y4 z3y4 z4y4 z5y4 z6y4 z7y4 z8y4 z9y4 z1y5 z2y5 z3y5 z4y5 z5y5 z6y5 z7y5 z8y5 z9y5 z1y6 z2y6 z3y6 z4y6 z5y6 z6y6 z7y6 z8y6 z9y6 z1y7 z2y7 z3y7 z4y7 z5y7 z6y7 z7y7 z8y7 z9y7 z1y8 z2y8 z3y8 z4y8 z5y8 z6y8 z7y8 z8y8 z9y8) noconstant cluster(id)
estimates store stacked
estat overid
lincom 0.1*dlnwg + dkids
test (dlnwg=0.1) (dkids=0)
predict se, stdp
predict fit, xb interval
export stacked_profiles.csv
estimates table base stacked
