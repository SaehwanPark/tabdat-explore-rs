# Compare the complete simulated design, deletion and one mean fill.
sql """SELECT min(case_id) AS benchmark_case FROM active"""
regress y x1 x2
estimates store full_ols
lincom intercept
lincom x1
lincom x2
predict full_ols_mean, xb
regress y linear_x1 linear_x2
estimates store observed_ols
lincom intercept
lincom linear_x1
lincom linear_x2
predict observed_ols_mean, xb
regress y linear_fill1 linear_fill2
estimates store filled_ols
lincom intercept
lincom linear_fill1
lincom linear_fill2
predict filled_ols_mean, xb
estimates table full_ols observed_ols filled_ols
estimates drop full_ols observed_ols filled_ols

logit event x1 x2
estimates store full_logit
predict full_logit_pr, pr
logit event logit_x1 logit_x2
estimates store observed_logit
predict observed_logit_pr, pr
logit event logit_fill1 logit_fill2
estimates store filled_logit
predict filled_logit_pr, pr
estimates table full_logit observed_logit filled_logit
estimates drop full_logit observed_logit filled_logit
