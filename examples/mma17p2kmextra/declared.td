use censored.csv
isid source_row
stset duration, fail(failed=1)
stcox, kp
predict km, kpsurvival interval
predict km_se, kpsurvival se
predict na, cumhaz interval
predict na_se, cumhaz se
predict m, martingale
export declared.csv
