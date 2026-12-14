# Does training raise hourly pay?

The first-year regression estimates a **0.159** increase in log pay per ten
hours of training. Comparing the same worker across years gives **0.079**.
What changes when you remove persistent differences between workers?

Use this [native script](analysis.td) with a [simulated panel](workers.csv)
of 160 workers followed for four years. The simulation sets the effect to
0.08 and lets an unobserved factor affect both training and earnings.
All data needed for the analysis ship with the repository.

## Run from the repository root

```sh
set -eu
lab="$PWD/examples/graduate"
bin="$PWD/target/release/tabdat-explore-rs"
cargo build --locked --release -p tabdat-explore-rs
work=$(mktemp -d)
(
  cd "$work"
  cp "$lab/workers.csv" .
  "$bin" --text -f "$lab/analysis.td"
)
printf 'Open the chart and four CSV files in %s\n' "$work"
```

Use a fresh directory each time. A duplicate worker-year stops the script at
`isid`. A pre-existing `training.svg` stops it before the CSV exports and
leaves the original chart intact. No Python, R or remote data are needed
to run the built application.

![At skill zero the solid OLS line rises more steeply than the dashed IV line from 30 to 70 hours.](preview.svg)

The [preview](preview.svg) reproduces `training.svg`. `profiles.csv` contains
the same 41 comparisons at a skill score of zero, one per hour.

## Read the estimates

Each slope below is in natural log points per ten hours. The first three
fits use 158 first-year observations and adjust for measured skill. Fixed
effects use repeated observations and a common linear time trend.

| Question | Training slope | SE | Uncertainty |
| --- | ---: | ---: | --- |
| How does mean log pay vary across workers? | 0.15924 | 0.01685 | OLS, HC1, t(155) |
| What variation does the randomized offer identify? | 0.04890 | 0.03094 | 2SLS, HC1, conventional t(155) |
| How does the conditional median vary? | 0.14167 | 0.02005 | Median regression, IID Hall–Sheather, normal |
| How does log pay vary within a worker? | 0.07859 | 0.00714 | Worker-clustered FE, t(159) |

1. **Selection into training.** Ability raises pay and training in the
   simulation. OLS omits ability. The small VIF of 1.08 concerns collinearity
   among observed regressors and says little about this omission.
2. **Instrument relevance and exclusion.** The offer is randomized each
   worker-year. It affects pay only through training by construction. With
   skill included, `estat firststage` gives partial R² 0.380 and an HC1 Wald
   F(1,155) of 82.105. The conventional partial F printed by the fit is
   94.841. Neither test establishes exclusion. Testing a zero training
   effect with `estat ar` gives HC1 χ²(1) = 1.999, p = 0.157. The inverted
   95% set [−0.02244, 0.10298] includes both zero and the true slope.
3. **Distributional differences.** The 75th minus 25th percentile training
   slope is 0.03401 (SE 0.03214). The normal 95% interval [−0.02898, 0.09699]
   spans zero. Both fits use the same row indices on each of 199 IID pairs
   draws, seed 10001. The covariance uses divisor 198. `draws.csv` contains
   all 1,194 coefficient draws. The modest replication count keeps the lab
   quick and leaves Monte Carlo uncertainty.
4. **Within-worker comparisons.** Demeaning absorbs the fixed skill and
   ability components. The panel fit uses 638 outcomes across 160 workers
   and two slopes. It has 476 residual degrees of freedom. The clustered
   covariance uses 160/159 × 637/636 and slope tests use 159 degrees of
   freedom. The common intercept is a normalization point. Read the final
   `estimates table` with the fit-specific samples and uncertainty in mind.

## Check the other outcomes

The offer is measured in hundreds of dollars. The following are **average
derivatives** with respect to the offer, evaluated on each fit's sample.
Both fits adjust for skill and use model-based normal inference with
delta-method standard errors for their derivatives.

- **Promotion.** The logit estimate is 0.06238 probability units per $100
  (SE 0.06486). The eight-group Hosmer–Lemeshow check gives χ²(6) = 6.993,
  p = 0.321.
- **Client visits.** Poisson regression with log days as an offset gives
  1.13000 additional expected visits per $100 (SE 0.25361), holding each
  worker's days fixed. The one-sided NB2 overdispersion score gives
  z = 0.511, p = 0.305. The exported pointwise 95% limits quantify
  uncertainty about the expected count. Individual counts can lie outside
  them even when the model is correct.

## Trace missing values

`entry_predictions.csv` keeps all 160 workers in order. Each first-year
model uses 158, with different exclusions. Use the worker IDs to see how
the variables needed for fitting and prediction differ.

| Worker | First-year omission | What to look for |
| --- | --- | --- |
| 7 | Pay | Excluded from the pay fits, still has fitted values |
| 43 | Skill | Excluded from all first-year fits, seven blank predictions |
| 57 | Promotion | Excluded from logit, still has a predicted probability |
| 72 | Days | Excluded from Poisson, blank mean and both limits |

`panel_predictions.csv` keeps all 640 keys. Pay is also missing for worker
98 in year 3. Both missing outcomes leave blank residuals. Both workers
have other observed years, so `predict conditional, xbu` can use their
estimated effects at the missing outcomes.

## Reproduce the checks

The [offline integration test](../../tests/graduate_workflow.rs) checks 207
[saved controls](controls.csv), sample membership, reports, output sizes,
byte-identical text-mode and JSON-mode exports, and both failure cases.

```sh
cargo nextest run --locked -p tabdat-explore-rs --test graduate_workflow --no-tests fail
```

For an independent audit, run the first block above, then the following
from the same shell. Development tools used here were Python 3.15.3 (standard
library), R 4.6.2, sandwich 3.1.1 and quantreg 6.1.

```sh
audit=$(mktemp -d)
(
  cd "$audit"
  Rscript "$lab/generate.R"
  cmp workers.csv "$lab/workers.csv"
  "$bin" --json -f "$lab/analysis.td" >results.jsonl
  for file in profiles.csv draws.csv entry_predictions.csv panel_predictions.csv training.svg
  do
    cmp "$file" "$work/$file"
  done
  python3 "$lab/verify.py" .
)
```

[Generation](generate.R) uses seed 193706 and writes continuous inputs to
eight decimal places. The SHA-256 of `workers.csv` is
`157e924602e763de6bb9d6a8b23ff3d5837adf9fc817d5ed62d52f1cbf6b6017`.
[Verification](verify.py) replays the documented Xoshiro256++ draw stream
with the [bootstrap checker](../mma07p4boot/verify_bootstrap.py).
[Independent R calculations](reference.R) combine `lm`, `glm`, `rq`,
structural IV moments, numerical Anderson–Rubin inversion, finite-difference
marginal-effect gradients and within-worker cluster scores.

The replay checks 55 results, 4,160 numbers, 12 missing cells and 82 SVG
points. The largest absolute error divided by max(1, |reference|) was
1.74 × 10⁻¹¹. The 10⁻⁹ bound accommodates numerical differentiation and
different solvers. Rendered positions must match within 10⁻⁸ SVG units.
Keys, order and missingness must agree exactly.

## Continue with observed data

Compare the synthetic exercise with the worked studies of
[schooling and instruments](../mma04p4ivweak/ar_subset.md),
[household quantiles](../mma04p2qreg/README.md),
[binary choice](../mma14p1binary/README.md),
[health care counts](../mma20p1count/mean_intervals.md) and
[clustered panel reports](../mma21p1panel/clustered_reports.md).
