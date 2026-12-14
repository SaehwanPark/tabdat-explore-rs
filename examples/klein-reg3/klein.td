use klein.dta
isid yr
reg3 (consump wagepriv wagegovt) (wagepriv consump govt capital1)
lincom consump__wagepriv - wagepriv__consump
test consump__wagepriv wagepriv__consump
predict fit1, xb interval equation(consump)
predict se1, stdp equation(consump)
predict res1, residuals equation(consump)
predict fit2, xb interval equation(wagepriv)
predict se2, stdp equation(wagepriv)
predict res2, residuals equation(wagepriv)
export klein_native.csv
