# Reproduce Chapter 27 logit baselines on the published inputs

Use all four pinned §27.8.2 inputs to run the two fits supported by the
exported values. Recreate the author program's listwise deletion and
predictor-wise observed-mean fill, followed by an intercept and both
predictors in a model-based event-1 logit. Preserve original row keys and
missingness, and compare probabilities for the complete and filled rows.

Independently validate source identity, sample, coefficient, covariance,
likelihood and predictions with Base R. Compare the published log at the
precision appropriate for the source export and Stata's stored fill values.
The unavailable full-data fit and literal book parity remain separate.

[Author Stata program](https://cameron.econ.ucdavis.edu/mmabook/mma27p3milogit.do)
