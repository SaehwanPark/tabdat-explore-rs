# Validate the published Chapter 27 imputation cases

Run the installed joint-normal imputation, completed-data model and scalar
pooling workflows on all four published linear inputs and all four logit
inputs. Pin each source hash. Keep native model, initialization and random
stream fixed as the missingness cases vary.

Check every completed key and observed value, independently refit each
completed model in Base R and validate scalar pooling on identical fit
summaries. Compare JSON and text CSV exports. Keep the original full-data and
historical SAS comparisons, convergence diagnostics and joint pooling open.
