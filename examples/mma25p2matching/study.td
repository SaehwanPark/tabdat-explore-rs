# MMA Table 25.7. The study compares each trainee to the full pool, with replacement.
run score_inputs.td
logit treat age_s age_s2 educ_s educ_s2 marr nodegree black hisp re74_s re74_s2 re75_s re75_s2 u74_source u75_source u74hisp_source, noconstant
estimates store dw_raw
predict p_raw, pr
logit treat age_s age_s2 educ_s educ_s2 marr nodegree black hisp re74_s re74_s2 re75_s re75_s2 u74 u75 u74hisp, noconstant
estimates store dw_corrected
predict p_corrected, pr
logit treat age_s age_s2 educ_s educ_s2 marr nodegree black hisp re74_s re74_s2 re75_s re75_s2 u74_source u75_source u74hisp_source
estimates store dw_raw_int
predict p_raw_int, pr
logit treat age_s age_s2 educ_s educ_s2 marr nodegree black hisp re74_s re74_s2 re75_s re75_s2 u74 u75 u74hisp
estimates store dw_corrected_int
predict p_corrected_int, pr
estimates table dw_raw dw_corrected dw_raw_int dw_corrected_int
export study_scores.csv

# Only the coding and the intercept vary. No support restriction.
psmatch re78 treat p_raw, nearest ties(first)
psmatch re78 treat p_raw, radius(0.001) fallback(nearest) ties(first)
psmatch re78 treat p_raw, radius(0.0001) fallback(nearest) ties(first)
psmatch re78 treat p_raw, radius(0.00005) fallback(nearest) ties(first)
psmatch re78 treat p_raw, radius(0.00001) fallback(nearest) ties(first)

psmatch re78 treat p_corrected, nearest ties(first)
psmatch re78 treat p_corrected, radius(0.001) fallback(nearest) ties(first)
psmatch re78 treat p_corrected, radius(0.0001) fallback(nearest) ties(first)
psmatch re78 treat p_corrected, radius(0.00005) fallback(nearest) ties(first)
psmatch re78 treat p_corrected, radius(0.00001) fallback(nearest) ties(first)

psmatch re78 treat p_raw_int, nearest ties(first)
psmatch re78 treat p_raw_int, radius(0.001) fallback(nearest) ties(first)
psmatch re78 treat p_raw_int, radius(0.0001) fallback(nearest) ties(first)
psmatch re78 treat p_raw_int, radius(0.00005) fallback(nearest) ties(first)
psmatch re78 treat p_raw_int, radius(0.00001) fallback(nearest) ties(first)

psmatch re78 treat p_corrected_int, nearest ties(first)
psmatch re78 treat p_corrected_int, radius(0.001) fallback(nearest) ties(first)
psmatch re78 treat p_corrected_int, radius(0.0001) fallback(nearest) ties(first)
psmatch re78 treat p_corrected_int, radius(0.00005) fallback(nearest) ties(first)
psmatch re78 treat p_corrected_int, radius(0.00001) fallback(nearest) ties(first)

# Split exact nearest ties to measure how much control counts and earnings depend on the rule.
psmatch re78 treat p_raw, nearest
psmatch re78 treat p_raw, radius(0.001) fallback(nearest)
psmatch re78 treat p_raw, radius(0.0001) fallback(nearest)
psmatch re78 treat p_raw, radius(0.00005) fallback(nearest)
psmatch re78 treat p_raw, radius(0.00001) fallback(nearest)

# Drop trainees with empty neighborhoods to isolate the fallback decision.
psmatch re78 treat p_raw, radius(0.001)
psmatch re78 treat p_raw, radius(0.0001)
psmatch re78 treat p_raw, radius(0.00005)
psmatch re78 treat p_raw, radius(0.00001)
