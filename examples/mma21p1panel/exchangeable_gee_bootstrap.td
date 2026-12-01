# Keep the native exchangeable point fit while resampling whole people.
use MOM.csv
isid id year
isid source_row
xtgee lnhr lnwg, family(gaussian) link(identity) corr(exchangeable) id(id)
bootstrap lnhr lnwg, model(gaussian_exchangeable_gee) cluster(id) reps(500) seed(10001)
predict native_exch_boot_mean, xb
predict native_exch_boot_residual, residuals
export exchangeable_gee_bootstrap_predictions.csv
