# Iterated GLS on the same 74 cars as the one-step example.
use auto.dta
sureg (price foreign mpg displacement) (weight foreign length), isure corr
lincom price__foreign + 5 * price__mpg
test price__foreign weight__foreign
predict fit1, xb interval equation(price)
predict se1, stdp equation(price)
predict res1, residuals equation(price)
predict fit2, xb interval equation(weight)
predict se2, stdp equation(weight)
predict res2, residuals equation(weight)
keep make fit1 se1 fit1_lower fit1_upper res1 fit2 se2 fit2_lower fit2_upper res2
export iter_auto_native.csv
