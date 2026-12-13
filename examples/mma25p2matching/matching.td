# MMA 25.6. Rebuild the assignment logits and keep each specification separate.
run matching_design.td
logit treat age_s age_s2 educ_s educ_s2 marr nodegree black hisp re74_s re75_s re74_s2 u74 u75 u74hisp
estimates store dw02
predict p02, pr
logit treat age_s age_s2 educ_s educ_s2 marr nodegree black hisp re74_s re75_s re74_s2 u74 u75 u74hisp re75_s2
estimates store dw02extra
predict p02extra, pr
logit treat age_s age_s2 educ_s educ_s2 marr nodegree black hisp re74_s re75_s re74_s2 re75_s2 u74black
estimates store dw99
predict p99, pr
estimates table dw02 dw02extra dw99

# DW02 corrected
psmatch re78 treat p02, nearest comsup
psmatch re78 treat p02, radius(0.001) comsup
psmatch re78 treat p02, radius(0.0001) comsup
psmatch re78 treat p02, radius(0.00001) comsup
psmatch re78 treat p02, strata(5) comsup
psmatch re78 treat p02, kernel(0.06) comsup

# DW02 with the extra squared 1975 earnings regressor
psmatch re78 treat p02extra, nearest comsup
psmatch re78 treat p02extra, radius(0.001) comsup
psmatch re78 treat p02extra, radius(0.0001) comsup
psmatch re78 treat p02extra, radius(0.00001) comsup
psmatch re78 treat p02extra, kernel(0.06) comsup

# DW99
psmatch re78 treat p99, nearest comsup
psmatch re78 treat p99, radius(0.001) comsup
psmatch re78 treat p99, radius(0.0001) comsup
psmatch re78 treat p99, radius(0.00001) comsup
psmatch re78 treat p99, strata(200) comsup
psmatch re78 treat p99, kernel(0.06) comsup
export matching_scores.csv
