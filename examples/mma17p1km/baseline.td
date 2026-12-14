# One row per spell, no censoring. Retain both meanings of survival.
use strikes.csv
isid source_row
sql """SELECT CASE WHEN COUNT(*)=0 OR COUNT(*) FILTER (WHERE dur IS NULL OR NOT isfinite(dur) OR dur<=0 OR source_row IS NULL OR NOT isfinite(source_row) OR source_row!=floor(source_row) OR source_row<1)>0 THEN error('Strike workflow requires nonempty positive finite complete durations and positive integer source_row') ELSE COUNT(*) END AS spells, SUM(dur) AS days_at_risk, MIN(dur) AS first_failure, MAX(dur) AS last_failure FROM active"""
generate failed = 1
stcox dur, failure(failed) kp
predict cox_km, kpsurvival interval
predict km_se, kpsurvival se
predict cox_h, cumhaz interval
predict h_se, cumhaz se
predict cox_jump, hazjump
predict exp_survival, survival interval
predict exp_se, survival se

# Reconstruct the empirical risk sets without the fitted baseline.
sql """
WITH counts AS (
  SELECT dur, count(*) AS failures FROM active GROUP BY dur
), risks AS (
  SELECT *, sum(failures) OVER (ORDER BY dur ROWS BETWEEN CURRENT ROW AND UNBOUNDED FOLLOWING) AS at_risk,
    sum(failures) OVER () AS spells
  FROM counts
), direct AS (
  SELECT dur, at_risk, failures, (at_risk-failures)::DOUBLE/spells AS km,
    sum(failures::DOUBLE/at_risk) OVER (ORDER BY dur) AS na,
    failures::DOUBLE/at_risk AS jump
  FROM risks
)
SELECT a.*, b.at_risk, b.failures, b.km, b.na, b.jump
FROM active a JOIN direct b USING (dur)
ORDER BY a.source_row
""" into spell_comparison
summarize km cox_km na cox_h jump cox_jump exp_survival
corr km cox_km
corr na cox_h
corr jump cox_jump
export strikes_baseline.csv

# Draw a vertical jump after the horizontal hold at each distinct duration.
sql """
WITH knots AS (
  SELECT DISTINCT dur, cox_h, cox_h_lower, cox_h_upper FROM active
), steps AS (
  SELECT dur, 0 AS phase,
    lag(cox_h,1,0.0) OVER (ORDER BY dur) AS h,
    lag(cox_h_lower,1,0.0) OVER (ORDER BY dur) AS lo,
    lag(cox_h_upper,1,0.0) OVER (ORDER BY dur) AS hi
  FROM knots
  UNION ALL
  SELECT dur, 1, cox_h, cox_h_lower, cox_h_upper FROM knots
  UNION ALL
  SELECT 0.0, 0, 0.0, 0.0, 0.0
)
SELECT * FROM steps ORDER BY dur, phase
""" into na_limits
export strikes_na_limits.csv
label variable dur "Strike duration in days"
label variable h "Nelson-Aalen estimate"
label variable lo "Lower 95% limit"
label variable hi "Upper 95% limit"
line h lo hi dur, title("Cumulative hazard of strike resolution with pointwise 95% limits") saving("strikes_na_limits.svg") noopen
