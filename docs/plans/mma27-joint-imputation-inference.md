# Pool Chapter 27 covariance matrices and a joint slope restriction

Add an explicit joint option to the native Gaussian imputation command.
Retain the three estimates and the full model-based covariance for each
successful completed-data OLS or logit fit. Report the pooled estimate and
the full within, between and total covariance matrices in coefficient order.

The D1 test uses the named two-slope restriction to zero, leaving the
intercept unrestricted. Use Li–Raghunathan–Rubin's large-complete-data
reference with the average relative variance increase. This joint test is a
separate inference convention from the existing marginal Barnard–Rubin
intervals. Resolve the zero-between limit and both imputation-count formulas.
Compute and validate the report before publishing any of the named tables.

Independently compare all matrices, the statistic, degrees of freedom and
tail against Base R on the published models. Include small-imputation,
zero-between and unresolved-covariance controls and preserve the current
marginal outputs.

[Li, Raghunathan and Rubin (1991)](https://doi.org/10.1080/01621459.1991.10475152)
[mitml D1 reference](https://search.r-project.org/CRAN/refmans/mitml/html/testModels.html)
