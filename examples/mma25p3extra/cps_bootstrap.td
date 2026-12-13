# Restart one explicit native stream for each CPS assignment design.
# The original log does not publish draw indices.
run cps_design.td

# DW02
bootstrap re78 treat age_s age_s2 age_s3 edu_s edu_s2 married nodegree black hisp re74_s re75_s u74 u75 edu_re74, model(psmatch) seed(10101) reps(200) nearest radii(0.0001) kernel(0.06) strata(5) comsup

# DW99
bootstrap re78 treat age_s age_s2 edu_s edu_s2 nodegree married black hisp re74_s re75_s u74 u75 edu_re74 age_s3, model(psmatch) seed(10101) reps(200) nearest radii(0.0001) kernel(0.06) strata(5) comsup

# BI02
bootstrap re78 treat age_s age_s2 edu_s edu_s2 married black hisp re74_s re75_s re74_s2 re75_s2 blacku74, model(psmatch) seed(10101) reps(200) nearest radii(0.0001) kernel(0.06) strata(5) comsup
