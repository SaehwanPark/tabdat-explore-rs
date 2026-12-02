# Reproduce Table 18.1 exponential-gamma frailty and Figure 18.3

Use the existing fixed-offset NB2 likelihood for the one-event exponential
spell model with an independent mean-one gamma frailty. Retain the original
3,343 spells, 1,073 full-time events and the 40-predictor design plus
intercept. Identify the frailty variance with NB2 alpha and check the
continuous duration likelihood separately from the normalized criterion.

The fitted probability of a zero count gives the marginal spell survivor.
Export keyed survivors and Cox–Snell residuals, their exact-tie
Kaplan–Meier risk sets and the Figure 18.3 SVG. Share the established
diagnostic calculation and preserve the previous three CSV and SVG outputs.

Check the joint robust covariance, full sample, fitted residuals, curve and
plot with a direct independent R survival likelihood and the author log.
Exercise the binary event preflight and existing-output preservation.

[Author program](https://cameron.econ.ucdavis.edu/mmabook/mma18p1heterogeneity.do)
