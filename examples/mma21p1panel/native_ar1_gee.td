# Retain the marginal AR(1) fit on the source MOM panel.
use MOM.csv
isid id year
isid source_row
xtgee lnhr lnwg, family(gaussian) link(identity) corr(ar1) id(id) time(year)
predict native_ar1_mean, xb
predict native_ar1_residual, residuals
estimates store p4_ar1_working, covariance(working)
estimates store p4_ar1_sandwich, covariance(sandwich)
estimates table p4_ar1_working p4_ar1_sandwich
export native_ar1_gee_predictions.csv
