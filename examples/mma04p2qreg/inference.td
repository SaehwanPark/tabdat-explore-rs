# Conditional log medical spending on the MMA Vietnam source with commune keys.
use vietnam_ex1.dta
sql """
SELECT row_number() OVER () AS source_row, commune,
       lhhexp1::DOUBLE AS lntotal, lhhex12m::DOUBLE AS lnmed,
       farm::DOUBLE AS farm, hhsize::DOUBLE AS hhsize
FROM active
""" into households
isid source_row

qreg lnmed lntotal farm hhsize, quantile(0.25)
lincom _cons + 9.3 * lntotal + farm + 5 * hhsize
lincom farm + hhsize
test farm hhsize
test lntotal = 1

qreg lnmed lntotal farm hhsize, quantile(0.25) robust
lincom _cons + 9.3 * lntotal + farm + 5 * hhsize
lincom farm + hhsize
test farm hhsize
test lntotal = 1

qreg lnmed lntotal farm hhsize, quantile(0.25) cluster(commune)
lincom _cons + 9.3 * lntotal + farm + 5 * hhsize
lincom farm + hhsize
test farm hhsize
test lntotal = 1
predict q25, xb interval level(90)
predict se25, stdp

qreg lnmed lntotal farm hhsize, quantile(0.5)
lincom _cons + 9.3 * lntotal + farm + 5 * hhsize
lincom farm + hhsize
test farm hhsize
test lntotal = 1

qreg lnmed lntotal farm hhsize, quantile(0.5) robust
lincom _cons + 9.3 * lntotal + farm + 5 * hhsize
lincom farm + hhsize
test farm hhsize
test lntotal = 1

qreg lnmed lntotal farm hhsize, quantile(0.5) cluster(commune)
lincom _cons + 9.3 * lntotal + farm + 5 * hhsize
lincom farm + hhsize
test farm hhsize
test lntotal = 1
predict q50, xb interval level(90)
predict se50, xb se

qreg lnmed lntotal farm hhsize, quantile(0.75)
lincom _cons + 9.3 * lntotal + farm + 5 * hhsize
lincom farm + hhsize
test farm hhsize
test lntotal = 1

qreg lnmed lntotal farm hhsize, quantile(0.75) robust
lincom _cons + 9.3 * lntotal + farm + 5 * hhsize
lincom farm + hhsize
test farm hhsize
test lntotal = 1

qreg lnmed lntotal farm hhsize, quantile(0.75) cluster(commune)
lincom _cons + 9.3 * lntotal + farm + 5 * hhsize
lincom farm + hhsize
test farm hhsize
test lntotal = 1
predict q75, xb interval level(90)
predict se75, stdp

export quantile_profiles.csv
