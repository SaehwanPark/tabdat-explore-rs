# Chapter 21 P4. Keep both unstructured fits on the same person-years.
run gee_comparison.td
xtgee lnhr lnwg, family(gaussian) link(identity) corr(unstructured) id(id) time(year) moments(pooledpivot)
estimates store pivot_work, covariance(working)
estimates store pivot_raw, covariance(sandwich)
predict pivot_mean, xb
predict pivot_residual, residuals
estimates table unstr_work unstr_raw pivot_work pivot_raw
export panel_pooled_pivot_predictions.csv
