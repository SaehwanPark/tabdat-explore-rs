# Active data contain model_name, residual and censor1. Both named tables retain exact ties.
sql """
WITH exits AS (
  SELECT model_name, residual, COUNT(*) AS exits, SUM(censor1)::BIGINT AS failures
  FROM active GROUP BY model_name, residual
), risks AS (
  SELECT model_name, residual, exits, failures,
    SUM(exits) OVER (PARTITION BY model_name ORDER BY residual DESC)::BIGINT AS at_risk
  FROM exits
), hazards AS (
  SELECT model_name, residual, at_risk, failures, exits - failures AS censored,
    SUM(CASE WHEN failures < at_risk THEN -ln(1.0 - failures / at_risk) ELSE 0.0 END)
      OVER (PARTITION BY model_name ORDER BY residual) AS finite_hazard
  FROM risks
)
SELECT model_name, residual, at_risk, failures, censored,
  CASE WHEN failures = at_risk THEN 0.0 ELSE exp(-finite_hazard) END AS survivor,
  CASE WHEN failures < at_risk THEN finite_hazard END AS cumulative_hazard
FROM hazards ORDER BY model_name, residual
""" into cox_snell_curves

# Censor-only times hold the previous value. Draw the event jumps and
# extend the last horizontal segment through the final observed residual.
sql """
WITH vertices AS (
  SELECT model_name, residual, failures, cumulative_hazard
  FROM active
  QUALIFY failures > 0 OR row_number() OVER (PARTITION BY model_name ORDER BY residual DESC) = 1
), steps AS (
  SELECT DISTINCT model_name, 0.0 AS residual, 0 AS phase,
    0.0 AS origin, 0.0 AS empirical, 0.0 AS reference_line FROM vertices
  UNION ALL
  SELECT model_name, residual, 1, NULL::DOUBLE,
    lag(cumulative_hazard, 1, 0.0) OVER (PARTITION BY model_name ORDER BY residual),
    residual FROM vertices
  UNION ALL
  SELECT model_name, residual, 2, NULL::DOUBLE, cumulative_hazard, residual
  FROM vertices WHERE failures > 0
)
SELECT * FROM steps ORDER BY model_name, residual, phase
""" into cox_snell_steps
