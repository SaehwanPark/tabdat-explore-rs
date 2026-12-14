# Correcting a noisy regressor in a logit

What can we recover about a latent slope when the error variance is
known? Use the first replication of the [corrected Table 26.1
experiment](README.md) from MMA §26.5, p. 919. The [authors' January 2007
program](https://cameron.econ.ucdavis.edu/mmabook/mma26p1melogit.do)
studies attenuation with ordinary logit. The correction here extends that
design. See also this [comparison of likelihood and calibration
methods](https://pubmed.ncbi.nlm.nih.gov/10985228/).

## Reproduce the comparison

The simulation example saves the first 1,000 observations as well as its
usual summaries. Request two replications for a short run. The first one
is identical to the first replication of the 1,000-replication experiment.
From the repository root, run

```sh
root=$PWD
work=$(mktemp -d)
cargo build --locked --release --bin tabdat-explore-rs
cargo run --locked --release -p tabdat-stats --example mma26_measurement_error \
  -- "$work/run" 1000 2 10101
(
  set -eu
  cd "$work/run"
  "$root/target/release/tabdat-explore-rs" --json \
    -f "$root/examples/mma26p1melogit/correction.td" > events
)
```

The [script](correction.td) uses 889 events and 111 nonevents. The same
people, outcomes and standardized noise draws appear at all six ratios.
`w0` is observed without error. Each other fit sees only the named noisy
measurement. Read `events` for the model results, `correction.csv` for
predictions and `probabilities.svg` for four probability curves. Use a
fresh directory for each run. Both the CSV and SVG are exclusive outputs.

## Read the slope and uncertainty together

The unobserved X is uniform on [0,1]. The conditional log odds are
1 + 2X. We observe W = X + U, where U is independent Gaussian noise.
The noise-to-signal ratio r is Var(U) / Var(X). Since Var(X) = 1/12,
the command takes `ratio(1)` to mean a noise SD of about 0.288675.

| r | Proxy | Ordinary slope on W | Corrected slope on X | Corrected model SE |
| ---: | --- | ---: | ---: | ---: |
| 0 | `w0` | 2.101935 | 2.101935 | 0.384375 |
| 0.04 | `w004` | 1.914228 | 2.017858 | 0.389792 |
| 0.25 | `w025` | 1.443531 | 1.854089 | 0.423110 |
| 1 | `w1` | 0.761651 | 1.536704 | 0.531793 |
| 4 | `w4` | 0.211044 | 1.011647 | 0.818370 |
| 9 | `w9` | 0.062981 | 0.572114 | 1.117603 |

At r = 1 the corrected slope is closer to 2. With row-robust inference
its SE is 0.518880 and its 95% interval is [0.519718, 2.553689].
At r = 9 the estimate remains far below 2 and its SE is almost twice
the point estimate. One replication does not establish average bias
or confidence interval coverage. Observing a noisy proxy cannot supply
the same information as observing X.

The fitted slope describes the change in log odds over one unit of X.
For an observation W = w, `predict p, pr` integrates the logistic response
over a normal distribution with center w and SD sqrt(r/12), truncated
to [0,1]. This distribution follows from the assumed uniform latent
density and Gaussian measurement law. A proxy outside [0,1] is possible.
The chart shows the resulting flattening near and beyond the support
bounds, with pointwise model-based 95% intervals. The measurement law
and its ratio are treated as known throughout.

## Independent checks

Optional development checks need Python 3.10+ and R. In the same shell
run

```sh
(
  set -eu
  cd "$work"
  PYTHONPATH="$root/examples/mma26p1melogit" python3 -c \
    'from verify_measurement_error import write_draw_stream; write_draw_stream("draws.csv.gz", 1000, 1, 10101)'
  Rscript --vanilla "$root/examples/mma26p1melogit/correction_reference.R" draws.csv.gz ref
  python3 "$root/examples/mma26p1melogit/verify_correction.py" run ref draws.csv.gz
)
```

[The R replay](correction_reference.R) reconstructs X, the noise and the
outcome independently, fits ordinary logit with `glm`, and calls an
[independent mixture likelihood](../../crates/tabdat-stats/tests/fixtures/eiv_logit/reference.R).
It uses 2,048-panel Simpson integration on the full support, BFGS and
numerical score derivatives with extrapolation. Adaptive integration
checks four probabilities, including the most extreme proxies. Direct
Gaussian tail differences and one-dimensional optimization check the
best threshold likelihood as the magnitude of the slope grows.

[The verifier](verify_correction.py) checks the original uniform draws
exactly. The R text round trip allows 3e−16 for the latent draws and
1e−11 for measurements computed with independent normal quantiles.
Different optimization, integration and differentiation methods allow
1e−8 for corrected fit fields and 2e−9 for probabilities, delta SEs and
endpoints. On this sample, the largest differences were 1.1e−9 across
147 fit fields and below 7e−11 across 28,000 prediction values. The
8,000 plotted coordinates also agree to better than 2.4e−8 pixels.

The 32-row fixture separately checks a difficult failure. With
`ratio(4)` on the `mixed` column the likelihood keeps improving along
a steepening threshold near x = 0.47145, despite overlap in the proxy.
The bounded command fails without returning a finite slope or covariance.
