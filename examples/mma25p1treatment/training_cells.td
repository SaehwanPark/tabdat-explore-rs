# This control list is specific to the NSW/PSID cells. Verify all omitted
# columns are redundant in their cell, and that corrected bin 9 has no controls.
sql """
WITH groups AS (
  SELECT cell, count(*) FILTER (WHERE treat=1) AS nt, count(*) FILTER (WHERE treat=0) AS nc,
         count(DISTINCT black+hisp) AS races, count(DISTINCT hisp) AS h,
         count(DISTINCT nodegree) AS degree, count(DISTINCT re74_s) AS y74,
         count(DISTINCT re75_s) AS y75
  FROM active WHERE kept GROUP BY cell
)
SELECT CASE WHEN count(*)=20 AND count(*) FILTER (WHERE
       nt>0 AND ((cell=19 AND nc=0) OR (cell<>19 AND nc>0))
       AND (cell NOT IN (7,8,9,10,17,18,20) OR races=1)
       AND (cell<>14 OR h=1) AND (cell<>10 OR (degree=1 AND y75=1))
       AND (cell NOT IN (10,20) OR y74=1))=20
  THEN count(*) ELSE error('training comparison requires the supported cells and control spans of the source designs')
  END AS verified_cells FROM groups
"""

# Partial out the source controls. Select treatment residuals only within
# their own estimation cells, even though predict evaluates all current rows.
regress treat age_s age_sq educ_s nodegree black hisp re74_s re75_s if cell == 1
predict d1, residuals
regress treat age_s age_sq educ_s nodegree black hisp re74_s re75_s if cell == 2
predict d2, residuals
regress treat age_s age_sq educ_s nodegree black hisp re74_s re75_s if cell == 3
predict d3, residuals
regress treat age_s age_sq educ_s nodegree black hisp re74_s re75_s if cell == 4
predict d4, residuals
regress treat age_s age_sq educ_s nodegree black hisp re74_s re75_s if cell == 5
predict d5, residuals
regress treat age_s age_sq educ_s nodegree black hisp re74_s re75_s if cell == 6
predict d6, residuals
regress treat age_s age_sq educ_s nodegree black re74_s re75_s if cell == 7
predict d7, residuals
regress treat age_s age_sq educ_s nodegree black re74_s re75_s if cell == 8
predict d8, residuals
regress treat age_s age_sq educ_s nodegree black re74_s re75_s if cell == 9
predict d9, residuals
regress treat age_s age_sq educ_s black if cell == 10
predict d10, residuals
regress treat age_s age_sq educ_s nodegree black hisp re74_s re75_s if cell == 11
predict d11, residuals
regress treat age_s age_sq educ_s nodegree black hisp re74_s re75_s if cell == 12
predict d12, residuals
regress treat age_s age_sq educ_s nodegree black hisp re74_s re75_s if cell == 13
predict d13, residuals
regress treat age_s age_sq educ_s nodegree black re74_s re75_s if cell == 14
predict d14, residuals
regress treat age_s age_sq educ_s nodegree black hisp re74_s re75_s if cell == 15
predict d15, residuals
regress treat age_s age_sq educ_s nodegree black hisp re74_s re75_s if cell == 16
predict d16, residuals
regress treat age_s age_sq educ_s nodegree black re74_s re75_s if cell == 17
predict d17, residuals
regress treat age_s age_sq educ_s nodegree black re74_s re75_s if cell == 18
predict d18, residuals
regress treat age_s age_sq educ_s nodegree black re75_s if cell == 20
predict d20, residuals
sql """
SELECT coding,source_row,treat,re78,score,kept,stratum,
       CASE cell
         WHEN 1 THEN d1
         WHEN 2 THEN d2
         WHEN 3 THEN d3
         WHEN 4 THEN d4
         WHEN 5 THEN d5
         WHEN 6 THEN d6
         WHEN 7 THEN d7
         WHEN 8 THEN d8
         WHEN 9 THEN d9
         WHEN 10 THEN d10
         WHEN 11 THEN d11
         WHEN 12 THEN d12
         WHEN 13 THEN d13
         WHEN 14 THEN d14
         WHEN 15 THEN d15
         WHEN 16 THEN d16
         WHEN 17 THEN d17
         WHEN 18 THEN d18
         WHEN 20 THEN d20
       END AS residual_treat
FROM active ORDER BY coding DESC,source_row
""" into training_members
isid coding source_row
sql """
WITH cells AS (
  SELECT coding,stratum,count(*) FILTER (WHERE treat=1) AS trainees,
         count(*) FILTER (WHERE treat=0) AS comparisons,
         avg(re78 ORDER BY source_row) FILTER (WHERE treat=1) AS treated_mean,
         avg(re78 ORDER BY source_row) FILTER (WHERE treat=0) AS control_mean,
         sum(residual_treat*re78 ORDER BY source_row) AS cross_product,
         sum(residual_treat^2 ORDER BY source_row) AS residual_ss
  FROM active WHERE kept GROUP BY coding,stratum
), differences AS (
  SELECT coding,stratum,trainees,comparisons,
         CASE WHEN comparisons>0 THEN 'supported' ELSE 'no_control' END AS status,
         treated_mean,control_mean,treated_mean-control_mean AS unadjusted,residual_ss,
         CASE WHEN comparisons=0 THEN NULL
              WHEN residual_ss>1e-12*trainees AND isfinite(residual_ss)
              THEN cross_product/residual_ss ELSE error('treatment is unidentified within a stratum') END AS adjusted,
         CASE WHEN comparisons>0 THEN trainees ELSE 0 END AS used
  FROM cells
)
SELECT *,used/sum(used) OVER (PARTITION BY coding) AS weight
FROM differences ORDER BY coding DESC,stratum
""" into training_bins
sql """
SELECT CASE WHEN count(*) FILTER (WHERE status='supported'
       AND NOT coalesce(isfinite(adjusted) AND isfinite(unadjusted),FALSE))>0
  THEN error('nonfinite training comparison') ELSE count(*) END AS bins FROM active
"""
sql """
SELECT coding,sum(trainees)::BIGINT AS in_range_treated,
       sum(comparisons)::BIGINT AS in_range_controls,sum(used)::BIGINT AS used_treated,
       sum(trainees-used)::BIGINT AS unsupported_treated,
       count(*) FILTER (WHERE used>0) AS supported_bins,
       sum(weight*unadjusted ORDER BY stratum) AS unadjusted,
       sum(weight*adjusted ORDER BY stratum) AS adjusted,
       NULL::DOUBLE AS standard_error
FROM active GROUP BY coding ORDER BY coding DESC
""" into training_totals
head 2
export training_totals.csv
use training_bins
export training_bins.csv
use training_members
export training_members.csv
