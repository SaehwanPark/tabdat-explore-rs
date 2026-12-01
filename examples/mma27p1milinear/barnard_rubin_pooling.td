# Marginal pooling of supplied summaries with a common complete-data residual DF.
use estimates.csv
isid imputation parameter
sql """
SELECT CASE WHEN COUNT(*) NOT BETWEEN 6 AND 300 OR COUNT(DISTINCT complete_df)!=1
  OR COUNT(*) FILTER (WHERE typeof(imputation)!='BIGINT' OR imputation IS NULL
    OR imputation NOT BETWEEN 1 AND 100
    OR parameter IS NULL OR parameter NOT IN ('intercept','x1missing','x2missing')
    OR estimate IS NULL OR NOT isfinite(estimate) OR ABS(estimate)>1000000
    OR standard_error IS NULL OR NOT isfinite(standard_error)
    OR standard_error NOT BETWEEN 1e-12 AND 1000000
    OR typeof(complete_df)!='BIGINT' OR complete_df IS NULL
    OR complete_df NOT BETWEEN 1 AND 1000000)>0
  THEN error('Barnard-Rubin pooling requires finite bounded estimates and SE, exact keys, and one common complete_df integer in 1..1000000')
  ELSE COUNT(*) END AS admitted_rows
FROM active
"""
sql """
SELECT CASE WHEN COUNT(*) NOT BETWEEN 2 AND 100 OR MIN(imputation)!=1
  OR MAX(imputation)!=COUNT(*) OR MIN(parameters)!=3 OR MAX(parameters)!=3
  THEN error('Barnard-Rubin pooling requires the same contiguous 2..100 imputations for all three parameters')
  ELSE COUNT(*) END AS imputations
FROM (SELECT imputation,COUNT(*) AS parameters FROM active GROUP BY imputation)
"""
sql """SELECT 'Marginal Barnard-Rubin inference assumes proper imputations, compatible complete-data analyses, and a common supplied residual DF.' AS inference_scope"""
sql """
WITH summary AS (
  SELECT parameter,COUNT(*) AS m,MIN(complete_df) AS complete_df,
    AVG(estimate ORDER BY imputation) AS qbar,
    AVG(standard_error*standard_error ORDER BY imputation) AS within_variance,
    VAR_SAMP(estimate ORDER BY imputation) AS between_variance
  FROM active GROUP BY parameter
), added AS (
  SELECT *, (1+1.0/m)*between_variance AS added_variance
  FROM summary
), totals AS (
  SELECT *, within_variance+added_variance AS total_variance,
    added_variance/within_variance AS relative_increase
  FROM added
), fractions AS (
  SELECT *, added_variance/total_variance AS missing_variance_fraction,
    (within_variance/total_variance)*complete_df*((complete_df+1.0)/(complete_df+3.0)) AS observed_df,
    SQRT(total_variance) AS standard_error
  FROM totals
), calculated AS (
  SELECT *, observed_df/(1+observed_df*missing_variance_fraction*missing_variance_fraction/(m-1)) AS degrees_freedom,
    qbar/standard_error AS statistic
  FROM fractions
), checked AS MATERIALIZED (
  SELECT * EXCLUDE (statistic),
    CASE WHEN NOT isfinite(qbar) OR NOT isfinite(within_variance) OR within_variance<=0
      OR NOT isfinite(between_variance) OR between_variance<0
      OR NOT isfinite(total_variance) OR total_variance<=0
      OR NOT isfinite(relative_increase) OR NOT isfinite(missing_variance_fraction)
      OR NOT isfinite(observed_df) OR observed_df<=0
      OR NOT isfinite(degrees_freedom) OR degrees_freedom<=0
      OR NOT isfinite(statistic) OR ABS(statistic)>1000000
      THEN error('Barnard-Rubin pooling requires resolved finite variance, t and degrees of freedom')
      ELSE statistic END AS statistic
  FROM calculated
), inference AS (
  SELECT *, tabdat_t_pvalue(statistic,degrees_freedom) AS p_value,
    tabdat_t_quantile(.975,degrees_freedom)*standard_error AS margin
  FROM checked
), intervals AS (
  SELECT *, qbar-margin AS confidence_lower, qbar+margin AS confidence_upper
  FROM inference
)
SELECT parameter,m AS imputations,complete_df,qbar AS estimate,within_variance,
  between_variance,total_variance,standard_error,relative_increase,missing_variance_fraction,
  observed_df,degrees_freedom,statistic,
  CASE WHEN p_value IS NULL OR NOT isfinite(p_value)
    OR confidence_lower IS NULL OR NOT isfinite(confidence_lower)
    OR confidence_upper IS NULL OR NOT isfinite(confidence_upper)
    THEN error('Barnard-Rubin pooling requires resolved finite Student-t inference')
    ELSE p_value END AS p_value,
  confidence_lower,confidence_upper,'barnard_rubin_student_t' AS reference
FROM intervals ORDER BY parameter
""" into barnard_rubin_marginal_report
sql """SELECT * FROM active"""
export barnard_rubin_marginal_report.csv
status
