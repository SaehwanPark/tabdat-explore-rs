# Gaussian posterior simulation for the Chapter 13 equations

How much slope uncertainty remains if we fit each response separately?
Use the 1,000 pairs generated for the [first Table 13.3 case](README.md).
Each outcome has its own predictor. The data-generating intercepts and
slopes are 1, and the disturbance correlation is −0.5.

## Run from the repository root

```sh
cargo build --release --locked --bin tabdat-explore-rs
work=$(mktemp -d)
cargo run --release --locked -p tabdat-stats --example mma13_bayesian_sur -- "$work/sur"
root=$PWD
(cd "$work/sur" && "$root/target/release/tabdat-explore-rs" --text \
  -f "$root/examples/mma13p2bayesgibbs/separate.td")
```

[The script](separate.td) fits `y1` on `x1` and `y2` on `x2`. It discards
500 sweeps per chain and retains 2,000 in each of four chains, using
seeds 10101 and 20202. `estat bayes` reports Monte Carlo errors and
mixing diagnostics. `predict` adds a simulated response mean, central
95% interval and SD to each row. In the same session you can write
all draws for a subset of current observations after the second fit.

```text
keep if row <= 10
predict unused, posterior_predictive saving("first_ten.parquet")
```

This produces 80,000 records. The first original row has observation
index 0. Each simulated response adds an independent Gaussian disturbance
to the draw-specific regression mean. Reordering or removing rows can
change the random innovations assigned to remaining observations.

## What the simulation estimates

Each Gaussian likelihood uses the residual SD as its noise parameter.
The slope and the expected outcome at the mean predictor have independent
normal priors with mean 0 and variance 10. The command accepts an SD, so
the script supplies the square root of 10. The reported intercept is
transformed back to x = 0. The residual SD has a half-Student-t prior
with 4 degrees of freedom, scaled by the population SD of that response.
The sampler uses a [conditionally conjugate auxiliary-variable representation](https://matt-p-wand.net/publicns/Wand11.pdf#page=29)
and a joint Gaussian update for the two coefficients.

| Equation and parameter | Posterior mean | Posterior SD | Central 95% credible interval | Mean from R integration |
| --- | ---: | ---: | --- | ---: |
| 1 intercept | 0.99451 | 0.03278 | 0.93048 to 1.05914 | 0.99449 |
| 1 slope | 0.98831 | 0.03133 | 0.92663 to 1.05039 | 0.98788 |
| 1 residual SD | 1.03286 | 0.02316 | 0.98877 to 1.07981 | 1.03309 |
| 2 intercept | 1.03412 | 0.03199 | 0.97056 to 1.09545 | 1.03326 |
| 2 slope | 1.03258 | 0.03197 | 0.96929 to 1.09526 | 1.03327 |
| 2 residual SD | 1.01229 | 0.02271 | 0.96935 to 1.05840 | 1.01229 |

See [diagnostic figures](diagnostics.md) for traces, posterior densities
and within-chain correlations for the first equation.

Both slope intervals include the generating value of 1. The corresponding
joint SUR slope SDs are 0.02639 and 0.02753. The two single-equation SDs
are about 19% and 16% larger, respectively. Joint estimation can use
cross-equation dependence with distinct regressors. Prior choices also
differ here. The SUR case puts priors on the zero-predictor intercepts
and a Wishart prior on joint precision. This comparison cannot isolate
the effect of correlation alone.

For row 1, the predicted response means are 0.5643 and 0.4606. The central
predictive intervals run from −1.5048 to 2.6203 and from −1.5088 to 2.4399.
Both contain the generated outcomes of −0.2453 and 0.3304. Individual
response uncertainty includes the residual variation even when the slopes
are tightly estimated. The two calls produce separate marginal predictions.
They cannot recover a joint probability for the pair.

## Evidence and limits

Run the independent audit with Python 3.10 or later and base R after the
commands above. Choose a fresh destination for each run.

```sh
python3 -B examples/mma13p2bayesgibbs/verify_separate.py \
  target/release/tabdat-explore-rs "$work/sur/observations.csv" "$work/check"
```

[The reference](separate_reference.R) analytically integrates the normal
coefficients conditional on the residual SD and uses numerical quadrature
on log SD. It checks that doubling grid resolution changes each quantity
by less than 1e-5 times the larger of one and its magnitude. It includes
both the expected conditional variance and variance of the conditional
mean for all 2,000 predictive distributions.

[The audit](verify_separate.py) checks sample size, prior parameterization,
diagnostic order, full JSON replay and numerical agreement. All six
[rank-normalized split R-hat values](https://mc-stan.org/posterior/reference/rhat.html)
were below 1.001. The smallest bulk or tail ESS exceeded 7,470.
Parameter mean and SD differences reached 2.38 and 1.60 Monte Carlo
standard errors (MCSE) at most, below the respective gates of 6 and 7.
For the predictive means and SDs, the maximum discrepancies were 3.65
and 2.62 units of reference predictive SD divided by the square root of
the smallest parameter ESS capped at 8,000. The gate is 8 such units.
For parameter and first-row predictive endpoints, the gate is 18 analogous
units, allowing about six normal-approximation quantile standard errors
at the 2.5% tails of these near-normal distributions. These are regression
checks on fixed seeds. They do not guarantee convergence for new data.

Two runs with the same executable produced byte-identical JSON. Comparing
debug and release builds on Apple Silicon, three of the 8,000 predictive
summary cells differed by at most 8.89e-16. Use numerical tolerances across
builds or platforms.

[Additional fixtures](../../crates/tabdat-stats/tests/fixtures/bayes_mcmc/reference.R)
cover default, custom normal and bounded uniform priors, plus all entries
of a five-parameter covariance matrix with three correlated predictors.
The [command help](../../crates/tabdat-reporting/src/help/topics/bayes_prefix.md)
lists sample, work and output constraints. Perfect fits, nonpositive prior
scales and duplicate predictor names are examples of rejected inputs.
