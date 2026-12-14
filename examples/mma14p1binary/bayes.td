# Same two fishing modes, price definition and source order as Table 14.2.
use Nldata.csv
isid source_row
sql """SELECT source_row, mode, CASE WHEN mode=4 THEN 1 ELSE 0 END AS charter, ln(pcharter/ppier) AS lnrelp FROM active WHERE mode IN (2,4) ORDER BY source_row""" into choice
isid source_row
summarize charter lnrelp
logit charter lnrelp
predict classical, pr
bayes, chains(4) burnin(500) draws(2000) seed(1414): logit charter lnrelp
estat bayes
predict probability, pr interval
predict choice_rep, posterior_predictive std interval
summarize classical probability probability_lower probability_upper choice_rep choice_rep_std
label variable lnrelp "Log charter to pier price ratio"
label variable probability "Posterior mean"
label variable probability_lower "2.5% bound"
label variable probability_upper "97.5% bound"
label variable classical "Logit MLE"
line probability probability_lower probability_upper classical lnrelp, title("Charter fishing at different relative prices") saving("charter.svg") noopen
head 5
