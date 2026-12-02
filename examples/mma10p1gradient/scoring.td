# Table 10.1. Scoring for an intercept-only exponential mean.
use scoring_input.csv
sql """
WITH supplied AS (
  SELECT try_cast(outcome_mean AS DOUBLE) AS ybar, try_cast(initial_estimate AS DOUBLE) AS b
  FROM active
)
SELECT CASE WHEN count(*) = 1 AND count(*) FILTER (WHERE isfinite(ybar) AND ybar > 0.0 AND isfinite(b)) = 1
  THEN min(ybar) ELSE error('scoring requires one finite positive mean and one finite initial estimate')
  END AS outcome_mean, min(b) AS initial_estimate
FROM supplied
""" into scoring_parameters

sql """
WITH RECURSIVE rounds(round_index, outcome_mean, estimate) AS (
  SELECT 1, outcome_mean, initial_estimate FROM active
  UNION ALL
  SELECT round_index + 1, outcome_mean,
    estimate + exp(-2.0 * estimate) * ((outcome_mean - exp(estimate)) * exp(estimate))
  FROM rounds WHERE round_index < 6
), fitted AS (
  SELECT *, exp(estimate) AS fitted_mean FROM rounds
)
SELECT round_index, estimate, (outcome_mean - fitted_mean) * fitted_mean AS gradient,
  exp(-2.0 * estimate) AS weight, outcome_mean * fitted_mean - 0.5 * fitted_mean * fitted_mean AS objective,
  outcome_mean, fitted_mean,
  0.5 * (outcome_mean - fitted_mean) * (outcome_mean - fitted_mean) AS objective_gap
FROM fitted ORDER BY round_index
""" into scoring_trace
sql """
SELECT CASE WHEN count(*) = 6 AND count(*) FILTER (
  WHERE isfinite(estimate) AND isfinite(fitted_mean) AND fitted_mean > 0.0
    AND isfinite(weight) AND weight > 0.0 AND isfinite(gradient)
    AND isfinite(objective) AND isfinite(objective_gap)
) = 6 THEN count(*) ELSE error('scoring trace exceeded finite numerical range') END AS rounds
FROM active
"""
sql """
SELECT round_index, estimate, gradient, weight, objective FROM active ORDER BY round_index
""" into scoring_rounds
export rounds.csv
use scoring_trace
sql """
SELECT outcome_mean, first(estimate ORDER BY round_index) AS initial_estimate, count(*) AS rounds,
  ln(outcome_mean) AS analytic_estimate, last(estimate ORDER BY round_index) AS final_estimate,
  last(estimate ORDER BY round_index) - ln(outcome_mean) AS estimate_error,
  last(gradient ORDER BY round_index) AS final_gradient,
  last(objective_gap ORDER BY round_index) AS objective_gap
FROM active GROUP BY outcome_mean
""" into scoring_diagnostics
export diagnostics.csv
