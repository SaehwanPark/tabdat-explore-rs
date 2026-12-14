# First-stage diagnostics on the Table 4.5 sample. Keep original one-based positions before selection.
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
ivregress 2sls wage76 black south76 smsa76 reg2 reg3 reg4 reg5 reg6 reg7 reg8 reg9 smsa66 momdad14 sinmom14 nodaded nomomed daded momed famed1 famed2 famed3 famed4 famed5 famed6 famed7 famed8, endog(grade76 exp76 expsq76) iv(col4 age76 agesq76)
estat firststage
ivregress 2sls wage76 black south76 smsa76 reg2 reg3 reg4 reg5 reg6 reg7 reg8 reg9 smsa66 momdad14 sinmom14 nodaded nomomed daded momed famed1 famed2 famed3 famed4 famed5 famed6 famed7 famed8, endog(grade76 exp76 expsq76) iv(col4 age76 agesq76) robust
estat firststage

# The original three first-stage disturbances are linearly dependent.
# Reparameterize only after checking the exact identity. Recover the
# original schooling effect (holding experience fixed) via lincom.
assert grade76 + exp76 == age76 - 6
ivregress 2sls wage76 black south76 smsa76 reg2 reg3 reg4 reg5 reg6 reg7 reg8 reg9 smsa66 momdad14 sinmom14 nodaded nomomed daded momed famed1 famed2 famed3 famed4 famed5 famed6 famed7 famed8 age76, endog(grade76 expsq76) iv(col4 agesq76)
estat firststage
lincom grade76 + age76
ivregress 2sls wage76 black south76 smsa76 reg2 reg3 reg4 reg5 reg6 reg7 reg8 reg9 smsa66 momdad14 sinmom14 nodaded nomomed daded momed famed1 famed2 famed3 famed4 famed5 famed6 famed7 famed8 age76, endog(grade76 expsq76) iv(col4 agesq76) robust
estat firststage
lincom grade76 + age76
