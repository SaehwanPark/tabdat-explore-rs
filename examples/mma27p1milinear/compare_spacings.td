# Stack the four ten-imputation fits. The intervals share one chain.
use schedule10
append schedule1000
append schedule5000
append schedule10000
isid spacing imputation parameter
sql """
SELECT spacing,imputation,501+(imputation-1)*spacing AS sweep,
       parameter,estimate,standard_error
FROM active ORDER BY spacing,imputation,parameter
""" into spacing_estimates
export spacing_estimates.csv
sql """
WITH pooled AS (
  SELECT spacing,parameter,count(*) AS m,avg(estimate ORDER BY imputation) AS estimate,
         avg(standard_error^2 ORDER BY imputation) AS within_variance,
         var_samp(estimate ORDER BY imputation) AS between_variance
  FROM active GROUP BY spacing,parameter
), totals AS (
  SELECT *,within_variance+(1+1.0/m)*between_variance AS total_variance
  FROM pooled
)
SELECT spacing,parameter,m,estimate,sqrt(total_variance) AS standard_error,
       within_variance,between_variance,total_variance,
       estimate-first_value(estimate) OVER (PARTITION BY parameter ORDER BY spacing) AS change_from_10
FROM totals ORDER BY spacing,parameter
""" into spacing_comparison
head 12
export spacing_comparison.csv
