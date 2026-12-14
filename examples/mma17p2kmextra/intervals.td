# MMA Table 17.2. One spell per row, entry at zero.
use censored.csv
isid source_row
sql """
SELECT CASE WHEN count(*) FILTER (WHERE NOT coalesce(
  isfinite(duration) AND duration>0 AND failed IN (0,1),FALSE))>0
  OR count(*) FILTER (WHERE failed=1)=0
  THEN error('require positive observed times, zero or one status and at least one failure')
  ELSE count(*) END AS spells FROM active
"""
stset duration, fail(failed=1)
sts list
sts list, na
sts gen jump = h
sts gen cumhaz = na
sts gen survival = s

# Risk counts include censors at the failure time. Partition censors into
# [this failure, next failure). Earlier censors leave before the first risk set.
sql """
WITH exits AS (
  SELECT duration,count(*) AS leaving,count(*) FILTER (WHERE failed=1) AS failures,
         count(*) FILTER (WHERE failed=0) AS censored,
         max(jump) AS jump,max(cumhaz) AS cumhaz,max(survival) AS survival
  FROM active GROUP BY duration
), numbered AS (
  SELECT *,sum(leaving) OVER (ORDER BY duration DESC)::BIGINT AS at_risk,
         count(*) FILTER (WHERE failures>0) OVER (ORDER BY duration) AS j
  FROM exits
), intervals AS (
  SELECT *,sum(censored) OVER (PARTITION BY j)::BIGINT AS censored_in_interval
  FROM numbered
)
SELECT j,duration AS event_time,at_risk,failures,censored_in_interval,
       at_risk-failures-censored_in_interval AS remaining,jump,cumhaz,survival
FROM intervals WHERE failures>0 ORDER BY j
""" into failure_intervals
head 5
export failure_intervals.csv
