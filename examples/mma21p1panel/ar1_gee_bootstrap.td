# Retain the native point fit and report separate whole-person uncertainty.
use MOM.csv
isid id year
isid source_row
xtgee lnhr lnwg, family(gaussian) link(identity) corr(ar1) id(id) time(year)
bootstrap lnhr lnwg, model(gaussian_ar1_gee) cluster(id) time(year) reps(500) seed(10001)
predict native_ar1_boot_mean, xb
predict native_ar1_boot_residual, residuals
export ar1_gee_bootstrap_predictions.csv
