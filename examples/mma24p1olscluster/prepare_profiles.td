# Preserve binary input precision and row order. The second key identifies
# households within communes, with no calendar interpretation.
use vietnam_ex1.dta
sql """
SELECT row_number() OVER () AS source_row, lhhex12m::DOUBLE AS lnexp12m,
       age, sex, hhsize, farm, comped98 AS educ,
       lhhexp1::DOUBLE AS lnhhexp, commune
FROM active
""" into households
isid source_row
export vietnam.csv
