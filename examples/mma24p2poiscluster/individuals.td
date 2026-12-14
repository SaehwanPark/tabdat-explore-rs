# Preserve the entirely missing record through both file outputs.
use vietnam_ex2.dta
describe
summarize
label list
rename COMPED98 EDUC
rename ILLDUM ILLNESS
rename INJDUM INJURY
rename HLTHINS INSURANCE
rename lnhhinc LNHHEXP
rename commune COMMUNE
summarize PHARVIS LNHHEXP AGE SEX MARRIED EDUC ILLNESS INJURY ILLDAYS ACTDAYS INSURANCE COMMUNE
summarize LNHHEXP, detail
tabulate PHARVIS
datasignature
save individuals.dta
use individuals.dta
datasignature
label list
poisson PHARVIS LNHHEXP INSURANCE SEX AGE MARRIED ILLDAYS ACTDAYS INJURY ILLNESS EDUC, cluster(COMMUNE)
lincom LNHHEXP
# Consume only the original twelve fields for the portable text output.
sql """
SELECT PHARVIS, LNHHEXP, AGE, SEX, MARRIED, EDUC, ILLNESS, INJURY, ILLDAYS, ACTDAYS, INSURANCE, COMMUNE
FROM active
""" into individual_text
export individuals.csv
