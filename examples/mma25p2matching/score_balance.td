# MMA 25.5 and the subsequent DW99 checks. Use the authors' two initial grids.
run matching_design.td
logit treat age_s age_s2 educ_s educ_s2 marr nodegree black hisp re74_s re75_s re74_s2 u74 u75 u74hisp
estimates store dw02
predict p02, pr
psbalance treat p02 age_s age_s2 educ_s educ_s2 marr nodegree black hisp re74_s re75_s re74_s2 u74 u75 u74hisp, blocks(5) alpha(0.005) comsup
psbalance treat p02 age_s age_s2 educ_s educ_s2 marr nodegree black hisp re74_s re75_s re74_s2 u74 u75 u74hisp, blocks(5) alpha(0.005)

logit treat age_s age_s2 educ_s educ_s2 marr nodegree black hisp re74_s re75_s re74_s2 re75_s2 u74black
estimates store dw99
predict p99, pr
psbalance treat p99 age_s age_s2 educ_s educ_s2 marr nodegree black hisp re74_s re75_s re74_s2 re75_s2 u74black, blocks(200) alpha(0.005) comsup
psbalance treat p99 age_s age_s2 educ_s educ_s2 marr nodegree black hisp re74_s re75_s re74_s2 re75_s2 u74black, blocks(200) alpha(0.005)
estimates table dw02 dw99
export nsw_scores.csv
