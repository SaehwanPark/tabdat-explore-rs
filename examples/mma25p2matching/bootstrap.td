# MMA Table 25.6. Restart one local stream for each assignment design.
# Within each command, all methods share the same ordered IID row draws.
run matching_design.td

# DW02 corrected
bootstrap re78 treat age_s age_s2 educ_s educ_s2 marr nodegree black hisp re74_s re75_s re74_s2 u74 u75 u74hisp, model(psmatch) seed(10101) reps(200) nearest radii(0.001 0.0001 0.00001) kernel(0.06) strata(5) comsup

# DW02 plus squared 1975 earnings
bootstrap re78 treat age_s age_s2 educ_s educ_s2 marr nodegree black hisp re74_s re75_s re74_s2 u74 u75 u74hisp re75_s2, model(psmatch) seed(10101) reps(200) nearest radii(0.001 0.0001 0.00001) kernel(0.06) comsup

# DW99
bootstrap re78 treat age_s age_s2 educ_s educ_s2 marr nodegree black hisp re74_s re75_s re74_s2 re75_s2 u74black, model(psmatch) seed(10101) reps(200) nearest radii(0.001 0.0001 0.00001) kernel(0.06) strata(200) comsup
