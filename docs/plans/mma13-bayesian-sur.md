# Reproduce the Chapter 13 two-equation SUR Gibbs sampler

Fit the two intercept-and-slope Gaussian regressions in the first
Table 13.3 companion case. Use 1,000 generated complete pairs, the
independent coefficient prior N(0, 10 I), the precision prior Wishart
with 5 degrees of freedom and identity scale, 5,000 burn-in sweeps and
50,000 retained sweeps. Report the seven parameter draws, full and
last-half summaries, and autocorrelations over lags 0 through 19.

Use separate reproducible streams for each role in the author program.
Verify the design, conditional sampling, covariance order and retained
draw numbering with an independent stream implementation and a full R
replay. Keep the historical SAS output identifiable and exercise
invalid-prior and occupied-output controls.

[Author SAS program](https://cameron.econ.ucdavis.edu/mmabook/mma13p2bayesgibbs.sas)
