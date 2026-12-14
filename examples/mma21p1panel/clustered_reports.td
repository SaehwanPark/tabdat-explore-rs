# MMA Table 21.2 mean design with unit-clustered inference.
use MOM.csv
isid id year
xtreg lnhr lnwg, fe id(id) time(year)
estimates store classical
xtreg lnhr lnwg, fe id(id) time(year) cluster(id)
estimates store within
lincom lnwg
predict within_hours, xbu
xtreg lnhr lnwg, re id(id) time(year) cluster(id)
estimates store gls
predict gls_hours, xb
xtreg lnhr lnwg, mle id(id) time(year) cluster(id)
estimates store ml
predict ml_hours, xb
keep source_row id year within_hours gls_hours ml_hours
export clustered_hours.csv
estimates table classical within gls ml
