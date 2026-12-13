# MMA supplement 25.8. The two DW specifications use the same columns in a different order.
run cps_design.td
summarize treat age edu black hisp married nodegree re74 re75 re78 u74 u75 age2 age3 edu2 edure74 edre74age3
summarize treat age edu black hisp married nodegree re74 re75 re78 u74 u75 age2 age3 edu2 edure74 edre74age3 if treat == 0
summarize treat age edu black hisp married nodegree re74 re75 re78 u74 u75 age2 age3 edu2 edure74 edre74age3 if treat == 1

logit treat age_s age_s2 age_s3 edu_s edu_s2 married nodegree black hisp re74_s re75_s u74 u75 edu_re74
estimates store dw02
predict pdw02, pr
psbalance treat pdw02 age_s age_s2 age_s3 edu_s edu_s2 married nodegree black hisp re74_s re75_s u74 u75 edu_re74, blocks(5) comsup
psbalance treat pdw02 age_s age_s2 age_s3 edu_s edu_s2 married nodegree black hisp re74_s re75_s u74 u75 edu_re74, blocks(5)
psmatch re78 treat pdw02, nearest comsup
psmatch re78 treat pdw02, radius(0.0001) comsup
psmatch re78 treat pdw02, kernel(0.06) comsup
psmatch re78 treat pdw02, strata(5) comsup

logit treat age_s age_s2 edu_s edu_s2 nodegree married black hisp re74_s re75_s u74 u75 edu_re74 age_s3
estimates store dw99
predict pdw99, pr
psbalance treat pdw99 age_s age_s2 edu_s edu_s2 nodegree married black hisp re74_s re75_s u74 u75 edu_re74 age_s3, blocks(5) comsup
psbalance treat pdw99 age_s age_s2 edu_s edu_s2 nodegree married black hisp re74_s re75_s u74 u75 edu_re74 age_s3, blocks(5)
psmatch re78 treat pdw99, nearest comsup
psmatch re78 treat pdw99, radius(0.0001) comsup
psmatch re78 treat pdw99, kernel(0.06) comsup
psmatch re78 treat pdw99, strata(5) comsup

logit treat age_s age_s2 edu_s edu_s2 married black hisp re74_s re75_s re74_s2 re75_s2 blacku74
estimates store bi02
predict pbi02, pr
psbalance treat pbi02 age_s age_s2 edu_s edu_s2 married black hisp re74_s re75_s re74_s2 re75_s2 blacku74, blocks(5) comsup
psbalance treat pbi02 age_s age_s2 edu_s edu_s2 married black hisp re74_s re75_s re74_s2 re75_s2 blacku74, blocks(5)
psmatch re78 treat pbi02, nearest comsup
psmatch re78 treat pbi02, radius(0.0001) comsup
psmatch re78 treat pbi02, kernel(0.06) comsup
psmatch re78 treat pbi02, strata(5) comsup

estimates table dw02 dw99 bi02
export cps_scores.csv
