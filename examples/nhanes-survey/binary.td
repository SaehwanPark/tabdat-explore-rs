# High blood pressure in NHANES II. Stata SVY estimation example 2,
# then repeat with survey probit and score the current rows.
use nhanes2d.dta
keep sampl psu strata finalwgt highbp height weight age female
svyset psu [pweight=finalwgt], strata(strata)

svy: logistic highbp height weight age female
lincom 10 * age
test height weight
predict logit_full_xb, xb interval
predict logit_full_xb_se, stdp
predict logit_full_pr, pr interval
predict logit_full_pr_se, pr se

svy, subpop(female): logistic highbp height weight age
lincom 10 * age
test height weight
predict logit_sub_xb, xb interval
predict logit_sub_xb_se, stdp
predict logit_sub_pr, pr interval
predict logit_sub_pr_se, pr se

svy: probit highbp height weight age female
lincom 10 * age
test height weight
predict probit_full_xb, xb interval
predict probit_full_xb_se, stdp
predict probit_full_pr, pr interval
predict probit_full_pr_se, pr se

svy, subpop(female): probit highbp height weight age
lincom 10 * age
test height weight
# Only the current covariates are needed for prediction.
svyset, clear
drop psu strata finalwgt highbp
predict probit_sub_xb, xb interval
predict probit_sub_xb_se, stdp
predict probit_sub_pr, pr interval
predict probit_sub_pr_se, pr se

export binary_native.csv
