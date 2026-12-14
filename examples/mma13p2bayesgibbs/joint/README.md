# How different are the two slopes?

[Chapter 13's first system](../README.md) has two responses on the same
1,000 observations. Each equation has its own predictor. The true slopes
are both one. The error correlation is −0.5. Estimating the equations
jointly lets us compare the slopes while retaining their dependence.

## Run

Build the CLI and the deterministic Chapter 13 generator in the repository
root. The two scripts use only Rust. They leave the input CSV intact.

```sh
cargo build --locked --release --bin tabdat-explore-rs
cargo build --locked --release -p tabdat-stats --example mma13_bayesian_sur
repo=$PWD
example="$repo/examples/mma13p2bayesgibbs/joint"
bin="$repo/target/release/tabdat-explore-rs"
work=$(mktemp -d)
cd "$work"
"$repo/target/release/examples/mma13_bayesian_sur" generated
cp generated/observations.csv .
"$bin" --json -f "$example/chains.td" > chains.jsonl
"$bin" --json -f "$example/paired.td" > result.jsonl
```

Use `--text` in another fresh directory with `observations.csv` for a
terminal report. Choose new output paths when rerunning. The scripts write
SVGs, CSVs and two predictive Parquet files. The trace includes raw samples.

## Check four chains

[The first script](chains.td) discards 1,000 sweeps from each chain and
retains 2,000 draws per chain. It compares the slopes at every draw.

```text
use observations.csv
bayes, draws(2000) burnin(1000) chains(4) seed(10101): sureg (y1 x1) (y2 x2)
estat bayes
lincom y1__x1 - y2__x2
bayesplot trace, saving("trace.svg") noopen
```

The slope difference has posterior mean −0.05089, SD 0.03819 and central
95% credible limits [−0.12446, 0.02475]. The fraction above zero is
0.09225. There is appreciable uncertainty about the sign. These limits
include zero. A continuous prior assigns zero probability to exact
equality, so this calculation does not give a probability of equality.

Across the seven parameters and the contrast, the largest rank-normalized
split R-hat is 1.00097. The smallest bulk or tail effective sample size
exceeds 7,300. Inspect `trace.svg` as well. These checks show agreement on
this run without guaranteeing convergence for other data or priors.
`joint_means.csv` gives posterior means and pointwise 95% credible limits
for the two regression functions at all 1,000 predictor pairs.

## Compare with the Chapter 13 run

[The second script](paired.td) uses one chain, 5,000 burn-in sweeps and
50,000 retained draws. This follows the first specification in the
[companion program](https://cameron.econ.ucdavis.edu/mmabook/mma13p2bayesgibbs.sas)
with the reproducible native random streams. Historical book draws used
a clock seed. Single-chain R-hat is unavailable. Inspect `joint_density.svg`
and `joint_acf.svg`. The trace for this run would exceed 250,000 points.

| Quantity | Posterior mean | Posterior SD |
| --- | ---: | ---: |
| First slope | 0.98073 | 0.02639 |
| Second slope | 1.03134 | 0.02753 |
| Difference | −0.05061 | 0.03822 |
| Error covariance | −0.53899 | 0.03689 |

The estimated probability that the first slope exceeds the second is
0.09316. For comparison, [classical SUR](../sureg/README.md) estimates
a difference of −0.05066 with a two-sided p-value of 0.18380 under equal
slopes. The two calculations answer different questions.

The coefficient priors are independent normals with mean zero and
**variance 10**. The two intercepts refer to zero predictor values. A
single `prior(coefficients,normal(0,1))` sets the shared **standard
deviation** to one. The error precision has a Wishart(5,I) prior.
Paired observations are independent across rows. The common covariance
and the regressors' exogeneity are modeling assumptions. The command
accepts exactly two responses and one predictor per equation. Both
equations use a common complete sample.

## Predict a mean or a new response

For the first pair, the 90% credible interval for the second regression
mean is [0.41544, 0.53088]. The 90% predictive interval for a new second
response is much wider at [−1.19554, 2.12728] because it includes a new
error draw. The script limits the 50,000-draw response export to the
first ten pairs. Each saved file contains 500,000 values.

```text
predict mean2, xb interval equation(y2) level(90)
predict response2, posterior_predictive std interval level(90) equation(y2)
```

Each request needs just the selected predictor. A missing predictor
leaves its row empty in the summary and skips that row in the raw file.
Keep row order fixed between requests. Join `first.parquet` and
`second.parquet` by all three keys (`observation_index`, `chain` and
`draw`) to recover paired predictions. Their errors use the same two
independent normals transformed by the covariance at that iteration.

## Independent replay

[The optional audit](check.py) uses base R and Python 3.13 with NumPy,
SciPy, `arviz-stats` 1.3.3 and DuckDB. Run after the two JSON commands.

```sh
python3.13 -m venv "$work/verify"
"$work/verify/bin/python" -m pip install arviz-stats==1.3.3 duckdb numpy scipy
"$work/verify/bin/python" -B "$example/check.py" "$work"
```

The checker regenerates the random streams, validates all input values,
and runs the [raw-observation R sampler](../reference.R) for each of five
chains. It compares the four-chain trace's 56,000 values and plotted
coordinates, 6,000 mean and limit fields, 210 density bins, 217 within-chain
autocorrelations and both slope contrasts. NumPy factors the covariance
for each of the 50,000 retained draws and reconstructs 1,000,000 saved
responses and 140 summary fields. The scaled bound of 2e−11 allows for
the independent QR and covariance calculations. Maximum scaled errors
were 6.06e−15 for the four-chain traces and means and 7.32e−15 for the
paired predictions. Debug and release prediction CSVs agreed exactly.
Individual response draws differed by up to 8.89e−16 between builds.

ArviZ checks 72 diagnostics with relative tolerance 1e−8. MCSE for a
posterior SD uses the effective sample size of squared deviations from
the pooled mean, following [posterior](https://mc-stan.org/posterior/reference/mcse_sd.html).
For folded R-hat, values bracketing the median can have identical
distances in one build and slightly unequal distances in another.
On this run the `sigma12` folded ranks changed from a tie to ranks
1 and 2, shifting R-hat by 0.000002. The audit compares every original
rank, checks that differences in folded ranks are confined to those two
central values, and recomputes R-hat on the actual serialized trace.
