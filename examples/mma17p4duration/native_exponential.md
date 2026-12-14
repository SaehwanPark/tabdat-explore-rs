# Exponential regression for re-employment

Reproduce the exponential coefficient column of MMA Table 17.8 with
[the authors' program](https://cameron.econ.ucdavis.edu/mmabook/mma17p4duration.do)
and `ema1996.dta`. The original sample contains 3,343 spells, 1,073
observed full-time exits and 2,270 right-censored spells over 20,887
two-week intervals. The 102 rows with all four status flags zero are
included as censored. Use the DTA conversion for the full set of 40
predictors because the companion ASCII file omits `stateur`.

## Run the analysis

Follow the [preparation and offset example](README.md#reproduce-the-original-analysis)
in a fresh directory. Keep `repo` set to the absolute repository path.
That example produces `duration.csv`, `native.json` and `reference/`.
Only the CSV and the Rust application are needed to run the new script.

```sh
ex="$repo/examples/mma17p4duration"
"$repo/target/debug/tabdat-explore-rs" --json -f "$ex/native_exponential.td" > duration.json
python3 -B "$ex/check_native_exponential.py" reference
```

For a terminal report run the same script with `--text` in another
directory containing a copy of `duration.csv`. The script creates
`exponential_points.csv` without replacing existing files. It validates
the full design, generates two interactions, fits the model, predicts each
spell, then varies UI receipt and both products together and restores all
source columns. The final table checks score sums separately by UI group.

A smaller example using just two predictors is

```text
use duration.csv
stset spell, fail(censor1=1)
streg reprate ui, nohr robust dist(exponential)
predict log_rate, xb
predict rate, hazard
predict H, cumhaz
predict S, survival
```

The equivalent explicit fit is `streg spell reprate ui, failure(censor1) dist(exponential) robust`.
After declaration, `streg, dist(exponential)` estimates the common
rate as events divided by total time at risk. The default includes an
intercept. With `noconstant` supply at least one predictor. `nohr` requests
the default log-hazard coefficients explicitly. Use [`hr`](hazard_ratios.md)
to report hazard ratios with a predictor design.

## Read the full model

| PH term | Coefficient | Robust standard error |
| --- | ---: | ---: |
| Intercept | -4.079107 | 0.876710 |
| UI receipt | -1.424561 | 0.249392 |
| Replacement rate times UI | 0.965590 | 0.611841 |
| Disregard rate times UI | -0.199064 | 1.019118 |

The fitted hazard per two-week interval is `h = exp(X beta)`. At
replacement rate r and disregard rate d, the UI hazard ratio is
`exp(b_ui + r b_rr_ui + d b_dr_ui)`. The UI coefficient alone applies at
r = d = 0. Conditional comparisons are observational. Other exits are
censored for the selected cause. `S(t) = exp(-t h)` describes net survival
for that cause. Competing-risk incidence requires the hazards of the other
causes too. Interpretation assumes the specified hazard and appropriate
censoring for the target.

The density log likelihood is the sum of event times the linear index
minus integrated hazard for each row, `sum(delta X beta - t h)`. Adding
`sum(delta log t)` gives the normalized likelihood used in the authors'
output. For binary events this equals the Poisson log likelihood with
exposure t. The two fits share the numerical solver. The duration result
has its own model state, likelihood labels and predictions.

| Log likelihood | Full model | Same-sample null |
| --- | ---: | ---: |
| Density | -3946.580631 | -4258.381292 |
| Normalized | -2700.690270 | -3012.490932 |

The slope Wald statistic is 565.236945 on 40 degrees of freedom
(p = 6.0004e-94). The likelihood-ratio difference is 623.601323.
Robust inference withholds its chi-squared p-value. The score balances
verify fit equations. They do not test the constant-hazard assumption.

## Scope and verification

- Fit one unweighted spell per row with entry at zero. Require positive
  finite time, an exact binary failure indicator and at least one observed
  event after joint exclusions. Missing and nonfinite required values
  exclude a row before support checks. A declaration is also checked on
  its own sample. No delayed entry or shape parameter.
- Use inverse observed information by default. `robust` gives independent
  spell scores with N/(N−1). `cluster(group)` instead sums scores by exact
  group key with G/(G−1), requiring at least two retained groups. Both
  use normal inference. A singular slope covariance precludes a joint Wald
  test. The intercept-only model has no slope tests.
- Keep N ≤ 10,000, P ≤ 64, N > P and N P² ≤ 20,000,000 for P coefficients.
  Predictions use up to 10,000 current rows. Index and rate need only X,
  and cumulative hazard and survival also need nonnegative time. At zero
  the latter give zero and one. No event or cluster column is needed for
  scoring. Missing or nonfinite required values give NULL. Negative
  complete times and unrepresentable requested values fail atomically.
  A survival probability rounded to zero is valid.
- The [checker](check_native_exponential.py) compares 1,936 fit values
  including all 1,681 covariance entries against both the offset fit and
  R survival 3.8.12 `survreg` with exponential AFT signs reversed.
  All 197,237 exported cells pass, including 147,092 exact source cells.
  The largest error divided by one plus the absolute reference was
  3.80e-14. Absolute tolerance 1e-9 plus 1e-8 relative allows independent
  optimizer rounding. Positive rates, survival values, mean durations
  and p-values use a 1e-300 absolute floor to detect lost tails.
  The [offset audit](README.md#observed-validation) separately checks the
  authors' printed results. R and Python are development tools.
- A [72-spell control](../../crates/tabdat-stats/tests/fixtures/exponential/reference.R)
  checks two designs and three covariance choices with 12 clusters.
  Regression tests cover time rescaling, invalid support and rank,
  overflow, exact event codes, retained state and prediction failures.
