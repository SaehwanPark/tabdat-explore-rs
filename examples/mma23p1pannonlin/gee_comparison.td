# MMA §23.3 lines 325–326. Use a fresh directory with prepared patents.csv.
# The first script checks firm-year keys and exports Poisson predictions.
run native_poisson_gee.td
estimates store poisgee, covariance(working)
estimates store poisgeepan, covariance(sandwich)

# The same firm-years enter the exponential-mean least-squares equations.
xtgee pat logr, family(gaussian) link(log) corr(independent) id(id)
estimates store nls, covariance(working)
estimates store nlspan, covariance(sandwich)
predict gaussian_gee_mean, mean
predict gaussian_gee_xb, xb
predict gaussian_gee_residual, residuals
summarize native_gee_mean gaussian_gee_mean native_gee_residual gaussian_gee_residual
sql """SELECT COUNT(*) AS firm_years,COUNT(DISTINCT id) AS firms,SQRT(AVG(native_gee_residual^2)) AS poisson_in_sample_rmse,SQRT(AVG(gaussian_gee_residual^2)) AS gaussian_in_sample_rmse,AVG(abs(gaussian_gee_mean-native_gee_mean)) AS mean_absolute_prediction_difference FROM active"""
export gee_comparison_predictions.csv
estimates table poisgee poisgeepan nls nlspan
