# Chapter 12 simulated location estimators

The Chapter 12 companion program illustrates maximum simulated likelihood
(Table 12.2) and the method of simulated moments (Table 12.3) for an additive
location model with independent standard Gumbel and normal errors. This workflow
targets the published sample of 100 observations and the companion program's
default of 100 simulations, with reproducible Rust simulation streams.

The plan preserves source order and uses common random numbers across
likelihood evaluations. It reports the likelihood, observed information and
row contributions alongside the simulated moment estimate and the two
standard-error conventions. Independent R calculations will check the
sample, streams and estimated quantities. The historical Stata results will
be recorded separately because Stata used a different random stream.

[Author program](https://cameron.econ.ucdavis.edu/mmabook/mma12p2mslmsm.do) ·
[Original sample](https://cameron.econ.ucdavis.edu/mmabook/mma12p2mslmsm.asc) ·
[Historical log](https://cameron.econ.ucdavis.edu/mmabook/mma12p2mslmsm.txt)
