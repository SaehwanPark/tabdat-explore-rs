# Reproduce the Chapter 12 normal integration example

Evaluate the standard normal expectations of x and exp(-exp(x)). Use
the author's midpoint resolutions 20, 200 and 2,000 on [-5, 5].
For the simulation, use the repository's Xoshiro stream with seed 10101
and the nine draw counts in the companion program, including the
repeated 1,000-draw result. Resetting the seed gives a common prefix.

Export estimates, Monte Carlo standard errors and cross-integrand
covariance. Check midpoint estimates against independent arithmetic
and full-line quadrature. Audit the simulation against independently
generated draws and R calculations. Keep the Stata stream's historical
results identifiable and test occupied-output preservation.

[Author program](https://cameron.econ.ucdavis.edu/mmabook/mma12p1integration.do)
