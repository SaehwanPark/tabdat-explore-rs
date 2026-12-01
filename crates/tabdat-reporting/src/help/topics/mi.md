# mi gaussian

`mi gaussian y x1 x2, id(row_id) seed(integer) imputations(10) burnin(500) thin(1000) into(completed estimates [trace]) [analysis(ols|logit) joint diagnostics(draws)]`

Draw completed datasets under a joint Gaussian model for the fully observed
outcome and two partly observed numeric predictors. Use a unique, nonmissing
BIGINT key. The original outcome and observed predictor values are copied as
DOUBLE. Rows are ordered by imputation number and input key. Supply a
nonnegative 64-bit seed, 2–100 imputations, 0–10,000 burn-in
sweeps and 1–10,000 sweeps between saved datasets.

The complete cases initialize the mean and sample covariance. Each sweep draws
missing values from their conditional normal distributions, then draws the
mean and covariance from their posterior under the noninformative
normal-model prior. The first saved dataset follows `burnin+1` sweeps. At least
four complete cases, a resolved covariance and 5–10,000 input rows are
required. The work limit is 100 million row-sweeps. Observed values must be
finite with magnitude at most one million.

The first named table contains the completed rows and becomes active. Use
`use estimates` to open the second named table with one estimate and
model-based standard error per coefficient and imputation. The default
`analysis(ols)` places the completed sample size minus three in `complete_df`.
`analysis(logit)` requires a fully observed binary outcome with both values
and leaves `complete_df` NULL for the Bernoulli maximum-likelihood fit.
All output names must be available. If generation, a fit or publication fails, the command leaves the
active dataset and named tables as they were. Prior retained fits remain
available. The completed-data estimates can be pooled in a separate report.

Use `joint` to report the pooled estimates and full within, between and total
covariance matrices. The D1 test sets both slopes to zero with the intercept
unrestricted, using an average relative variance increase and a
large-complete-data reference. The named tables have the usual columns.

Use `diagnostics(draws)` with a third fresh name in `into()`. The command
runs four separate diagnostic chains, with the same burn-in length and
100–2,000 consecutive posterior draws per chain. It reports rank-normalized
split R-hat with folding, bulk ESS and tail ESS for the three Gaussian means,
marginal standard deviations and pairwise correlations. The trace table uses
`chain` and `sweep` keys and contains the exact diagnostic inputs. The
100-million row-sweep limit covers the imputation and diagnostic chains.
Diagnostics leave the primary imputation stream and its saved fits unchanged.

See the [Chapter 27 example](https://github.com/SaehwanPark/tabdat-explore-rs/blob/main/examples/mma27p1milinear/normal_mi.md)
for the original source workflow and independent reference checks.
The [case-1 logit example](https://github.com/SaehwanPark/tabdat-explore-rs/blob/main/examples/mma27p3milogit/README.md)
uses the original Rubin scalar pooling convention.
