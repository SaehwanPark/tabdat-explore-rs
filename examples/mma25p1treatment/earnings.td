run score_codings.td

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
