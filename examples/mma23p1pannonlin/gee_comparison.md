# Two log-link models for patent counts

[Run the comparison](gee_comparison.td) for P-GEE, P-GEE-ROB, P-NLS,
P-NLS-ROB and P-REPORT-GEE in [MMA §23.3](https://cameron.econ.ucdavis.edu/mmabook/mma23p1pannonlin.do),
lines 263–276 and 325–326. All 346 firms enter in 1975–79, including 22
with no patents. The common design has an intercept and LOGR, log R&D.
Both models use exp(a + b LOGR) for expected PAT. They weight deviations
from this curve differently. Each is fit once and stored under two names.

| Column | Working model | Selected covariance | LOGR | SE | z |
| --- | --- | --- | ---: | ---: | ---: |
| poisgee | [Poisson exchangeable](native_poisson_gee.md) | Working | 0.559530 | 0.004380 | 127.74 |
| poisgeepan | Same fit | Firm sandwich | 0.559530 | 0.032644 | 17.14 |
| nls | Gaussian independent | Working | 0.508467 | 0.010564 | 48.13 |
| nlspan | Same fit | Firm sandwich | 0.508467 | 0.055046 | 9.24 |

The slope is an elasticity of the fitted population mean. A 1% higher R&D
level is associated with about 0.56% or 0.51% higher fitted patent counts.
Firm clustering raises both SEs substantially. The two curves differ on
average by 10.0644 patents in absolute value. In-sample prediction RMSE is
47.2439 for Poisson and 45.3952 for Gaussian. Least squares minimizes that
sample loss. These descriptive diagnostics cannot establish out-of-sample
performance or a causal effect.

## Use

From the repository root, set `$src` to the directory containing the
[original source file and companion log](inventory.md). Use an empty directory
for each run. Preparation requires the original data. Fitting requires only
the prepared CSV and the Rust binary.

```sh
cargo build --locked --bin tabdat-explore-rs
repo=$PWD
p="$repo/examples/mma23p1pannonlin"
bin="$repo/target/debug/tabdat-explore-rs"
work=$(mktemp -d)
sh "$p/prepare.sh" "$src/patr7079.asc" "$work/patents.csv"
(cd "$work" && "$bin" --json -f "$p/gee_comparison.td" > result.json)
```

Use `--text` in a separate directory for the readable table.
The [Poisson script](native_poisson_gee.td) checks identifiers, unique
years, five observations per firm and count/predictor domains. The comparison
preserves its `native_poisson_gee_predictions.csv` and adds
`gee_comparison_predictions.csv` with Gaussian mean, index and residual
columns on the same ordered rows. Existing files are protected. If the
second export fails, the first file survives and the final table is withheld.

The new fit and selectors can be used independently.

```text
xtgee pat logr, family(gaussian) link(log) corr(independent) id(id)
estimates store nls, covariance(working)
estimates store nlspan, covariance(sandwich)
predict mu, mean
predict logmu, xb
predict residual, residuals
estimates table nls nlspan
```

A bare `predict` reports the log mean. Predictions use current X, with
current PAT also needed for residuals. Missing predictors yield NULL. Group
IDs are required only to fit. Stored reports keep the original positions and
group labels even after the current data change.

## How uncertainty is computed

For Gaussian GEE, write J for the Jacobian with rows `(mu, mu*LOGR)`,
B for `(J'J)^(-1)`, and s_g for the sum of J times the residual in firm g.
The working covariance is `(RSS/N) B` with scale 2060.724142. The sandwich
is `G/(G-1) B sum_g(s_g s_g') B` with G = 346. The Poisson working variance
uses fixed scale 1 and the fitted exchangeable correlation. Its group-score
sandwich uses the same G/(G−1) correction with its own scores and bread.
Both use normal z, 95% intervals and slope Wald chi-square tests. The table
has no GEE likelihood, R², residual df or fitted-model residual scale row.
The working scales appear explicitly. Observations must be independent
across groups for the sandwich. Working inference also relies on the
respective variance and correlation assumptions.

The Gaussian mean solves the same equations as the existing
[exponential NLS composition](exponential_nls.md). Ordinary `nl` uses
RSS/(N−K) and approximate Student t. Its SQL auxiliary comparison uses the
two GEE covariances. `nl ..., gaussian` instead estimates joint Gaussian
working likelihood with an additional scale parameter. No switch between
these inference conventions is implicit.

The [command contract](../../crates/tabdat-reporting/src/help/topics/xtgee.md)
allows unequal group sizes and singletons, a finite signed response with
at least one positive observation, 1–31 numeric slopes and the NLS work
bounds. The local optimizer starts all slopes at zero and uses the log of
the average positive part of PAT as the intercept. It checks full rank,
positive observed curvature and both score and relative full-step convergence.
The source takes 27 updates. Failed fits preserve the previous Gaussian
GEE session state and stored reports.

## Independent checks

The following R 4.6.2 and Python checks are for development only. The
Poisson reference needs R `gee` 4.13-30. It solves the legacy balanced
moment equations and independently reconstructs group scores. The Gaussian
reference uses a one-dimensional profile root and an independent R `nls` fit.

```sh
mkdir "$work/ref"
Rscript "$p/exchangeable_gee_reference.R" "$src/patr7079.asc" "$work/ref/gee"
Rscript "$p/exponential_nls_reference.R" "$src/patr7079.asc" "$work/ref/nls"
python3 -B "$repo/examples/check_gee_comparison.py" "$work" "$work/ref" \
  --source "$src/patr7079.asc" --log "$src/mma23p1pannonlin.txt"
Rscript "$p/exchangeable_gee_historical_audit.R" "$src/patr7079.asc" \
  "$work/nine.csv" "$work/sensitivity.csv"
```

The [auditor](../check_gee_comparison.py) checks 6,920 row/group assignments
across four named snapshots, 74 fit quantities (both full covariances,
coefficients, uncertainty, Wald tests, correlation and scale), 1,730 paired
predictions and three diagnostics. The independent one-slope Wald and
two-sided p targets use z² and the normal tail. The 60-row
[synthetic control](../../tests/fixtures/mma23_conditional_fe/source.asc)
uses the same commands without the two author-file flags to the checker.
Position, group and transfer checks are exact. Absolute tolerance 1e−9
allows for different optimizer stops, plus 1e−10 times magnitude for
predictions and 1e−9 times magnitude for squared Wald statistics. P-values
use relative tolerance 1e−8 for tail sensitivity. The [signed multivariate
control](../../crates/tabdat-stats/tests/fixtures/gaussian_log_gee/reference.R)
checks 35 selected rows across 13 unequal groups and both joint tests
against R, with a second-derivative Newton refinement and a 1e−10 scaled
tolerance. The [CLI checks](../../tests/mma_panel_poisson_reports.rs)
also exercise protected exports and both output formats.

### Historical precision

All 28 numerical entries and 28 empty cells in the four-column
[companion summary](https://cameron.econ.ucdavis.edu/mmabook/mma23p1pannonlin.txt)
agree at printed precision. Of 68 higher-precision fields, 61 agree to
half a printed unit. The seven remaining fields are kept explicitly.

- Poisson has two printed LOGR estimates of 0.5595302, working Wald
  16317.27, working upper endpoint 0.5681153 and sandwich endpoints
  0.4955499 and 0.6235104. The [sensitivity probe](exchangeable_gee_historical_audit.R)
  reproduces these six printed values with float32 LOGR and nine scoring
  updates, as suggested by source storage and iteration output. This
  supports a rounding and stopping explanation without identifying the
  original implementation. Production retains the converged float64 fit.
- The Gaussian working intercept lower endpoint is 2.4219975585. The log
  prints 2.421997. Using float32 LOGR gives 2.4219975509, still rounding
  to 2.421998. Additional updates from R's default Gaussian GLM fit move
  across the rounding boundary. The historical starting value and stopping
  details remain unresolved. These checks leave printed Table 23.1 and
  resampling questions separate.
