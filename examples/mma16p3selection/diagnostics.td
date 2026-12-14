# Replay Sections 2C and 2D on the original DTA.
run levels.td

# Historical generated variables use binary32 storage after each step.
sql """
WITH scores AS (
  SELECT *, tabdat_gauss_quantile(probselh2s)::FLOAT::DOUBLE AS zprimea,
    part_probability::FLOAT::DOUBLE AS pselmanual,
    xbprobit::FLOAT::DOUBLE AS xbmanual
  FROM active
), ratios AS (
  SELECT *, (zprimea*zprimea)::FLOAT::DOUBLE AS zprimeasq,
    (exp(-0.5*xbmanual*xbmanual)/sqrt(2*pi())/pselmanual)::FLOAT::DOUBLE AS invmillsmanual
  FROM scores
)
SELECT *, (invmillsmanual*invmillsmanual)::FLOAT::DOUBLE AS invmillssq
FROM ratios ORDER BY source_row
""" into rand_diagnostics

summarize invmillh2s probselh2s zprimea ystarh2s
summarize invmillh2s probselh2s zprimea ystarh2s, detail

# Keep the native type-7 detail output above. For the historical report,
# average the two adjacent ranks only at an exact percentile boundary.
sql """
WITH obs AS (
  SELECT u.term, u.x
  FROM active, LATERAL (VALUES
    ('invmillh2s', invmillh2s), ('probselh2s', probselh2s),
    ('zprimea', zprimea), ('ystarh2s', ystarh2s)
  ) AS u(term,x)
), centered AS (
  SELECT *, x-avg(x) OVER (PARTITION BY term) AS delta FROM obs
), moments AS (
  SELECT term, count(*) AS n, list(x ORDER BY x) AS xs,
    var_samp(x) AS variance, avg(delta^3)/avg(delta^2)^1.5 AS skewness,
    avg(delta^4)/avg(delta^2)^2 AS kurtosis
  FROM centered GROUP BY term
)
SELECT term, pct,
  (xs[(n*pct+99)//100]+xs[1+n*pct//100])/2 AS percentile_value,
  xs[slot] AS tail_value,
  CASE WHEN pct=50 THEN variance END AS variance,
  CASE WHEN pct=50 THEN skewness END AS skewness,
  CASE WHEN pct=50 THEN kurtosis END AS kurtosis
FROM moments CROSS JOIN (VALUES (1,1),(5,2),(10,3),(25,4),(50,NULL),
  (75,-4),(90,-3),(95,-2),(99,-1)) AS ranks(pct,slot)
ORDER BY term, pct
"""

regress invmillh2s zprimea
regress invmillh2s zprimea zprimeasq
regress invmillh2s LC IDP LPI FMDE PHYSLIM NDISEASE HLTHG HLTHF HLTHP LINC LFAM EDUCDEC AGE FEMALE CHILD FEMCHILD BLACK
estat condition

# The original uncentered designs use every eligible year-two row.
condition invmillh2s LC IDP LPI FMDE PHYSLIM NDISEASE HLTHG HLTHF HLTHP LINC LFAM EDUCDEC AGE FEMALE CHILD FEMCHILD BLACK
condition LC IDP LPI FMDE PHYSLIM NDISEASE HLTHG HLTHF HLTHP LINC LFAM EDUCDEC AGE FEMALE CHILD FEMCHILD BLACK
# Additional check restricted to positive spenders.
condition invmillh2s LC IDP LPI FMDE PHYSLIM NDISEASE HLTHG HLTHF HLTHP LINC LFAM EDUCDEC AGE FEMALE CHILD FEMCHILD BLACK if MED > 0

# Reuse the identical year-two probit from twopart.td.
regress LNMED LC IDP LPI FMDE PHYSLIM NDISEASE HLTHG HLTHF HLTHP LINC LFAM EDUCDEC AGE FEMALE CHILD FEMCHILD BLACK invmillsmanual if MED > 0
estat condition
predict manual_full, xb
sql """
SELECT *, manual_full::FLOAT::DOUBLE AS yposmanual
FROM active ORDER BY source_row
""" into rand_manual
summarize yposh2s yposmanual invmillh2s invmillsmanual probselh2s pselmanual
regress LNMED LC IDP LPI FMDE PHYSLIM NDISEASE HLTHG HLTHF HLTHP LINC LFAM EDUCDEC AGE FEMALE CHILD FEMCHILD BLACK invmillsmanual invmillssq if MED > 0
estat condition
export rand_diagnostics.csv
