# MMA Table 25.3 and Figure 25.3. Keep both source fields and the corrected values.
use nswpsid.csv
isid source_row
sql """
SELECT CASE WHEN COUNT(*)<=14 OR COUNT(*)>10000
  OR MIN(source_row)<>1 OR MAX(source_row)<>COUNT(*)
  OR COUNT(*) FILTER (WHERE source_row<>input_position)>0
  OR COUNT(*) FILTER (WHERE NOT coalesce(isfinite(source_row) AND source_row=floor(source_row)
    AND treat IN (0,1) AND isfinite(age) AND isfinite((age/10)*(age/10))
    AND isfinite(educ) AND isfinite((educ/10)*(educ/10))
    AND u74_source=CASE WHEN re75=0 THEN 1 ELSE 0 END
    AND u75_source=CASE WHEN re74=0 THEN 1 ELSE 0 END
    AND black IN (0,1) AND hisp IN (0,1) AND marr IN (0,1)
    AND isfinite(re74) AND re74>=0 AND isfinite(re75) AND re75>=0 AND isfinite(re78)
    AND isfinite((re74/10000)*(re74/10000)) AND isfinite((re75/10000)*(re75/10000)),FALSE))>0
  OR COUNT(*) FILTER (WHERE treat=0)<2 OR COUNT(*) FILTER (WHERE treat=1)<2
THEN error('check source IDs, raw reversed unemployment flags, pretreatment earnings and group data')
ELSE COUNT(*) END AS observations FROM (SELECT *,row_number() OVER () AS input_position FROM active)
"""
sql """
SELECT *, age/10 AS age_s,(age/10)*(age/10) AS age_s2,
  educ/10 AS educ_s,(educ/10)*(educ/10) AS educ_s2,
  CASE WHEN educ<12 THEN 1 ELSE 0 END AS nodegree,
  re74/10000 AS re74_s,re75/10000 AS re75_s,
  (re74/10000)*(re74/10000) AS re74_s2,(re75/10000)*(re75/10000) AS re75_s2,
  CASE WHEN re74=0 THEN 1 ELSE 0 END AS u74,
  CASE WHEN re75=0 THEN 1 ELSE 0 END AS u75,
  u74_source*black AS old_interaction,
  CASE WHEN re74=0 THEN black ELSE 0 END AS fixed_interaction
FROM active ORDER BY source_row
""" into propensity_design

sql """
SELECT treat, count(*) AS people, avg(age) AS age,avg(educ) AS educ,
  avg(nodegree) AS nodegree,avg(black) AS black,avg(hisp) AS hisp,avg(marr) AS marr,
  avg(u74_source) AS printed_u74,avg(u75_source) AS printed_u75,
  avg(u74) AS corrected_u74,avg(u75) AS corrected_u75,
  avg(re74) AS re74,avg(re75) AS re75,avg(re78) AS re78,avg(treat) AS assigned
FROM active GROUP BY treat ORDER BY treat DESC
""" into group_means
head 2
export group_means.csv
use propensity_design

# Each likelihood includes all people. The only change is the interaction.
logit treat age_s age_s2 educ_s educ_s2 marr nodegree black hisp re74_s re75_s re74_s2 re75_s2 old_interaction
estimates store original
predict original_score, pr
logit treat age_s age_s2 educ_s educ_s2 marr nodegree black hisp re74_s re75_s re74_s2 re75_s2 fixed_interaction
estimates store corrected
predict corrected_score, pr
estimates table original corrected
sql """
WITH ranges AS (
  SELECT treat, min(original_score) AS old_low,max(original_score) AS old_high,
         min(corrected_score) AS new_low,max(corrected_score) AS new_high
  FROM active GROUP BY treat
), bounds AS (
  SELECT max(old_low) AS old_min, min(old_high) AS old_max,
         max(new_low) AS new_min, min(new_high) AS new_max FROM ranges
)
SELECT source_row,treat,re78,u74_source,u75_source,u74,u75,original_score,corrected_score,
  old_min,old_max,new_min,new_max,
  original_score BETWEEN old_min AND old_max AS original_overlap,
  corrected_score BETWEEN new_min AND new_max AS corrected_overlap
FROM active CROSS JOIN bounds ORDER BY source_row
""" into scores
sql """
SELECT CASE WHEN COUNT(*) FILTER (WHERE NOT coalesce(
  original_score>0 AND original_score<1 AND corrected_score>0 AND corrected_score<1
  AND old_min<old_max AND new_min<new_max,FALSE))>0
THEN error('require finite interior scores and two nonempty overlap ranges') ELSE COUNT(*) END AS score_rows
FROM active
"""
sql """
SELECT treat, count(*) AS people,
  count(*) FILTER (WHERE original_overlap) AS original_kept,
  count(*) FILTER (WHERE corrected_overlap) AS corrected_kept,
  count(*) FILTER (WHERE original_overlap AND NOT corrected_overlap) AS dropped,
  count(*) FILTER (WHERE NOT original_overlap AND corrected_overlap) AS added
FROM active GROUP BY treat ORDER BY treat DESC
"""
export support.csv

# Only the scatter marks use the earnings restriction. Fit each curve on the full group in range.
use scores
sql """
SELECT source_row,original_score AS score,re78,CASE WHEN re78<20000 THEN re78 END AS visible
FROM active WHERE treat=0 AND original_overlap ORDER BY source_row
""" into original_comparison
lowess re78 score, gen(trend) bandwidth=0.5
label variable score "Estimated probability of training"
label variable visible "1978 earnings (1982 dollars)"
label variable trend "LOWESS on all earnings in range"
scatter visible score, lines(trend) title("Original flags · PSID comparison group") saving("original_comparison.svg") noopen
export original_comparison.csv

use scores
sql """
SELECT source_row,original_score AS score,re78,CASE WHEN re78<20000 THEN re78 END AS visible
FROM active WHERE treat=1 AND original_overlap ORDER BY source_row
""" into original_treated
lowess re78 score, gen(trend) bandwidth=0.5
label variable score "Estimated probability of training"
label variable visible "1978 earnings (1982 dollars)"
label variable trend "LOWESS on all earnings in range"
scatter visible score, lines(trend) title("Original flags · NSW participants") saving("original_treated.svg") noopen
export original_treated.csv

use scores
sql """
SELECT source_row,corrected_score AS score,re78,CASE WHEN re78<20000 THEN re78 END AS visible
FROM active WHERE treat=0 AND corrected_overlap ORDER BY source_row
""" into corrected_comparison
lowess re78 score, gen(trend) bandwidth=0.5
label variable score "Estimated probability of training"
label variable visible "1978 earnings (1982 dollars)"
label variable trend "LOWESS on all earnings in range"
scatter visible score, lines(trend) title("Corrected flags · PSID comparison group") saving("corrected_comparison.svg") noopen
export corrected_comparison.csv

use scores
sql """
SELECT source_row,corrected_score AS score,re78,CASE WHEN re78<20000 THEN re78 END AS visible
FROM active WHERE treat=1 AND corrected_overlap ORDER BY source_row
""" into corrected_treated
lowess re78 score, gen(trend) bandwidth=0.5
label variable score "Estimated probability of training"
label variable visible "1978 earnings (1982 dollars)"
label variable trend "LOWESS on all earnings in range"
scatter visible score, lines(trend) title("Corrected flags · NSW participants") saving("corrected_treated.svg") noopen
export corrected_treated.csv
