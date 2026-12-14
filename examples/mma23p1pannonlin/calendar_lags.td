# Chapter 23, mma23p1pannonlin.do lines 126-137.
# Build history from all ten years before restricting to 1975-1979.
use patents_decade.csv
isid id year
panel id year
sql """
SELECT CASE WHEN count(*)!=3460 OR count(DISTINCT id)!=346 OR count(*) FILTER (
  WHERE id!=floor(id) OR id NOT BETWEEN 1 AND 346 OR year!=floor(year)
  OR year NOT BETWEEN 1970 AND 1979 OR logr IS NULL OR NOT isfinite(logr))>0
  THEN error('expected complete patent histories')
  ELSE count(*) END AS firm_years FROM active
"""
xtdata logr, lag(1)
xtdata logr, lag(2)
xtdata logr, lag(3)
xtdata logr, lag(4)
xtdata logr, lag(5)
export lags_decade.csv
keep if year >= 1975
sql """
SELECT CASE WHEN count(*)!=1730 OR count(logr_lag5)!=1730
  THEN error('five years of pre-sample history are required')
  ELSE count(*) END AS analytic_rows FROM active
"""
summarize logr logr_lag1 logr_lag2 logr_lag3 logr_lag4 logr_lag5
export lags_analysis.csv
