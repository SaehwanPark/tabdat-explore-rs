use klein.dta
isid yr
reg3 (consump profits profits1 wagetot) (invest profits profits1 capital1) (wagepriv totinc totinc1 year), endog(wagetot profits totinc) exog(taxnetx wagegovt govt) ireg3
lincom consump__profits - invest__profits
test consump__profits invest__profits wagepriv__totinc
predict fit1, xb interval equation(consump)
predict se1, stdp equation(consump)
predict res1, residuals equation(consump)
predict fit2, xb interval equation(invest)
predict se2, stdp equation(invest)
predict res2, residuals equation(invest)
predict fit3, xb interval equation(wagepriv)
predict se3, stdp equation(wagepriv)
predict res3, residuals equation(wagepriv)
export iterated_native.csv
