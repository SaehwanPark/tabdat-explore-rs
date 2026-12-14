# MMA 4.6.4 extension using the Chapter 24 source that includes commune.
# Keep every household. Fits drop missing outcomes and predict xb wherever x is known.
use vietnam_ex1.dta
sql """
SELECT row_number() OVER () AS source_row, commune,
       lhhexp1::DOUBLE AS lntotal, lhhex12m::DOUBLE AS lnmed
FROM active
""" into households
isid source_row

qreg lnmed lntotal, quantile(0.05)
qreg lnmed lntotal, quantile(0.05) robust
qreg lnmed lntotal, quantile(0.05) cluster(commune)
predict q5

qreg lnmed lntotal, quantile(0.1)
qreg lnmed lntotal, quantile(0.1) robust
qreg lnmed lntotal, quantile(0.1) cluster(commune)
predict q10

qreg lnmed lntotal, quantile(0.25)
qreg lnmed lntotal, quantile(0.25) robust
qreg lnmed lntotal, quantile(0.25) cluster(commune)
predict q25

qreg lnmed lntotal, quantile(0.5)
qreg lnmed lntotal, quantile(0.5) robust
qreg lnmed lntotal, quantile(0.5) cluster(commune)
predict q50

qreg lnmed lntotal, quantile(0.75)
qreg lnmed lntotal, quantile(0.75) robust
qreg lnmed lntotal, quantile(0.75) cluster(commune)
predict q75

qreg lnmed lntotal, quantile(0.9)
qreg lnmed lntotal, quantile(0.9) robust
qreg lnmed lntotal, quantile(0.9) cluster(commune)
predict q90

qreg lnmed lntotal, quantile(0.95)
qreg lnmed lntotal, quantile(0.95) robust
qreg lnmed lntotal, quantile(0.95) cluster(commune)
predict q95

predict residual95, residuals
export commune_predictions.csv
