# MMA §16.6. Replay the original year-2 DTA preparation and two-part model.
run twopart.td
summarize MED DMED LNMED LC IDP LPI FMDE PHYSLIM NDISEASE HLTHG HLTHF HLTHP LINC LFAM EDUCDEC AGE FEMALE CHILD FEMCHILD BLACK
summarize MED LNMED if MED > 0, detail

# Keep the native type-7 detail output above. For the historical report,
# average the two adjacent ranks only at an exact percentile boundary.
sql """
WITH obs AS (
  SELECT u.term, u.x
  FROM active, LATERAL (VALUES
    ('MED', MED), ('LNMED', LNMED)
  ) AS u(term,x) WHERE MED > 0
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

# The author stores predicted residuals as binary32. Keep the original
# double residuals alongside them and check both versions.
sql """
SELECT *, part_residual::FLOAT::DOUBLE AS rLNMED
FROM active ORDER BY source_row
""" into rand_residuals

# Refit the original specification. LNMED is missing on nonspenders.
regress LNMED LC IDP LPI FMDE PHYSLIM NDISEASE HLTHG HLTHF HLTHP LINC LFAM EDUCDEC AGE FEMALE CHILD FEMCHILD BLACK
hettest
sktest LNMED rLNMED

# Sensitivity to the variance directions and the null distribution.
estat hettest, iid
estat hettest, fstat
estat hettest, rhs
estat hettest, rhs iid
estat hettest, rhs fstat
sktest LNMED rLNMED, noadjust
sktest MED part_residual if MED > 0
predict refit_residual, residuals
export rand_residuals.csv
