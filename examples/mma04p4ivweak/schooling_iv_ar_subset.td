# MMA §4.9.6. Match the precision and sample of schooling_iv_ar_ci.td.
use DATA66.csv
sql """
WITH raw AS (
  SELECT row_number() OVER () AS source_position, * FROM active
)
SELECT * FROM raw WHERE nlsflt = 1 ORDER BY source_position
""" into candidates
ivregress 2sls wage76 black south76 smsa76 reg2 reg3 reg4 reg5 reg6 reg7 reg8 reg9 smsa66 momdad14 sinmom14 nodaded nomomed daded momed famed1 famed2 famed3 famed4 famed5 famed6 famed7 famed8, endog(grade76 exp76 expsq76) iv(col4 age76 agesq76)
estat firststage
estat ar, ci coefficient(grade76)
estat ar, subset(grade76) null(0.1)
estat ar, subset(exp76) null(0.04)
estat ar, subset(grade76 exp76) null(0.1 0.04)
estat ar, subset(exp76 grade76) null(0.04 0.1)
estat ar, subset(grade76 expsq76) null(0.1 -0.001)
estat ar, subset(grade76) ci
estat ar, subset(grade76) ci level(90)
estat ar, subset(grade76) ci level(99)
estat ar, subset(exp76) ci
# Verify the retained indices against the original one-based positions.
keep source_position
export school_ar_candidates.csv
