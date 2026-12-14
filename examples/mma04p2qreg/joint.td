# MMA section 4.6.4. Fit the author's grid on a common sequence of pairs.
use qreg0902.dta
sql """
SELECT row_number() OVER () AS source_row, lhhexp1::DOUBLE AS lntotal,
       lhhex12m::DOUBLE AS lnmed
FROM active
""" into households
isid source_row
sqreg lnmed lntotal, quantiles(.05 .1 .15 .2 .25 .3 .35 .4 .45 .5 .55 .6 .65 .7 .75 .8 .85 .9 .95) seed(10101) reps(200)

# The author compares the first and third quartile slopes.
test q25__lntotal = q75__lntotal
lincom q75__lntotal - q25__lntotal
test (q25__lntotal = q50__lntotal) (q50__lntotal = q75__lntotal)

# Interquartile spread at log total expenditure 9.3.
lincom q75__intercept - q25__intercept + 9.3 * (q75__lntotal - q25__lntotal)
predict lowerq, equation(q25) xb interval level(90)
predict median, equation(q50) xb
predict upperq, equation(q75) xb interval level(90)
predict middle_se, equation(q50) stdp
predict median_error, equation(q50) residuals
generate spread = upperq - lowerq
export joint_profiles.csv
