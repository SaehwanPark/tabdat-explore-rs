use missing.csv
rename x1 x1missing
rename x2 x2missing
mi gaussian y x1missing x2missing, id(source_row) seed(1401) imputations(10) burnin(500) thin(1000) into(mi_completed mi_estimates) analysis(logit)
export completed.csv
use mi_estimates
sql SELECT imputation, parameter, estimate, standard_error FROM active ORDER BY imputation, parameter into mi_logit_pooling
export estimates.csv
status
