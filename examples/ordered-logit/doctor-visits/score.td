use doctor_visits.csv
isid source_row
ologit visits_ordered sex age agesq income levyplus freepoor freerepa illness actdays hscore chcond1 chcond2
estat proportionalodds
predict no_visits, pr outcome(0)
predict one_visit, pr outcome(1)
predict two_or_more_visits, pr outcome(2)
export doctor_visits_predictions.csv
