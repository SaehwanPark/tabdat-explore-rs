# Stata's NHANES II survey regression. age2 contains age squared.
use nhanes2f.dta
svyset psuid [pweight=finalwgt], strata(stratid)
svy: regress zinc age age2 weight female black orace rural
lincom age + 80 * age2
test age age2
predict full_mean, xb interval
predict full_se, stdp
svy, subpop(female): regress zinc age age2 weight black orace rural
lincom age + 80 * age2
test age age2
# Regression uses complete members. Scoring uses the current explanatory columns.
svyset, clear
keep sampl age age2 weight female black orace rural full_mean full_mean_lower full_mean_upper full_se
predict sub_mean, xb interval
predict sub_se, stdp
export survey_predictions.csv
