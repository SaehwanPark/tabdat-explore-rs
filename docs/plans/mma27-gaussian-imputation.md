# Chapter 27 joint-normal linear multiple imputation

Use the pinned case-1 generated data for §27.8.1. Deliver one executable path
from the observed data through generating completed datasets, fitting separate
homoskedastic OLS models and pooling the marginal summaries. Keep the existing
supplied-summary reports available. Match the source sample and the specified
500 burn-in sweeps, 1,000 sweeps between datasets and ten imputations. Select and
document a native seed and initialization.

The sampler alternates conditional multivariate-normal imputation of missing
predictors and joint posterior draws for the mean and covariance. With the
documented noninformative prior, complete-data scatter S gives the posterior
covariance IW(n-1,S) and mean N(completed mean,covariance/n). Initialize from
complete-case mean and covariance. Require a fully observed outcome,
identifiable initial design, finite observed values and explicit row/draw work
bounds. Preserve observed data and keyed order within each completed dataset.
Verify independent conditional/Bartlett arithmetic before whole-workflow tests.

Use Base R to check all ten completed-data QR fits and combined reports and an
independent seeded reference to check selected imputed cells and posterior
quantities. Check observed-data identity, all three missingness patterns,
same-seed replay, changed seeds, and failure effects on active data/model
state. Document the actual RNG, thinning, reference and diagnostics delivered.
The source model and sampling schedule guide this analysis. Exact SAS
initialization, RNG, printed results and other cases require their own checks.

- [SAS normal data augmentation and posterior](https://support.sas.com/documentation/cdl/en/statug/68162/HTML/default/statug_mi_details21.htm)
- [Author program](https://cameron.econ.ucdavis.edu/mmabook/mma27p2milinear.sas)
