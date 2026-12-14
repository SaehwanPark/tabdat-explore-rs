# A paired cluster bootstrap for an unbalanced synthetic panel.
use inputs.csv
isid row
sqreg y x z, quantiles(.25 .5 .75) seed(918273) reps(80) cluster(group)
test q25__x = q75__x
lincom q75__x - q25__x
test (q25__x = q50__x) (q50__x = q75__x)
lincom q75__intercept - q25__intercept + 1.2 * (q75__x - q25__x) + 0.5 * (q75__z - q25__z)
predict lowerq, equation(q25) xb interval level(90)
predict median, equation(q50) xb
predict upperq, equation(q75) xb interval level(90)
predict middle_se, equation(q50) stdp
predict median_error, equation(q50) residuals
generate spread = upperq - lowerq
export joint_profiles.csv
