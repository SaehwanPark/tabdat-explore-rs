# Inspecting the Chapter 13 regression chains

Do the four chains give a consistent picture of slope uncertainty?
Use the same simulated observations, centered priors, sampler and first
equation as the [separate fits](separate.md). The three figures are
diagnostic extensions of the example. They describe the posterior for
one response without estimating the SUR error correlation.

Run from the repository root. The example generates the data locally.
Each output path must be new.

```sh
root="$PWD"
work=$(mktemp -d)
cargo build --release --locked --bin tabdat-explore-rs
cargo run --release --locked -p tabdat-stats --example mma13_bayesian_sur -- "$work/sur"
(cd "$work/sur" && "$root/target/release/tabdat-explore-rs" --text \
  -f "$root/examples/mma13p2bayesgibbs/diagnostics.td")
```

[The script](diagnostics.td) keeps 2,000 draws per chain after 500 burn-in
sweeps, with seed 10101 and no thinning. It first shows `estat bayes`.
Use that table alongside the three SVG files under `"$work/sur"`.
The files include numeric values in the markup. Share a trace only if
you are comfortable sharing all posterior samples.

1. Open `trace.svg`. Each panel identifies a parameter on its original
   scale. Follow each chain across retained draws 0 through 1,999.
   A sustained shift in one color or flat segments merit investigation.
2. In `density.svg`, check whether pooling the chains hides differences
   visible in the traces. Bar area is posterior mass. It integrates to
   one separately for each parameter.
3. In `autocorrelation.svg`, inspect the dependence within each chain.
   All lag-zero points equal one. Here the four lag-one correlations for
   `x1` are 0.01587, −0.01065, −0.02891 and −0.00895. The largest absolute
   slope correlation over lags 1 through 30 is 0.04640.

| Parameter | Mean | Posterior SD | Central 95% interval | Split R-hat | Bulk ESS | Tail ESS |
| --- | ---: | ---: | --- | ---: | ---: | ---: |
| Intercept | 0.99451 | 0.03278 | 0.93048 to 1.05914 | 1.00061 | 8024 | 7535 |
| x1 | 0.98831 | 0.03133 | 0.92663 to 1.05039 | 1.00063 | 8151 | 7474 |
| sigma | 1.03286 | 0.02316 | 0.98877 to 1.07981 | 0.99992 | 7798 | 8015 |

The sampled slope is concentrated near the generating value one.
The chains overlap with little short-lag persistence. These checks
cannot prove convergence or validate the likelihood. An ESS estimate
can exceed the retained count with negative serial dependence.

## Check the export

Run this optional development check from the same shell.

```sh
python3 -B examples/mma13p2bayesgibbs/verify_diagnostics.py \
  target/release/tabdat-explore-rs "$work/sur/observations.csv" "$work/check"
```

[The check](verify_diagnostics.py) uses Python's standard library. It
extracts 24,000 trace values, recomputes the means, sample SDs and
interpolated limits, then checks all 90 pooled bin counts and densities
and all 372 normalized within-chain lag sums. It checks the line and bar
positions against each panel's bounds. Absolute tolerances are 1e-12
for the unit-scale numerical results and 1e-9 SVG units for coordinates,
allowing for summation order and floating-point scaling. The two runs
must produce byte-identical JSON and SVG files. See the
[separate reference](separate.md) for independent integration of the
likelihood and priors.

The same three commands work after [Bayesian logit](../mma14p1binary/bayes.md).
There is no residual-scale parameter in that model. `bayes linear`
retains an analytic approximation without chains, so `bayesplot` rejects
that fit. The [command help](../../crates/tabdat-reporting/src/help/topics/bayesplot.md)
explains limits and constant chains.
