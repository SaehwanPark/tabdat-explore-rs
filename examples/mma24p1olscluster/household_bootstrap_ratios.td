# MMA 24.7, supplementary household bootstrap lists. Each child starts with vietnam.csv.
# These descriptive ratios have no assigned t or normal reference distribution.
run household_ols_bootstrap.td
run household_fe_bootstrap.td
run household_re_bootstrap.td

# The OLS result already includes the slope-first list. Read FE and RE from their
# own summaries. Preserve the order of the covariance arrays and each export.
use household_fe_bootstrap_summary
sql """
SELECT parameter, CASE WHEN standard_error > 0 AND isfinite(estimate / standard_error)
  AND (estimate = 0 OR estimate / standard_error <> 0)
  THEN estimate / standard_error END AS tfe_estimate_over_se
FROM active WHERE covariance_index = 1
ORDER BY parameter_index = 1, parameter_index
"""
use household_re_bootstrap_summary
sql """
SELECT parameter, CASE WHEN standard_error > 0 AND isfinite(estimate / standard_error)
  AND (estimate = 0 OR estimate / standard_error <> 0)
  THEN estimate / standard_error END AS tre_estimate_over_se
FROM active WHERE covariance_index = 1
ORDER BY parameter_index = 1, parameter_index
"""
