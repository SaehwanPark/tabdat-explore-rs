# Charter fishing probabilities and individual choices

Use the [Table 14.2 design](README.md#source-sample-and-design) to ask
how the probability of charter fishing varies with its price relative
to pier fishing. This Bayesian analysis extends the published comparison.
The [author program](https://cameron.econ.ucdavis.edu/mmabook/mma14p1binary.do)
and the original source definitions are unchanged.

## Replay

From the repository root, use the original `Nldata.asc` with the digest
in the [source notes](README.md). The file contains 1,182 observations.
The included converter groups numeric fields across line breaks.

```sh
set -e
root=$PWD
work=$(mktemp -d)
cargo build --release --locked --bin tabdat-explore-rs
LC_ALL=C awk -f examples/mma14p1binary/nldata_to_csv.awk /path/to/Nldata.asc > "$work/Nldata.csv"
(cd "$work" && "$root/target/release/tabdat-explore-rs" --text \
  -f "$root/examples/mma14p1binary/bayes.td")
```

[The script](bayes.td) keeps the 178 pier and 452 charter observations
in source order. It uses a binary indicator for charter (mode 4) and
`lnrelp = ln(pcharter / ppier)`. The two fits use the same 630 rows,
an intercept and one slope. The four curves in `charter.svg` show the
ordinary logit fit, the posterior mean probability and its two pointwise
credible limits. The lines connect observed prices.

```text
logit charter lnrelp
predict classical, pr
bayes, chains(4) burnin(500) draws(2000) seed(1414): logit charter lnrelp
estat bayes
predict probability, pr interval
predict choice_rep, posterior_predictive std interval
```

## Interpretation

| Parameter | Logit MLE | Posterior mean | Posterior SD | Central 95% credible interval | R integration mean |
| --- | ---: | ---: | ---: | --- | ---: |
| Intercept | 2.05313 | 2.00477 | 0.16146 | 1.70165 to 2.32754 | 2.00717 |
| Log price ratio | −1.82253 | −1.77196 | 0.13738 | −2.05426 to −1.51396 | −1.77360 |

Higher charter prices relative to pier prices are associated with lower
charter choice probabilities. At the posterior mean slope, increasing
the price ratio by 10% multiplies fitted odds by about 0.845. This is
a model-based association. An exogenous price intervention would require
additional identifying assumptions.

The intercept prior is centered at the **mean predictor** (0.27456).
It is normal with mean zero and SD 1.5. The independent prior on the
slope has mean zero and SD 0.79265, the reciprocal of the population SD
of `lnrelp`. Output reports the intercept at zero log price ratio, where
the prices are equal. Average fitted probabilities are 0.71746 by
maximum likelihood and 0.71628 after posterior averaging.

For the first observation, the posterior mean probability is 0.85026
with a 95% credible interval of 0.81223 to 0.88535. In the simulated
responses, 85.1% are ones. Their SD is 0.35609, and the predictive
interval spans 0 to 1. The first interval describes uncertainty in a
probability. The second describes variation in one binary response.
The fitted probability is averaged across the draws after applying the
logistic link to each linear index.

## Method and checks

The four chains discard 500 sweeps each and retain 2,000 each without
thinning. A coordinate update evaluates a Bernoulli likelihood plus a
proper prior on the working scale. The implementation follows
[Neal's stepping-out and shrinkage algorithms, Figures 3 and 5](https://arxiv.org/pdf/physics/0009028).
The initial width is twice the conditional SD at the maximum local
likelihood curvature, capped by prior width for a uniform prior.
The sampler randomizes the initial interval and the allocation of up to
63 extra widths between the two sides. This permits a bounded search
even if the full slice is wider. An excessively short search can slow
mixing. The implementation fails on loss of representable slice height,
exhausted shrinkage or excessive likelihood work.

For these chains both R-hat values were below 1.001. The minimum bulk
or tail ESS exceeded 4,030. Inspect diagnostics for each new run.
A single chain cannot report R-hat. A proper prior permits separated or
single-outcome samples, where estimates can depend heavily on that prior.
For a failure case, `bayes: logit mode lnrelp` rejects the original 2/4
codes and clears the active estimation. A failed prediction leaves the
retained fit and current data intact.

Run the independent audit with Python 3.10 or later and base R. Supply a
fresh destination for each run. These tools are only needed for validation.

```sh
python3 -B examples/mma14p1binary/verify_bayes.py \
  target/release/tabdat-explore-rs /path/to/Nldata.asc "$work/check"
```

[The R reference](bayes_reference.R) integrates the joint posterior over
the original intercept and slope. It compares 181 and 361 nodes per axis,
checks negligible outer density and requires all changes below 0.001.
It computes the CDF of the linear index at each price by integrating up
to the corresponding intercept cutoff at every slope. The transformed
quantiles are pointwise probability limits.

[The checker](verify_bayes.py) verifies the file digest, row keys, prepared
variables, prior scales, parameter order, all 630 probability means,
1,260 credible limits and the 630 sets of response summaries. It also
checks seeded JSON and SVG replay, physical ordering at price ties and
all 2,520 SVG coordinates. The maximum discrepancy in parameter means and
SDs was below 0.94 reported Monte Carlo standard errors. The fixed-seed
gate is 7. For probabilities it checks discrepancies on the log-odds
scale, using the integrated index SD divided by the square root of the
minimum ESS. It allows 7 units for means and 18 for endpoints, accounting
for the larger sampling error of 2.5% quantiles in near-normal marginals.
The respective maxima were 0.86 and 4.81 units or less. Simulated means
used Bernoulli SDs on the response scale, with maximum scaled error 2.35
or less. These checks measure simulation accuracy on this design.

[Additional numerical checks](../../crates/tabdat-stats/tests/fixtures/bayes_mcmc/logit.R)
cover separation, custom normals, bounded slope priors and a second
correlated predictor. A flat conditional four times the maximum bracket
width tests the randomized cap over 65,536 independent transitions.
