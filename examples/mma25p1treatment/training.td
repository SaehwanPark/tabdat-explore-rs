# Table 25.4, rows 1-4. Save the published stacked-row HC1 choices
# alongside the two person-clustered sensitivity fits.
run comparison.td
run paired.td
use paired_earnings
regress earnings post if treat == 1, robust
lincom post
estimates store before_hc1
regress earnings interaction treat post, robust
lincom interaction
estimates store did_hc1
estimates table unadjusted adjusted before_hc1 did_hc1 before_after diff_in_diff

# Last row. Preserve both versions of the source flags and all scores.
run score_codings.td
use nswpsid.csv
sql """
SELECT source_row,age/10 AS age_s,(age/10)^2 AS age_sq,educ/10 AS educ_s,
       (educ<12)::INTEGER AS nodegree,black,hisp,re74/10000 AS re74_s,re75/10000 AS re75_s
FROM active ORDER BY source_row
""" into controls
use scores
join controls on source_row
isid source_row
sql """
WITH stacked AS (
  SELECT *, 'original' AS coding, original_score AS score,original_overlap AS kept,0 AS start_bin FROM active
  UNION ALL
  SELECT *, 'corrected',corrected_score,corrected_overlap,10 FROM active
)
SELECT coding,source_row,treat,re78,score,kept,
       CASE WHEN kept THEN ceil(10*score)::INTEGER END AS stratum,
       CASE WHEN kept THEN start_bin+ceil(10*score)::INTEGER END AS cell,
       age_s,age_sq,educ_s,nodegree,black,hisp,re74_s,re75_s
FROM stacked ORDER BY start_bin,source_row
""" into grouped
isid coding source_row
run training_cells.td
