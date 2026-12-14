# Table 24.3. Compare the two household files before bringing in extra fields.
run household_source.td
use qreg0902.dta
sql """
SELECT row_number() OVER () AS source_row, count(*) OVER () AS chapter4_n,
  lhhex12m AS check_log, lhhexp1 AS check_total, age AS check_age, sex AS check_sex,
  hhsize AS check_size, farm AS check_farm, urban98 AS urban, educyr98::DOUBLE AS educ_years
FROM active
""" into chapter4
isid source_row
use households
join chapter4 on source_row, how=left
sql """
SELECT CASE WHEN count(*)=count(chapter4_n) AND count(*)=max(chapter4_n)
  AND count(*)=count(DISTINCT (sex, age, farm, hhsize, lnhhexp, lnexp12m))
  AND count(*) FILTER (WHERE NOT coalesce(
    sex=check_sex AND age=check_age AND farm=check_farm AND hhsize=check_size
    AND lnhhexp=check_total AND lnexp12m IS NOT DISTINCT FROM check_log
    AND urban IN (0,1) AND isfinite(educ_years) AND educ_years>=0,FALSE))=0
  THEN count(*) ELSE error('household files must agree in all six shared fields at every unique position')
  END AS matched, count(*) FILTER (WHERE farm=1 AND urban=1) AS urban_farms,
  count(*) FILTER (WHERE floor(educ_years)<>educ_years) AS fractional_schooling
FROM active
"""
sql """
SELECT source_row, commune, lnexp12m, lnhhexp, age, sex, sex-1 AS female, hhsize, farm, educ,
  urban, educ_years, exp(lnhhexp) AS hhexp
FROM active ORDER BY source_row
""" into household_positions

run ../mma24p2poiscluster/individual_source.td
sql """
SELECT CASE WHEN count(*) FILTER (WHERE age IS NOT NULL AND
  (NOT isfinite(exp(age)) OR exp(age)<=0))=0 THEN count(age)
  ELSE error('expected finite positive exponentiated age') END AS observed_age,
  max(abs(exp(age)-round(exp(age)))) AS max_rounding_distance
FROM active
"""
sql """
SELECT *, exp(age) AS age_exp FROM active ORDER BY source_row
""" into individual_positions
export individual_positions.csv
use household_positions
export household_positions.csv

# Keep variable-wise and estimation samples side by side.
sql """
SELECT 'household' AS unit, cohort, variable, count(v) AS n,
  avg(v ORDER BY source_row) AS mean, stddev_samp(v ORDER BY source_row) AS sd,
  min(v) AS minimum, max(v) AS maximum
FROM active CROSS JOIN (VALUES ('available'),('observed_log')) s(cohort)
CROSS JOIN LATERAL (VALUES
  ('lnexp12m',lnexp12m),('age',age),('female',female),('hhsize',hhsize),
  ('urban',urban),('educ_years',educ_years),('hhexp',hhexp),('farm',farm),
  ('educ',educ),('sex',sex),('lnhhexp',lnhhexp)
) m(variable,v)
WHERE cohort='available' OR lnexp12m IS NOT NULL
GROUP BY cohort, variable
""" into household_moments

use individual_positions
sql """
SELECT 'individual' AS unit, cohort, variable, count(v) AS n,
  avg(v ORDER BY source_row) AS mean, stddev_samp(v ORDER BY source_row) AS sd,
  min(v) AS minimum, max(v) AS maximum
FROM active CROSS JOIN (VALUES ('available'),('before_blank')) s(cohort)
CROSS JOIN LATERAL (VALUES
  ('pharvis',pharvis),('age',age),('age_exp',age_exp),('sex',sex),('married',married),
  ('educ',educ),('illness',illness),('injury',injury),('illdays',illdays),
  ('actdays',actdays),('insurance',insurance),('lnhhexp',lnhhexp)
) m(variable,v)
WHERE cohort='available' OR segment='before'
GROUP BY cohort, variable
""" into individual_moments
append household_moments
sql """
SELECT * FROM active ORDER BY unit, cohort, variable
""" into source_moments
isid unit cohort variable
head 46
export source_moments.csv
