# Use the original storage and keep numeric codes for the clustered model.
use vietnam_ex1.dta
describe
summarize
label list
rename sex SEX
rename age AGE
rename comped98 EDUC
rename farm FARM
rename hhsize HHSIZE
rename commune COMMUNE
rename lhhexp1 LNHHEXP
rename lhhex12m LNEXP12M
generate HHEXP = exp(LNHHEXP)
summarize LNEXP12M AGE SEX HHSIZE FARM EDUC HHEXP LNHHEXP COMMUNE
sql """
SELECT CASE WHEN COUNT(*) FILTER (
    WHERE LNHHEXP IS NULL OR HHEXP IS NULL OR NOT isfinite(HHEXP) OR HHEXP<=0
  ) = 0 THEN COUNT(*) ELSE error('invalid household expenditure') END AS households
FROM active
"""
datasignature
save households.dta
use households.dta
datasignature
label list
regress LNEXP12M LNHHEXP AGE SEX HHSIZE FARM EDUC, cluster(COMMUNE)
lincom LNHHEXP
# Translate category codes only for the text export, in source order.
decode FARM, generate(farm_name)
decode EDUC, generate(education_name)
sql """
SELECT CASE WHEN COUNT(farm_name)=COUNT(*) AND COUNT(education_name)=COUNT(*)
  THEN COUNT(*) ELSE error('missing farm or education code') END AS decoded
FROM active
"""
sql """
SELECT LNEXP12M, AGE, SEX, HHSIZE, farm_name AS FARM, education_name AS EDUC, LNHHEXP, COMMUNE
FROM active
""" into household_text
export households.csv
