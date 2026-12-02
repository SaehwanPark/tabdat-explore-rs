# Reproduce the corrected Chapter 26 logit measurement-error simulation

Use the January 2007 companion program's data-generating process for
Table 26.1. Draw a uniform latent predictor, additive normal measurement
error and a logistic response disturbance. The true intercept and slope
are 1 and 2. Use 1,000 observations, 1,000 replications and noise-to-signal
ratios 0, 0.04, 0.25, 1, 4 and 9.

Use the repository's native logit estimator and a seeded Xoshiro stream.
Reuse each replication's latent predictor, response and standard-normal
draw across all six ratios. Export the keyed fits and summarize slope
attenuation and paired Monte Carlo standard errors. The companion log
provides historical averages from its own Stata stream.

Check the native stream against an independent generator, replay all fits
in R, compare aggregate effects and exercise an invalid-fit case and an
occupied output directory.

[Corrected author program](https://cameron.econ.ucdavis.edu/mmabook/mma26p1melogit.do)
