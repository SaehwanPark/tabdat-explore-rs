# MMA §24.7, companion distributions before any regression cohort selection.
use vietnam_individual.csv
isid source_row
sql """
SELECT CASE WHEN count(*) BETWEEN 1 AND 40000 AND count(pharvis)>0 AND count(lnhhexp)>0
  AND count(*) FILTER (WHERE typeof(source_row)<>'BIGINT'
    OR source_row NOT BETWEEN 1 AND 9007199254740991
    OR (pharvis IS NOT NULL AND (typeof(pharvis)<>'BIGINT'
      OR pharvis NOT BETWEEN 0 AND 9007199254740991))
    OR (lnhhexp IS NOT NULL AND (try_cast(lnhhexp AS DOUBLE) IS NULL
      OR NOT isfinite(try_cast(lnhhexp AS DOUBLE)))))=0
  THEN count(*) ELSE error('invalid source keys, log values or visit counts') END AS source_n,
  count(lnhhexp) AS lnhhexp_n, count(pharvis) AS pharvis_n
FROM active
"""
sql """
SELECT source_row, lnhhexp::DOUBLE AS lnhhexp, pharvis::BIGINT AS pharvis
FROM active ORDER BY source_row
""" into distribution_source
summarize lnhhexp, detail
tabulate pharvis
# Type 2 averages both central ranks at an exact jump. Type 7 interpolates.
sql """
WITH ordered AS (
  SELECT list(lnhhexp ORDER BY lnhhexp,source_row) AS x, count(*) AS n
  FROM active WHERE lnhhexp IS NOT NULL
), positions AS (
  SELECT x, n, p, n*p AS h, (n-1)*p AS h7
  FROM ordered CROSS JOIN (VALUES (1),(5),(10),(25),(50),(75),(90),(95),(99)) AS pct(p)
)
SELECT p AS percentile,
  CASE WHEN h%100=0 THEN x[h//100]/2+x[h//100+1]/2 ELSE x[h//100+1] END AS type2,
  x[h7//100+1]*(1-(h7%100)/100.0)+x[least(n,h7//100+2)]*((h7%100)/100.0) AS type7
FROM positions ORDER BY percentile
""" into log_quantiles
head 9
export log_quantiles.csv
use distribution_source
# Variance and SD use N-1. Shape uses population central moments.
sql """
WITH moments AS (
  SELECT count(*) AS n, avg(lnhhexp ORDER BY source_row) AS mu,
    stddev_samp(lnhhexp ORDER BY source_row) AS sd,
    var_samp(lnhhexp ORDER BY source_row) AS variance,
    stddev_pop(lnhhexp ORDER BY source_row) AS scale
  FROM active WHERE lnhhexp IS NOT NULL
), standardized AS (
  SELECT source_row, (lnhhexp-mu)/nullif(scale,0) AS z
  FROM active CROSS JOIN moments WHERE lnhhexp IS NOT NULL
)
SELECT n, n AS sum_weights, mu AS mean, sd AS std_dev, variance,
  (SELECT avg(z*z*z ORDER BY source_row) FROM standardized) AS skewness,
  (SELECT avg(z*z*z*z ORDER BY source_row) FROM standardized) AS kurtosis
FROM moments
""" into log_moments
head 1
export log_moments.csv
use distribution_source
# Equal values are resolved by increasing source row within either tail.
sql """
WITH ranked AS (
  SELECT source_row, lnhhexp,
    row_number() OVER (ORDER BY lnhhexp,source_row) AS lo,
    row_number() OVER (ORDER BY lnhhexp DESC,source_row) AS hi
  FROM active WHERE lnhhexp IS NOT NULL
)
SELECT low.lo AS tail_rank, low.source_row AS low_row, low.lnhhexp AS smallest,
  high.source_row AS high_row, high.lnhhexp AS largest
FROM ranked low JOIN ranked high ON low.lo=high.hi
WHERE low.lo<=4 ORDER BY tail_rank
""" into log_extremes
head 4
export log_extremes.csv
use distribution_source
sql """
WITH counts AS (
  SELECT pharvis, count(*) AS frequency
  FROM active WHERE pharvis IS NOT NULL GROUP BY pharvis
), totals AS (
  SELECT *, sum(frequency) OVER ()::BIGINT AS n,
    sum(frequency) OVER (ORDER BY pharvis)::BIGINT AS cumulative
  FROM counts
)
SELECT pharvis, frequency, 100.0*frequency/n AS percent, cumulative,
  100.0*cumulative/n AS cumulative_percent, n
FROM totals ORDER BY pharvis
""" into visit_frequencies
head 31
export visit_frequencies.csv
use distribution_source
