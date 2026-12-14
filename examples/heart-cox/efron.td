use observations.csv
isid id start
stset stop, failure(event) enter(start) id(id)
stcox age year surgery, strata(transplant) efron kp
estat phtest, detail
estat phtest, detail log
estat phtest, detail rank
estat phtest, detail km
stcox age year surgery, strata(transplant) efron kp cluster(id) hr
predict xb, xb
predict H, cumhaz
predict S, survival
predict kp, kpsurvival
predict jump, hazjump
predict martingale, martingale
export efron.csv
