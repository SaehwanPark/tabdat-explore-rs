# Figure 13.1. Likelihood, prior and posterior densities for a normal mean.
use normal_prior.csv
sql """
SELECT CASE WHEN COUNT(*) = 1 AND COUNT(*) FILTER (WHERE COALESCE(
  sample_size > 0 AND isfinite(sample_size) AND sample_size = floor(sample_size)
  AND isfinite(sample_mean) AND isfinite(prior_mean)
  AND observation_variance > 0 AND isfinite(observation_variance)
  AND prior_variance > 0 AND isfinite(prior_variance), FALSE
)) = 1 THEN CAST(MIN(sample_size) AS DOUBLE)
ELSE error('normal updating requires one finite parameter row, a positive whole sample size and positive variances')
END AS sample_size
FROM active
"""
sql """
WITH precisions AS (
  SELECT *, sample_size / observation_variance AS data_precision,
    1.0 / prior_variance AS prior_precision
  FROM active
), joint AS (
  SELECT *, data_precision + prior_precision AS joint_precision FROM precisions
)
SELECT sample_size, sample_mean, observation_variance, prior_mean, prior_variance,
  observation_variance / sample_size AS likelihood_variance,
  (data_precision / joint_precision) * sample_mean
    + (prior_precision / joint_precision) * prior_mean AS posterior_mean,
  1.0 / joint_precision AS posterior_variance
FROM joint
""" into normal_posterior
sql """
SELECT CASE WHEN isfinite(posterior_mean) AND isfinite(posterior_variance)
  AND posterior_variance > 0 AND likelihood_variance > 0 THEN posterior_mean
  ELSE error('normal updating produced an unrepresentable posterior') END AS posterior_mean,
  posterior_variance, likelihood_variance
FROM active
"""
export normal_summary.csv
sql """
WITH grid AS (
  SELECT *, CAST(i AS DOUBLE) / 10.0 AS theta
  FROM active CROSS JOIN range(1, 151) AS points(i)
)
SELECT theta,
  exp(-0.5 * pow((theta - sample_mean) / sqrt(likelihood_variance), 2))
    / (sqrt(2 * pi()) * sqrt(likelihood_variance)) AS likelihood,
  exp(-0.5 * pow((theta - prior_mean) / sqrt(prior_variance), 2))
    / (sqrt(2 * pi()) * sqrt(prior_variance)) AS prior,
  exp(-0.5 * pow((theta - posterior_mean) / sqrt(posterior_variance), 2))
    / (sqrt(2 * pi()) * sqrt(posterior_variance)) AS posterior
FROM grid ORDER BY theta
""" into normal_curves
export normal_curves.csv
sql """
SELECT *, CASE WHEN theta = 0.1 THEN prior END AS density FROM active ORDER BY theta
""" into normal_plot
label variable theta "Candidate mean"
label variable density "Density"
label variable likelihood "Normalized likelihood"
label variable prior "Prior"
label variable posterior "Posterior"
scatter density theta, lines(likelihood prior posterior) title("Normal likelihood, prior and posterior") saving("figure_13_1.svg") noopen
