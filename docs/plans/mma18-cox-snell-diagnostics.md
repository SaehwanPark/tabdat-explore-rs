# Reproduce Chapter 18 Cox–Snell residual diagnostics

Reproduce the exponential, ordinary Weibull and unshared inverse-Gaussian
Weibull diagnostics in Figures 18.2, 18.4 and 18.5. Fit each model to the
same 3,343 author spells and use the full 40-predictor design and the
full-time re-employment event.

Retain source order in the residual export. At each distinct residual, use
the observed event indicators to compute the tied Kaplan–Meier risk set and
its negative log survivor. Export the risk sets and plot the right-continuous
curve against the unit-slope reference. A terminal zero survivor has an
unbounded negative log and is explicitly represented in the table.

Compare the residuals and Kaplan–Meier results with independently fitted R
models, the compact author tables and the generated SVG geometry. Exercise
ties, a terminal failure, invalid input and an occupied output. The author
program's exponential-gamma fit and Figure 18.3 require separate coverage.

[Author program](https://cameron.econ.ucdavis.edu/mmabook/mma18p1heterogeneity.do)
