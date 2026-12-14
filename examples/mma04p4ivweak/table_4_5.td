# MMA Table 4.5. Keep original one-based positions before selection.
# The original infile dictionary used float storage for these columns.
use DATA66.csv
sql """
WITH raw AS (
  SELECT row_number() OVER () AS source_position, COLUMNS(*)::FLOAT::DOUBLE
  FROM active
)
SELECT * FROM raw WHERE nlsflt = 1 AND wage76 IS NOT NULL AND grade76 IS NOT NULL
ORDER BY source_position
""" into school
summarize wage76 grade76 exp76 expsq76 col4 age76 agesq76 black south76 smsa76 reg2 reg3 reg4 reg5 reg6 reg7 reg8 reg9 smsa66 momdad14 sinmom14 nodaded nomomed daded momed famed1 famed2 famed3 famed4 famed5 famed6 famed7 famed8

regress wage76 grade76 exp76 expsq76 black south76 smsa76 reg2 reg3 reg4 reg5 reg6 reg7 reg8 reg9 smsa66 momdad14 sinmom14 nodaded nomomed daded momed famed1 famed2 famed3 famed4 famed5 famed6 famed7 famed8
hettest
estimates store ols
ivregress 2sls wage76 black south76 smsa76 reg2 reg3 reg4 reg5 reg6 reg7 reg8 reg9 smsa66 momdad14 sinmom14 nodaded nomomed daded momed famed1 famed2 famed3 famed4 famed5 famed6 famed7 famed8, endog(grade76 exp76 expsq76) iv(col4 age76 agesq76)
estimates store iv
regress wage76 grade76 exp76 expsq76 black south76 smsa76 reg2 reg3 reg4 reg5 reg6 reg7 reg8 reg9 smsa66 momdad14 sinmom14 nodaded nomomed daded momed famed1 famed2 famed3 famed4 famed5 famed6 famed7 famed8, robust
estimates store olshet
ivregress 2sls wage76 black south76 smsa76 reg2 reg3 reg4 reg5 reg6 reg7 reg8 reg9 smsa66 momdad14 sinmom14 nodaded nomomed daded momed famed1 famed2 famed3 famed4 famed5 famed6 famed7 famed8, endog(grade76 exp76 expsq76) iv(col4 age76 agesq76) robust
estimates store ivhet
estimates table ols olshet iv ivhet

# Restricted schooling fit, then all three unrestricted first stages.
regress grade76 black south76 smsa76 reg2 reg3 reg4 reg5 reg6 reg7 reg8 reg9 smsa66 momdad14 sinmom14 nodaded nomomed daded momed famed1 famed2 famed3 famed4 famed5 famed6 famed7 famed8
regress grade76 col4 age76 agesq76 black south76 smsa76 reg2 reg3 reg4 reg5 reg6 reg7 reg8 reg9 smsa66 momdad14 sinmom14 nodaded nomomed daded momed famed1 famed2 famed3 famed4 famed5 famed6 famed7 famed8
test col4 age76 agesq76
predict grade_full, xb
regress exp76 col4 age76 agesq76 black south76 smsa76 reg2 reg3 reg4 reg5 reg6 reg7 reg8 reg9 smsa66 momdad14 sinmom14 nodaded nomomed daded momed famed1 famed2 famed3 famed4 famed5 famed6 famed7 famed8
test col4 age76 agesq76
predict exp_full, xb
regress expsq76 col4 age76 agesq76 black south76 smsa76 reg2 reg3 reg4 reg5 reg6 reg7 reg8 reg9 smsa66 momdad14 sinmom14 nodaded nomomed daded momed famed1 famed2 famed3 famed4 famed5 famed6 famed7 famed8
test col4 age76 agesq76
predict expsq_full, xb

# Manual partial R-squared. Preserve the storage order used in the program.
regress grade76 exp76 expsq76 black south76 smsa76 reg2 reg3 reg4 reg5 reg6 reg7 reg8 reg9 smsa66 momdad14 sinmom14 nodaded nomomed daded momed famed1 famed2 famed3 famed4 famed5 famed6 famed7 famed8
predict raw_partial, residuals
sql """
SELECT *, grade_full::FLOAT::DOUBLE AS grade76hat,
  exp_full::FLOAT::DOUBLE AS exp76hat,
  expsq_full::FLOAT::DOUBLE AS expsq76hat,
  raw_partial::FLOAT::DOUBLE AS x1minusx1tilda
FROM active ORDER BY source_position
""" into first_stages
regress grade76hat exp76hat expsq76hat black south76 smsa76 reg2 reg3 reg4 reg5 reg6 reg7 reg8 reg9 smsa66 momdad14 sinmom14 nodaded nomomed daded momed famed1 famed2 famed3 famed4 famed5 famed6 famed7 famed8
predict projected_partial, residuals
sql """
SELECT *, projected_partial::FLOAT::DOUBLE AS x1hatminusx1hattilda
FROM active ORDER BY source_position
""" into partialled
corr x1minusx1tilda x1hatminusx1hattilda
sql """SELECT corr(x1minusx1tilda, x1hatminusx1hattilda)^2 AS manual_shea_r2 FROM active"""
summarize grade76 grade76hat exp76 exp76hat expsq76 expsq76hat x1minusx1tilda x1hatminusx1hattilda
export school_stages.csv
