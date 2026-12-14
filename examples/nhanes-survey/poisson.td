# Respondent-weighted number of other people in the household.
use nhanes2d.dta
keep sampl psu strata finalwgt houssiz age female rural
generate others = houssiz - 1
generate decade = (age - 40) / 10
generate square = decade * decade
svyset psu [pweight=finalwgt], strata(strata)
svy: poisson others decade square female rural
lincom decade + square
test decade square
predict poisson_full_xb, xb interval
predict poisson_full_xb_se, stdp
predict poisson_full_mu, mu interval
predict poisson_full_mu_se, mu se

svy, subpop(rural): poisson others decade square female
lincom decade + square
test decade square
svyset, clear
drop psu strata finalwgt houssiz age
predict poisson_sub_xb, xb interval
predict poisson_sub_xb_se, stdp
predict poisson_sub_mu, mu interval
predict poisson_sub_mu_se, mu se
export poisson_native.csv
