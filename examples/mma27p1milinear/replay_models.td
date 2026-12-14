# Compare the complete simulated design, deletion and one mean fill.
sql """SELECT min(case_id) AS benchmark_case FROM active"""
regress y x1 x2
estimates store full_ols
regress y linear_x1 linear_x2
estimates store observed_ols
regress y linear_fill1 linear_fill2
estimates store filled_ols
estimates table full_ols observed_ols filled_ols
estimates drop full_ols observed_ols filled_ols

logit event x1 x2
estimates store full_logit
logit event logit_x1 logit_x2
estimates store observed_logit
logit event logit_fill1 logit_fill2
estimates store filled_logit
estimates table full_logit observed_logit filled_logit
estimates drop full_logit observed_logit filled_logit
