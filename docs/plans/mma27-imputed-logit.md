# Chapter 27 case-1 logit analysis after multiple imputation

Replay §27.8.2's fifth-column workflow with the pinned case-1 source and the
installed joint-normal predictor imputation. Preserve the observed binary
event for all 1,000 keyed rows. Fit the model-based logit of event 1 on the two
completed predictors with an intercept in each of ten imputations, matching the
author's model and draw schedule. Explicitly select logit as the completed-data
analysis. Use original Rubin scalar inference without a supplied finite
complete-data DF.

Check all completed source identities and every fit against Base R
glm.fit and explicit information covariance. Validate pooled output, mode
parity, unmodeled outcomes, separation/rank and transactional error behavior.
The native start and RNG retain their documented conventions.

[Author case-1 SAS program](https://cameron.econ.ucdavis.edu/mmabook/mma27p4milogit.sas)
