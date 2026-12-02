# Chapter 7 Monte Carlo size and power of the probit Wald test

Sections 7.7.1–7.7.5 use samples of 40 observations to examine the Wald
test of slope 1. The normal regressor and independent latent error are
redrawn for each sample. The data-generating slope is 1 under the null
and 2 under the alternative. The fitted probit includes an intercept
and uses the inverse observed information for its standard errors.

## Run

```sh
cargo run --locked --release -p tabdat-stats --example mma07_probit_wald_simulation -- mma07-monte-carlo
```

The default is 10,000 attempts per stage with Xoshiro256++ seed 10101.
The continuous stream draws a full block of regressors followed by a full
block of errors for each sample. The third stage begins where the second
ends and follows the author program's strict `postfile` behavior, stopping
at the first non-estimable sample.

Use a fresh output directory. Supply `REPLICATES ROWS SEED` after the
directory to vary the settings. The bounds are 2–20,000 replications and
4–500 rows, with at most 1,500,000 rows across the three requested stages.
The two principal stages require at least two usable fits each.

Run the plotting script from the results directory.

```sh
tabdat-explore-rs --text -f /path/to/examples/mma07p3montecarlo/density.td
```

It writes `density.csv` and `figure_7_2.svg`. The null-pivot kernel density
uses a 121-point grid from −3 to 3, a variance-one Epanechnikov kernel, and
bandwidth `0.9 * min(sd, IQR/1.349) * n^(-1/5)` with type-7 quartiles.
It uses the sample standard deviation alone if the interquartile range
vanishes. The overlay is the standard normal density.

## Read the reports

- `run.csv` records the seed, sample size, requested and attempted fits,
  usable fits, constant outcomes, separated samples and the strict stage's
  stopping point. `samples.csv` retains each generated row in its original
  order, including rows in non-estimable samples.
- `replicates.csv` records the event count, outcome mean and sample variance,
  fit status and, for estimable samples, the coefficients, slope standard
  error and signed Wald statistic `(slope - 1)/SE`. In the two principal
  stages, constant outcomes and nonoverlapping regressor supports leave
  the fit fields blank. The strict stage records the failure and stops.
- `summary.csv` records the empirical slope, model standard error and Wald
  summaries for the two principal stages. `quantiles.csv` records type-2
  quantiles for the null pivots. The signed distribution includes the
  0.995 quantile requested in the source and the intended 0.975 comparison.
  The absolute distribution includes the low probabilities in the source
  and their intended upper-tail counterparts.
- `rejection.csv` reports Table 7.2's four two-sided significance levels.
  The primary rejection rates divide by the usable fit count. Their
  binomial Monte Carlo standard errors use the same denominator. The
  asymptotic comparison uses the author's noncentrality
  `0.5 / mean(null slope SE)^2`.

The default run has 10,000 usable null fits and 9,920 usable alternative
fits. The strict stage stops at attempt 5,877. At the nominal 5% level,
the native size is 3.06%, the usable-fit power is 21.60%, and the
asymptotic comparison is 49.86%.

### Historical rejection counts

The historical Stata stream produced 71 missing alternative Wald statistics
among 10,000 attempts. The companion program's threshold comparison counts
numeric missing values as above the cutoff. Its reported 1% power of 0.73%
therefore implies 73 rejections including those 71 missing statistics, or
2 rejections among 9,929 usable fits. The `author_rule_size` and
`author_rule_power` columns reproduce this counting rule on the native
stream. For example, the native 1% rates are 1/9,920 using estimable fits
and 81/10,000 using the author rule.
[Stata missing-value comparisons](https://www.stata.com/support/faqs/data-management/logical-expressions-and-missing-values/) ·
[Historical log](https://cameron.econ.ucdavis.edu/mmabook/mma07p3montecarlo.txt)

## Verify

Place the author `.do` and `.txt` files in one directory and run the
audit from the repository root with Python and R available.

```sh
python3 examples/mma07p3montecarlo/verify_simulation.py \
  target/release/examples/mma07_probit_wald_simulation /path/to/author-files /path/to/fresh-audit \
  --shell target/debug/tabdat-explore-rs
```

The default audit regenerates the stream, compares the ordered samples and
fits with R, and checks the report calculations, output guards and a small
deterministic replay. The optional shell argument also checks the Figure 7.2
density and all its line coordinates.

The audit matches all 1,035,080 generated outcomes and 25,796 usable fits.
The largest absolute discrepancies are `2.73e-10` for generated regressors
and `7.62e-11` for fitted statistics. The independently calculated density
agrees within `2.13e-12` across its 484 numerical fields. All 242 SVG vertices
are checked and both output modes produce identical artifacts.

[Author program](https://cameron.econ.ucdavis.edu/mmabook/mma07p3montecarlo.do) ·
[Historical log](https://cameron.econ.ucdavis.edu/mmabook/mma07p3montecarlo.txt)
