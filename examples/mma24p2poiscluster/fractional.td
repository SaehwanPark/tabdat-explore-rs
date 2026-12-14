# Vietnam DTA, with one vote per observed commune × sex code × insurance cell.
use vietnam_ex2.dta
sql """SELECT commune, SEX AS sex_code, HLTHINS AS insured,
       AVG(AGE::DOUBLE) AS mean_age, AVG(lnhhinc::DOUBLE) AS mean_lnhhinc,
       COUNT(*) AS n, COUNT(*) FILTER (WHERE PHARVIS > 0) AS visitors,
       AVG((PHARVIS > 0)::DOUBLE) AS share
FROM active
WHERE commune IS NOT NULL AND SEX IS NOT NULL AND HLTHINS IS NOT NULL
  AND AGE IS NOT NULL AND lnhhinc IS NOT NULL AND PHARVIS IS NOT NULL
GROUP BY commune, SEX, HLTHINS
ORDER BY commune, SEX, HLTHINS""" into cells
isid commune sex_code insured
summarize n visitors share
export fractional_cells.csv

# Estimate two links on exactly the same rows. The group key only affects inference.
fracreg logit share sex_code insured mean_age mean_lnhhinc, robust
predict logit_robust_xb, xb
predict logit_robust_mean, pr interval
predict logit_robust_se, pr se
fracreg logit share sex_code insured mean_age mean_lnhhinc, cluster(commune)
predict logit_cluster_xb, xb
predict logit_cluster_mean, pr interval
predict logit_cluster_se, pr se
# Standardize to the same 761 observed predictor rows at both insurance codes.
generate logit_observed = insured
replace insured = 0
predict logit_off, mean
replace insured = 1
predict logit_on, mean
replace insured = logit_observed
generate logit_change = logit_on - logit_off
summarize logit_off logit_on logit_change
drop logit_observed

fracreg probit share sex_code insured mean_age mean_lnhhinc, robust
predict probit_robust_xb, xb
predict probit_robust_mean, pr interval
predict probit_robust_se, pr se
fracreg probit share sex_code insured mean_age mean_lnhhinc, cluster(commune)
predict probit_cluster_xb, xb
predict probit_cluster_mean, pr interval
predict probit_cluster_se, pr se
# Standardize to the same 761 observed predictor rows at both insurance codes.
generate probit_observed = insured
replace insured = 0
predict probit_off, mean
replace insured = 1
predict probit_on, mean
replace insured = probit_observed
generate probit_change = probit_on - probit_off
summarize probit_off probit_on probit_change
drop probit_observed
export fractional_predictions.csv
