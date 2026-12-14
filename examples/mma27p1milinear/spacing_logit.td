# Compare fixed-seed imputation schedules. Begin with one prepared input.
use missing.csv
isid source_row
sql """
SELECT source_row,y,x1 AS x1missing,x2 AS x2missing
FROM active ORDER BY source_row
""" into observed_data

mi gaussian y x1missing x2missing, id(source_row) seed(1401) imputations(10) burnin(500) thin(10) into(completed10 fits10) analysis(logit) joint
export completed10.csv
use fits10
sql """
SELECT 10 AS spacing,imputation,parameter,estimate,standard_error
FROM active ORDER BY imputation,parameter
""" into schedule10

use observed_data
mi gaussian y x1missing x2missing, id(source_row) seed(1401) imputations(10) burnin(500) thin(1000) into(completed1000 fits1000) analysis(logit) joint
export completed1000.csv
use fits1000
sql """
SELECT 1000 AS spacing,imputation,parameter,estimate,standard_error
FROM active ORDER BY imputation,parameter
""" into schedule1000

use observed_data
mi gaussian y x1missing x2missing, id(source_row) seed(1401) imputations(10) burnin(500) thin(5000) into(completed5000 fits5000) analysis(logit) joint
export completed5000.csv
use fits5000
sql """
SELECT 5000 AS spacing,imputation,parameter,estimate,standard_error
FROM active ORDER BY imputation,parameter
""" into schedule5000

use observed_data
mi gaussian y x1missing x2missing, id(source_row) seed(1401) imputations(10) burnin(500) thin(10000) into(completed10000 fits10000) analysis(logit) joint
export completed10000.csv
use fits10000
sql """
SELECT 10000 AS spacing,imputation,parameter,estimate,standard_error
FROM active ORDER BY imputation,parameter
""" into schedule10000

run compare_spacings.td
