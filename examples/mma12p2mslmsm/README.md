# Chapter 12 simulated location estimators

Cameron and Trivedi's Chapter 12 companion program illustrates maximum simulated
likelihood (MSL) in Table 12.2 and the method of simulated moments (MSM) in
Table 12.3. The model is $y_i = \theta + u_i + e_i$, with independent
standard Gumbel and standard normal errors. The published sample has 100
generated observations and uses a true location of 1. The default run uses
100 simulations, the setting in the companion program.

## Run on the published sample

```sh
curl -fL https://cameron.econ.ucdavis.edu/mmabook/mma12p2mslmsm.asc -o mma12p2mslmsm.asc
cargo run --locked --release -p tabdat-stats --example mma12_simulated_location -- \
  mma12p2mslmsm.asc mma12-location-results
```

The tabulation is headerless text with exactly three finite numbers per row
(`u e y`). The workflow preserves the source observation numbers and includes
every response exactly as printed. Source `u` and `e` are provenance and
are carried through to the output. Supply an integer as the last argument to
vary the number of simulations. The limits are 2–1,000 observations, at least
one draw per observation and at most 100,000 observation-draw pairs.
Responses must lie within ±10,000 for numerical evaluation. Use a new output
directory whose parent exists. Input and fit validation run before it is
created.

The example writes one `fit.csv` row with both estimates, standard errors,
and the MSL log-likelihood, score, observed information and numerical objective
gap. `rows.csv` reports the source values and each row's log-density, score,
mean of each simulated error and MSM moment. Both files use source order and
ordinary decimal CSV.

## Estimators and diagnostics

- MSL holds the simulated Gumbel draws fixed across objective evaluations.
  Each row contributes the log of the mean of the normal densities at
  $y_i - \theta - u_{is}$. The score uses the density-weighted residual
  and the row log-likelihood curvature is its density-weighted variance
  minus 1. The covariance uses the inverse total observed information.
- Outside the range of the mixture centers $y_i-u_{is}$, the score points
  inward. Over this range the optimizer subdivides intervals and bounds each
  from its midpoint value, score, and an upper bound on curvature. The
  variance of any distribution in a span of width $d$ is at most $d^2/4$.
  The reported gap is at most $10^{-9}$ on the log-likelihood scale. The
  returned score has magnitude at most $10^{-9}$ and the observed
  information is positive. The search returns an error if the numerical or
  work limits prevent these checks from passing.
- MSM solves the average of $y_i-\bar u_i-\bar e_i-\theta$ equal to zero.
  Its across-row standard error is the sample standard deviation of the
  $N$ row moments (with $N-1$ variance degrees of freedom) divided by
  $\sqrt{N}$, assuming independent rows. The author program reports an
  approximation with $\sqrt{S}$ in the denominator. They coincide when
  $N=S$. The files retain both conventions for other simulation counts.
- Both runs seed Xoshiro256++ with 10101. MSL takes one block of $N$ Gumbels
  per simulation. MSM restarts the stream, skips the two blocks used for
  data generation in the companion workflow, and takes a block of $N$
  Gumbels followed by a block of $N$ inverse-normal draws per simulation.
  The observations are read from the published ASCII sample.

## Historical results and reference

| $N=S=100$ | Native estimate | Native standard error | Stata estimate | Stata standard error |
| --- | ---: | ---: | ---: | ---: |
| MSL | 1.19612996 | 0.14994276 | 1.1774557 | 0.14524511 |
| MSM | 1.17476903 | 0.17039301 | 1.2012178 | 0.16814348 |

The historical Stata program used its own random-number stream. The native
reference checks align the simulated uniforms and use independent base R normal
densities, quantiles, optimization and row statistics. The original published
sample SHA-256 is
`1ca74fe22c446c8d10a2779a63f0ee43e7847973803366ef8087c9544b34565b`.

Place the companion `.do`, `.asc` and `.txt` files in one directory and
run the audit with Python and R available.

```sh
python3 examples/mma12p2mslmsm/verify_simulated_location.py \
  target/release/examples/mma12_simulated_location /path/to/author-files /path/to/fresh-audit
```

For 100 and 25 simulations the audit checks all 300 source fields per
run, the 500 row diagnostics per run, and the aggregate estimates and
standard errors. The largest absolute differences are `3.91e-14` for
row diagnostics, `1.16e-14` for the MSL location, and `6.67e-16` for
the MSM location. An independent 401-point profile search confirms the
R optimum for each run. The audit also checks byte-identical replay,
invalid-input rejection and occupied-output preservation.

[Author program](https://cameron.econ.ucdavis.edu/mmabook/mma12p2mslmsm.do) ·
[Original sample](https://cameron.econ.ucdavis.edu/mmabook/mma12p2mslmsm.asc) ·
[Historical log](https://cameron.econ.ucdavis.edu/mmabook/mma12p2mslmsm.txt)
