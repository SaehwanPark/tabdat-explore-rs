use strikes.csv
isid source_row
stset dur
stcox, kp
predict km, kpsurvival interval
predict km_se, kpsurvival se
predict na, cumhaz interval
predict na_se, cumhaz se
predict m, martingale
export declared_strikes.csv
streg gdp, dist(weibull)
