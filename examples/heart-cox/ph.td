use observations.csv
isid id start
stset stop, failure(event) enter(start) id(id)
stcox age year surgery transplant
estat phtest, detail
estat phtest, detail log
estat phtest, detail rank
estat phtest, detail km
