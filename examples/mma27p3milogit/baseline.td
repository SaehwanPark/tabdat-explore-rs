# Table 27.5 columns 2 and 3 on the published observed data.
use missing.csv
isid source_row
sql """
SELECT CASE WHEN typeof(MIN(source_row)) <> 'BIGINT'
  OR COUNT(*) FILTER (WHERE source_row < 1 OR y IS NULL OR y NOT IN (0, 1)
    OR (x1 IS NOT NULL AND NOT isfinite(x1))
    OR (x2 IS NOT NULL AND NOT isfinite(x2))) > 0
  OR COUNT(x1) = 0 OR COUNT(x2) = 0
  THEN error('logit baseline needs positive integer source rows, binary outcomes and finite observed predictors')
  ELSE COUNT(*) END AS admitted_rows
FROM active
"""
sql """
SELECT COUNT(*) AS rows_total, SUM(y) AS events,
  COUNT(*) - COUNT(x1) AS missing_x1, COUNT(*) - COUNT(x2) AS missing_x2,
  COUNT(*) FILTER (WHERE x1 IS NOT NULL AND x2 IS NOT NULL) AS complete_cases,
  COUNT(*) FILTER (WHERE x1 IS NULL AND x2 IS NULL) AS both_missing,
  AVG(x1 ORDER BY source_row) AS mean_x1_observed,
  AVG(x2 ORDER BY source_row) AS mean_x2_observed
FROM active
"""
# Each mean uses the observed values of its own predictor across the source.
sql """
SELECT source_row, y, x1, x2,
  CAST(x1 IS NULL AS INTEGER) AS x1_missing, CAST(x2 IS NULL AS INTEGER) AS x2_missing,
  COALESCE(x1, AVG(x1 ORDER BY source_row) OVER ()) AS x1_filled,
  COALESCE(x2, AVG(x2 ORDER BY source_row) OVER ()) AS x2_filled
FROM active ORDER BY source_row
""" into logit_baseline
logit y x1 x2
predict listwise_probability, pr
logit y x1_filled x2_filled
predict filled_probability, pr
export logit_baseline_predictions.csv
status
