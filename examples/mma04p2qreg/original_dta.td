# MMA section 4.6.4. Use the original Stata observations at stored precision.
use qreg0902.dta
sql """
SELECT row_number() OVER () AS source_row, COLUMNS(*)::DOUBLE
FROM active
""" into full_records
export qreg_source.csv
sql """
SELECT source_row, lhhexp1 AS lntotal, lhhex12m AS lnmed
FROM active WHERE lhhex12m IS NOT NULL AND lhhexp1 IS NOT NULL
ORDER BY source_row
""" into cohort
isid source_row
summarize lnmed lntotal
regress lnmed lntotal
regress lnmed lntotal, robust
qreg lnmed lntotal, quantile(.1)
predict q10
qreg lnmed lntotal
predict q50
qreg lnmed lntotal, quantile(.9)
predict q90

# Common household draws. Keep them paired across the full quantile grid.
bootstrap lnmed lntotal, quantiles(.05 .1 .15 .2 .25 .3 .35 .4 .45 .5 .55 .6 .65 .7 .75 .8 .85 .9 .95) seed(10101) reps(200) coefdraws(refits)
predict check90
assert check90 == q90
drop check90
export qreg_predictions.csv
label variable lntotal "Log total household expenditure"
label variable lnmed "Log household medical expenditure"
label variable q10 "10th percentile"
label variable q50 "Median"
label variable q90 "90th percentile"
scatter lnmed lntotal, lines(q90 q50 q10) title("Regression Lines as Quantile Varies") saving("quantile_lines.svg") noopen

use refits
export qreg_refits.csv
sql """
SELECT replicate,
  max(estimate) FILTER (WHERE term='q0.25:lntotal') AS b25,
  max(estimate) FILTER (WHERE term='q0.75:lntotal') AS b75
FROM active
GROUP BY replicate ORDER BY replicate
""" into paired
generate difference = b75 - b25
summarize b25 b75 difference
export qreg_contrasts.csv
