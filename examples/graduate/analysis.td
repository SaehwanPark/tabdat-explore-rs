# Does more training raise hourly pay? Start with the first year.
use workers.csv
isid worker year
generate logpay = ln(pay)
sql """SELECT * FROM active WHERE year = 1 ORDER BY worker""" into entry
summarize pay training skill offer promoted visits days
regress logpay training skill, robust
estimates store ols
estat vif
predict ols_fit, xb

# Hold measured skill at zero and compare 30 to 70 hours of training.
sql """SELECT (worker+29)/10.0 AS training, 0.0 AS skill FROM active WHERE worker <= 41 ORDER BY worker""" into profiles
predict ordinary, xb
use entry
ivregress 2sls logpay skill, endog(training) iv(offer) robust
estimates store iv
estat firststage
estat ar, null(0)
estat ar, ci
predict iv_fit, xb
estimates table ols iv
use profiles
predict instrumented, xb
label variable training "Training (10-hour units)"
label variable ordinary "OLS"
label variable instrumented "2SLS"
line ordinary instrumented training, title("Fitted log hourly pay at a skill score of zero") saving("training.svg") noopen
export profiles.csv
use entry

# Compare the training slopes at two points of the pay distribution.
qreg logpay training skill, quantile(.5)
predict median_fit, xb
bootstrap logpay training skill, quantiles(.25 .75) contrast(training) seed(10001) reps(199) coefdraws(replications)

# How do promotion and expected client visits vary with the offer?
logit promoted offer skill
estat margins
estat gof, group(8)
predict promotion, pr
poisson visits offer skill, exposure(days)
estat margins
estat overdispersion
predict expected_visits, mu interval
keep worker ols_fit iv_fit median_fit promotion expected_visits expected_visits_lower expected_visits_upper
export entry_predictions.csv
use replications
export draws.csv

# Compare each worker with the same person in other years.
use workers.csv
isid worker year
generate logpay = ln(pay)
panel worker year
xtsum logpay training, i(worker)
xtreg logpay training year, fe id(worker) time(year) cluster(worker)
estimates store within
lincom training
predict conditional, xbu
predict residual, e
estimates table ols iv within
keep worker year conditional residual
export panel_predictions.csv
