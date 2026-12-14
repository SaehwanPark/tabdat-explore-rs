# MMA Section 4.8.8 simulation, threshold the saved y at zero.
use iv.csv
isid id
sql """SELECT CASE WHEN count(*) <> 10000 OR count(*) FILTER
   (WHERE x IS NULL OR NOT isfinite(x) OR y IS NULL OR NOT isfinite(y)
     OR z IS NULL OR NOT isfinite(z)) > 0 THEN error('expected original complete IV sample')
   ELSE count(*) END AS n FROM active"""
sql """SELECT id, y, x, z, (y > 0)::BIGINT AS event FROM active ORDER BY id""" into events
summarize event x z
probit event x
predict naive, pr

# x is continuous. The single excluded z is relevant and exogenous by construction.
ivprobit event, endog(x) iv(z)
estat firststage
estat endogenous
predict observed_first, firststage
predict observed_xb, xb
predict observed_pr, pr interval
predict observed_se, pr se
predict observed_conditional_pr, prcond interval
predict observed_conditional_se, prcond se

ivprobit event, endog(x) iv(z) robust
estat firststage
estat endogenous
predict robust_first, firststage
predict robust_xb, xb
predict robust_pr, pr interval
predict robust_se, pr se
predict robust_conditional_pr, prcond interval
predict robust_conditional_se, prcond se
export iv_probit_predictions.csv

# Hold the excluded instrument at three values on the same x grid.
sql """SELECT (i - 60) / 20.0 AS x, 1.0::DOUBLE AS z FROM range(181) AS s(i)
ORDER BY i""" into grid
predict fixed, pr
predict given_one, prcond
replace z = 2
predict given_two, prcond
replace z = 3
predict given_three, prcond
drop z
label variable x "Observed x"
label variable fixed "Fixed x"
label variable given_one "Given z = 1"
label variable given_two "Given z = 2"
label variable given_three "Given z = 3"
line fixed given_one given_two given_three x, title("Structural and conditional event probabilities") saving("iv_probit.svg") noopen
export iv_probit_grid.csv
