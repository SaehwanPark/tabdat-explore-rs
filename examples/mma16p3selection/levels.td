# Start from the original DTA and the two-part comparison.
run twopart.td

heckman LNMED LC IDP LPI FMDE PHYSLIM NDISEASE HLTHG HLTHF HLTHP LINC LFAM EDUCDEC AGE FEMALE CHILD FEMCHILD BLACK, selectdep(DMED) select(LC IDP LPI FMDE PHYSLIM NDISEASE HLTHG HLTHF HLTHP LINC LFAM EDUCDEC AGE FEMALE CHILD FEMCHILD BLACK)
predict ml_log_xb, xb
predict ml_log_cond, ycond
predict ml_mills, mills
predict ml_pr, pr
predict ml_log_contribution, yexpected
predict ml_sigma, sigma
predict ml_positive, expcond
predict ml_all, expall

# Reproduce the original program's approximation separately.
sql """
WITH stored AS (
  SELECT *, ml_log_xb::FLOAT::DOUBLE AS ystarhml,
    ml_log_cond::FLOAT::DOUBLE AS yposhml,
    ml_mills::FLOAT::DOUBLE AS invmillhml,
    ml_pr::FLOAT::DOUBLE AS probselhml,
    ml_log_contribution::FLOAT::DOUBLE AS yallhml
  FROM active
), positive AS (
  SELECT *, exp(yposhml + ml_sigma*ml_sigma/2)::FLOAT::DOUBLE AS pMEDposhml FROM stored
)
SELECT *, (probselhml*pMEDposhml)::FLOAT::DOUBLE AS pMEDallhml
FROM positive ORDER BY source_row
""" into rand_ml_levels
summarize ystarhml yposhml invmillhml probselhml yallhml
summarize LNMED yposhml MED pMEDposhml if MED > 0
# The original positive-spender correlation uses the two-part comparator here.
corr LNMED yposhml MED pMEDpos2part if MED > 0
summarize MED pMEDallhml DMED probselhml
corr MED pMEDallhml DMED probselhml

heckman LNMED LC IDP LPI FMDE PHYSLIM NDISEASE HLTHG HLTHF HLTHP LINC LFAM EDUCDEC AGE FEMALE CHILD FEMCHILD BLACK, selectdep(DMED) select(LC IDP LPI FMDE PHYSLIM NDISEASE HLTHG HLTHF HLTHP LINC LFAM EDUCDEC AGE FEMALE CHILD FEMCHILD BLACK) twostep
predict ts_log_xb, xb
predict ts_log_cond, ycond
predict ts_mills, mills
predict ts_pr, pr
predict ts_log_contribution, yexpected
predict ts_sigma, sigma
predict ts_positive, expcond
predict ts_all, expall

# Reproduce the original program's approximation separately.
sql """
WITH stored AS (
  SELECT *, ts_log_xb::FLOAT::DOUBLE AS ystarh2s,
    ts_log_cond::FLOAT::DOUBLE AS yposh2s,
    ts_mills::FLOAT::DOUBLE AS invmillh2s,
    ts_pr::FLOAT::DOUBLE AS probselh2s,
    ts_log_contribution::FLOAT::DOUBLE AS yallh2s
  FROM active
), positive AS (
  SELECT *, exp(yposh2s + ts_sigma*ts_sigma/2)::FLOAT::DOUBLE AS pMEDposh2s FROM stored
)
SELECT *, (probselh2s*pMEDposh2s)::FLOAT::DOUBLE AS pMEDallh2s
FROM positive ORDER BY source_row
""" into rand_ts_levels
summarize ystarh2s yposh2s invmillh2s probselh2s yallh2s
summarize LNMED yposh2s MED pMEDposh2s if MED > 0
# The original positive-spender correlation uses the two-part comparator here.
corr LNMED yposh2s MED pMEDpos2part if MED > 0
summarize MED pMEDallh2s DMED probselh2s
corr MED pMEDallh2s DMED probselh2s

# Section 4 compares each model's own predictions.
summarize MED pMEDpos2part pMEDposhml pMEDposh2s if MED > 0
corr MED pMEDpos2part pMEDposhml pMEDposh2s if MED > 0
summarize MED pMEDall2part pMEDallhml pMEDallh2s DMED probsel2part probselhml probselh2s
corr MED pMEDall2part pMEDallhml pMEDallh2s DMED probsel2part probselhml probselh2s

# Compare the original approximation with the exact Gaussian model moments.
summarize MED pMEDpos2part ml_positive ts_positive if MED > 0
corr MED pMEDpos2part ml_positive ts_positive if MED > 0
summarize MED pMEDall2part ml_all ts_all
corr MED pMEDall2part ml_all ts_all
export rand_levels.csv
