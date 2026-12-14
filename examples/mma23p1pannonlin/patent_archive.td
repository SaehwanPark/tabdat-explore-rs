# Replicate the source layout. The remaining analyses in this directory
# keep four-digit years and full precision.
use patents_wide.csv
isid id
sql """
WITH numbered AS (SELECT *, row_number() OVER () AS position FROM active)
SELECT CASE WHEN COUNT(*) BETWEEN 2 AND 346 AND
    COUNT(*) FILTER (WHERE typeof(id) != 'BIGINT' OR id != position) = 0
  THEN COUNT(*) ELSE error('expected ordered firm numbers 1 through N') END AS firms
FROM numbered
"""
sql select COLUMNS(*)::FLOAT from active into source_wide
label variable id "id"
describe
summarize
sql """
SELECT id,CUSIP,ARDSSIC,SCISECT,LOGK,SUMPAT,
  COLUMNS('^(LOGR|PAT)([0-9]{2})$') AS "\1_\2"
FROM active
""" into source_stubs
reshape long LOGR PAT, i(id CUSIP ARDSSIC SCISECT LOGK SUMPAT) j(period)
sql """
SELECT id, period::TINYINT AS year, CUSIP, ARDSSIC, SCISECT, LOGK, SUMPAT, LOGR, PAT
FROM active ORDER BY id, year
""" into source_long
isid id year
label variable id "id"
describe
summarize
sql """
WITH firms AS (
  SELECT id, COUNT(*) AS periods, MIN(year) AS start_year, MAX(year) AS end_year,
    COUNT(*) FILTER (WHERE
      CUSIP IS NULL OR NOT isfinite(CUSIP) OR
      (ARDSSIC IS NOT NULL AND NOT isfinite(ARDSSIC)) OR
      SCISECT IS NULL OR NOT isfinite(SCISECT) OR
      LOGK IS NULL OR NOT isfinite(LOGK) OR
      SUMPAT IS NULL OR NOT isfinite(SUMPAT) OR
      LOGR IS NULL OR NOT isfinite(LOGR) OR abs(LOGR)>40 OR
      PAT IS NULL OR NOT isfinite(PAT) OR PAT<0 OR PAT!=floor(PAT) OR PAT>16777216
    ) AS invalid
  FROM active GROUP BY id
)
SELECT CASE WHEN COUNT(*) FILTER (
  WHERE periods!=10 OR start_year!=70 OR end_year!=79 OR invalid!=0) = 0
  THEN SUM(periods) ELSE error('expected ten valid periods 70 to 79 per firm') END AS observations
FROM firms
"""
sql """
WITH adjusted AS (
  SELECT *, (CASE WHEN PAT = 0 THEN 0.5 ELSE PAT END)::FLOAT AS NEWPAT FROM active
)
SELECT *, ln(NEWPAT::DOUBLE)::FLOAT AS LPAT, (PAT>0)::FLOAT AS DPAT,
  exp(LOGR::DOUBLE)::FLOAT AS RANDD,
  lag(LOGR,1) OVER p AS LOGRL1, lag(LOGR,2) OVER p AS LOGRL2,
  lag(LOGR,3) OVER p AS LOGRL3, lag(LOGR,4) OVER p AS LOGRL4,
  lag(LOGR,5) OVER p AS LOGRL5,
  (year=76)::FLOAT AS dyear2, (year=77)::FLOAT AS dyear3,
  (year=78)::FLOAT AS dyear4, (year=79)::FLOAT AS dyear5
FROM adjusted WINDOW p AS (PARTITION BY id ORDER BY year) ORDER BY id,year
""" into source_derived
label variable id "id"
label variable PAT "Patents"
label variable LOGR "Ln(R&D)"
label variable LPAT "Ln(Patents)"
label variable DPAT "Patent Indicator"
label variable RANDD "R&D"
label variable LOGRL1 "Ln(R&D) lagged once"
label variable LOGRL2 "Ln(R&D) lagged twice"
label variable LOGRL3 "Ln(R&D) lagged three times"
label variable LOGRL4 "Ln(R&D) lagged four times"
label variable LOGRL5 "Ln(R&D) lagged five times"
describe
summarize
drop NEWPAT
save patr7079.dta
use patr7079.dta
isid id year
describe
label list
summarize
xtsum, i(id)
keep if year >= 75
sql """
SELECT CASE WHEN COUNT(*)=COUNT(LOGRL5) AND COUNT(*)=5*COUNT(DISTINCT id)
  THEN COUNT(*) ELSE error('expected five complete lag histories per firm') END AS selected
FROM active
"""
