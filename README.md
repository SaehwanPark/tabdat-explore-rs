# TabDat Explore Rust

A Rust-native, terminal-first statistical and exploratory data analysis (EDA)
application with Stata-inspired commands. The aim is a **small, responsive,
trustworthy workflow for graduate-level econometrics**, not exhaustive Python or
Stata compatibility. The long-term analytical target includes the empirical
analyses in Cameron and Trivedi, *Microeconometrics: Methods and Applications*
(2005); the capability map tracks progress toward that target.

## Try a complete analysis

[Does training raise hourly pay?](examples/graduate/README.md) uses a small
included panel to compare OLS, IV, quantiles and worker fixed effects, then
examines promotions and visit counts. Run from the repository root.

```sh
cargo build --locked --release -p tabdat-explore-rs
lab="$PWD/examples/graduate"
bin="$PWD/target/release/tabdat-explore-rs"
work=$(mktemp -d)
(cd "$work" && cp "$lab/workers.csv" . && "$bin" --text -f "$lab/analysis.td")
printf 'Results in %s\n' "$work"
```

The [guide](examples/graduate/README.md) explains sample differences, the
seeded bootstrap and the chart. It includes independent numerical checks.

## What works today

- Persistent interactive sessions, readable batch output and sequential scripts.
- Local eager CSV, Parquet and fixed-width Stata loading into DuckDB, inspection, summaries,
  frequency tables and bounded data transformations. [Save labelled Stata data](docs/reference/command-results.md#saving-stata-files)
  with `save survey.dta` and inspect the restored labels with `label list`.
  Use `save survey.parquet` for native types or `export survey.csv` for text.
  [Prepare a log price
  ratio](examples/mma14p1binary/README.md#individual-binary-fit-and-ame-recipes)
  with `generate`. Use `ln` for a natural log and `log` for base ten.
  [Compare observed and
  predicted spending](examples/mma16p3selection/twopart.md) with
  `correlate` (also `corr`) or sample covariance on a common sample.
- Linear, IV, panel, binary and count regression with model-specific inference
  and prediction, including [two-way factor interactions](examples/factor-interactions/README.md),
  [balanced AR(1) Gaussian GEE](examples/mma21p1panel/native_ar1_gee.md)
  and a [pooled unstructured sensitivity check](examples/mma21p1panel/pooled_pivot.md).
  [Check which years contribute to a GEE fit across resamples](examples/mma21p1panel/pooled_gls.md)
  with `bootstrap ..., model(gaussian_pooled_pivot_gee) diagnose`.
  [Compare four panel working structures](examples/mma21p1panel/gee_p4.md)
  with an optional group-adjusted sandwich and
  [inspect paired GEE bootstrap refits](examples/mma21p1panel/gee_bootstrap_matrices.md).
  [Choose a GEE covariance for tests and mean intervals](examples/mma21p1panel/gee_intervals.md)
  on hours and patent counts with `xtgee`, `lincom`, `test` and `predict`.
  [Build the six-model hours table](examples/mma21p1panel/compact.md)
  from stored coefficients with `estimates table ..., into(terms)`.
  [Compare unit-clustered FE, RE GLS and Gaussian RE ML](examples/mma21p1panel/clustered_reports.md)
  with named reports and predictions of log hours.
  [Declare a panel and compare within and between slopes](examples/mma21p1panel/declared.md)
  with `panel`, `xtdata` and `xtreg` on the 5,320 original person-years.
  [Match exact lags, leads and changes](examples/mma21p1panel/calendar.md)
  for annual wage regressions and five years of patent history.
  [Fit a fixed-effects logit for disability status](examples/mma21p1panel/panel_logit.md)
  and verify the conditional probability sum for each person.
  [Between regression](examples/mma21p1panel/native_between.md) gives
  each retained unit equal weight with classical or HC1 inference.
  [Predict panel unit effects](examples/mma21p1panel/random_effects_residual_correlations.md#predict-after-fitting)
  and distinguish population residuals from idiosyncratic errors.
  [Compare eleven hours and wages estimates](examples/mma21p1panel/comparisons.md)
  across levels, person means and annual differences with
  [six paired bootstrap matrices](examples/mma21p1panel/bootstrap_matrices.md).
  The [manual panel comparison](examples/mma21p1panel/manual_comparisons.md)
  includes both RE transformations, person-clustered wage tests and
  [four fixed-design bootstrap matrices](examples/mma21p1panel/manual_bootstrap_matrices.md).
- [Estimate difference in differences](examples/mma25p1treatment/did.md)
  with unit and period effects, display all four group means and compare
  row and unit-clustered uncertainty. [Adjust changes for baseline differences](examples/mma25p1treatment/drdid.md)
  and inspect how much weight the comparison rests on.
- [NSW experimental benchmark](examples/mma25p3extra/README.md) with group means,
  classical and HC1 uncertainty and original file positions. [Cross-fit two Lasso regressions](examples/mma25p3extra/dml.md)
  and compare the result across seeds and penalties. [CPS controls](examples/mma25p3extra/cps.md)
  provide a separate observational comparison.
- [Trace the NSW unemployment correction](examples/mma25p1treatment/earnings.md)
  through group means, overlap membership and four earnings graphs.
  [Reconstruct the $995 training estimate](examples/mma25p1treatment/training.md)
  and compare the revised analysis with and without adjustment.
- [Propensity score diagnostics](examples/mma25p2matching/README.md) with
  treatment-group counts, adaptive blocks, testable covariate differences
  and explicit overlap gaps. [Compare matched outcomes](examples/mma25p2matching/matching.md)
  using nearest neighbors, a radius, Gaussian weights or score strata.
  [Reconstruct the five study estimates](examples/mma25p2matching/study.md)
  and see who uses a nearest control when a radius is empty.
  [Resample complete rows](examples/mma25p2matching/bootstrap.md) to inspect
  how the comparisons vary with new samples.
- [Named OLS, WLS, diagonal GLS and 2SLS comparisons](examples/mma04linear/README.md)
  with fit-time samples, uncertainty and prediction exports.
  [Compare named 2SLS and two-step GMM reports](examples/mma04linear/gmm.md)
  and examine price elasticity, Hansen J and uncertainty by state.
  [Compare five labor supply estimates](examples/mma22p1panel/hours.md)
  and use `estat gmmcompare` to examine both GMM weight conventions.
  [Compare 2SLS and linear control functions](examples/mma04linear/control_function.md)
  and see how first-stage estimation affects standard errors.
  [Compare returns to schooling](examples/mma04p4ivweak/table_4_5.md)
  and inspect the three first stages and structural sums of squares.
  [Check instrument relevance](examples/mma04p4ivweak/first_stage.md)
  with `estat firststage` and see why a joint statistic may be unavailable.
  [Test selected schooling and experience coefficients](examples/mma04p4ivweak/ar_subset.md)
  and compare two weak-instrument confidence sets for schooling.
- [Household spending by conditional quantile](examples/mma04p2qreg/original_dta.md)
  with two SVG figures and paired bootstrap draws for comparing slopes.
  [Compare IID, robust and commune-level uncertainty](examples/mma04p2qreg/sandwich.md)
  across seven conditional quantiles. [Compare household profiles](examples/mma04p2qreg/inference.md)
  and test joint restrictions at the median and quartiles.
  [Compare slopes across quantiles](examples/mma04p2qreg/joint.md)
  and estimate the interquartile spread with `sqreg`.
  [Plot simultaneous bands](examples/mma04p2qreg/bands.md) for one
  slope and compare household with commune resampling.
- [How precise is the fitted wage at each grade?](examples/mma09p1np/linear.md)
  Compare classical, HC1 and clustered standard errors, plot pointwise
  confidence limits and test whether schooling slopes differ across groups.
- [How much can ties change a smoothed curve?](examples/lowess-ties/README.md)
  Use `lowess wage educ, gen(fit) tiebounds(lo hi)` to find the pointwise
  range across tie orders. Compare three spans on 177 wage observations.
- [Does a straight line fit the wage data?](examples/mma09p1np/spline.md)
  Build a restricted cubic spline, test curvature jointly and reuse the fit
  on a finer grid of schooling values.
- [How does the local wage slope vary?](examples/mma09p1np/local.md)
  Estimate a local line, its slope and HC1 uncertainty at each grade. Plot
  local means and inspect how many observations support each estimate.
- [Declare survival times once per table](examples/mma17p2kmextra/declared.md).
  Check intervals and events with `stset`, then fit Cox or parametric
  hazards with the saved roles. Compare all-event and censored samples.
- [Why do median exit and median survival differ?](examples/mma17p2kmextra/summary.md)
  Count subjects and gaps with `stdescribe` and estimate incidence rates
  and survival quartiles with `stsum, by(ui)`.
- [List and export survival curves](examples/mma17p2kmextra/sts.md).
  Use `sts list` to see the risk sets and `sts gen` for Kaplan–Meier
  estimates, hazard jumps and pointwise uncertainty by group.
  [Count censors between failures](examples/mma17p2kmextra/intervals.md)
  to reconstruct each risk set.
- [Draw survival and cumulative hazard curves](examples/mma17p4duration/graphs.md).
  Compare groups in the terminal or save the curves, pointwise limits
  and numbers at risk as an SVG with `sts graph`.
- [Test whether survivor functions differ](examples/mma17p4duration/tests.md).
  Run a log-rank test by insurance status with `sts test ui`. Add
  `strata(female)` to compare groups within strata.
- [Compare re-employment curves by UI status](examples/mma17p4duration/tables.md).
  Reproduce Tables 17.6 and 17.7 on 3,343 spells with tied exits and censoring.
- [Compare survival curves on 566 strikes](examples/mma17p1km/baseline.md).
  Check the Cox baseline against direct failure counts, export both survivor
  estimates and graph the Nelson–Aalen cumulative hazard with pointwise limits.
- [Model discrete re-employment times](examples/mma17p4duration/exactp.md).
  Choose `stcox ..., exactp` to compare failure odds given the number of
  exits in each interval. Use `estat phtest` to check for changing slopes.
- [Check sensitivity to tied exit times](examples/mma17p4duration/efron.md).
  Choose `stcox ..., efron` for fractional risk sets at tied failures.
- [Fit separate UI baselines with `stcox ..., strata(ui)`](examples/mma17p4duration/strata.md).
  Compare rate changes within each group and check which time patterns remain.
- [Check proportional hazards with `estat phtest`](examples/mma17p4duration/ph.md).
  Test all slopes together or add `detail` to inspect each time interaction.
- [Compare UI receipt at fixed replacement and disregard rates](examples/mma17p4duration/ui_contrasts.md).
  Use `lincom ui + 0.5 * rr_ui + 0.1 * dr_ui, hr` after fitting the
  interactions and `test rr_ui dr_ui` for their joint Wald test.
- [Compare re-employment hazard ratios](examples/mma17p4duration/hazard_ratios.md)
  with `streg` and `stcox`. Add `hr` for ratios, standard errors and
  positive confidence limits.
- [Fit the exponential re-employment model](examples/mma17p4duration/native_exponential.md)
  with `streg`, compare two UI scenarios and export current-row hazard and
  net survival predictions.
- [Compare four models of unemployment duration](examples/mma18p1heterogeneity/duration_models.md).
  Use `streg ..., dist(exponential) frailty(invgauss)` for independent
  inverse-Gaussian mixing. Compare conditional hazard ratios and population
  survival on the same 3,343 spells.
- [Compare the three re-employment outcomes](examples/mma19p1comprisks/exponential_risks.md).
  Fit ordinary and mixed exponential hazards for each exit. Combine the
  three net survivors to estimate the probability of remaining jobless.
- [Follow changing covariates over 172 risk intervals](examples/heart-cox/README.md).
  Use `stcox` with `enter(start)` and `cluster(id)`, check patient histories
  and export conditional survival and martingale residuals.
- [Charter versus pier fishing](examples/mma14p1binary/bayes.md)
  compares ordinary and Bayesian logit on the Chapter 14 sample. Draw
  the probability curve, check its pointwise credible limits and simulate
  binary choices at each observed relative price.
- [Gaussian posterior simulation](examples/mma13p2bayesgibbs/separate.md)
  fits each Chapter 13 equation with `bayes: regress`, checks mixing
  with `estat bayes` and predicts individual responses. Compare the
  resulting slope uncertainty with joint SUR estimation. Use
  [`bayesplot`](examples/mma13p2bayesgibbs/diagnostics.md) to inspect
  trace, density and autocorrelation panels from retained prefix fits.
  [Estimate both equations together](examples/mma13p2bayesgibbs/joint/README.md)
  with `bayes: sureg`, assess a slope difference over joint draws and
  simulate two correlated responses.
  [Compare 12 paired SUR settings](examples/mma13p2bayesgibbs/sensitivity.md)
  by sample size, prior variance and chain length.
- [Fit related equations together](examples/mma13p2bayesgibbs/sureg/README.md)
  with `sureg`. Test residual independence, compare slopes across equations
  and predict each mean and its confidence limits on current observations.
  [Iterate the system](examples/mma13p2bayesgibbs/sureg/iterated.md)
  with `isure` to see how changes in the error covariance affect a contrast.
- [Fit simultaneous equations on the Klein data](examples/klein-reg3/README.md)
  with `reg3`. Inspect the first stages, compare consumption and investment
  slopes, and check how the difference changes under `ireg3`.
- [Compare structural and conditional probabilities](examples/mma04linear/iv_probit.md)
  for the same binary event. `ivprobit` fits one continuous endogenous
  regressor with a single excluded instrument and joint inference.
- [Estimate survey means and population totals](examples/nhanes-survey/README.md)
  with probability weights, strata and primary sampling units. Keep the
  design intact when estimating a subpopulation mean and its uncertainty.
  [Fit a survey regression](examples/nhanes-survey/regression.md) with
  `svy: regress`, test a quadratic profile and predict means using the
  original design covariance. [Fit survey logit and probit](examples/nhanes-survey/binary.md),
  interpret odds ratios and calculate pointwise intervals for predicted
  probabilities over the full sample and a domain.
  [Estimate conditional mean counts](examples/nhanes-survey/poisson.md)
  with `svy: poisson` and use `predict fitted, mu interval` to report
  pointwise uncertainty in those means.
- [Model the share of people visiting a pharmacy](examples/mma24p2poiscluster/fractional.md)
  with `fracreg logit` or `fracreg probit`. Keep shares of zero and one,
  allow dependence within communes and compare predicted shares at two
  insurance codes using the same cells.
- [Explore attenuation in a power model](examples/mma26p1melogit/power.md)
  using both published variance-ratio grids and paired simulation errors.
- [Correct a noisy predictor in a binary model](examples/mma26p1melogit/correction.md)
  and compare probability curves at equal noise and signal variance.
  The correction assumes a uniform latent variable and a known Gaussian
  error variance.
- [Shrinkage and measurement units in the RAND spending equation](examples/mma16p3selection/bayes.md)
  compares empirical Bayes ridge posteriors and predictions with age
  measured in years and decades. [Fixed penalties on the same rows](examples/mma16p3selection/regularized.md)
  show how the age unit changes Lasso selection, Ridge and elastic-net
  predictions, and the subsequent OLS refit. [Choose penalties on five
  sites and test at a sixth](examples/mma16p3selection/cv.md) with saved
  fold errors and a training-mean benchmark.
- [Compare Halton and pseudorandom normal draws](examples/mma12p3draws/halton.md)
  in four plots and count gaps in equal-probability cells.
- [Recreate the complete simulated predictors](examples/mma27p1milinear/replay.md)
  before masking and compare OLS and logit estimates across four designs.
  [Vary the spacing between imputations](examples/mma27p1milinear/spacing.md)
  to see how much the coefficients and their standard errors change.
- [Compare imputation counts](examples/mma27p1milinear/efficiency.md) for
  nine scenarios and inspect the estimated fraction of missing information
  in a [pooled regression](examples/mma27p1milinear/rubin_pooling.md).
- [Check the RAND doctor visit sample](examples/mma20p1count/visits.md)
  against the authors' corrections and compare inclusive and strict tail counts.
- [Expected doctor visits and 95% confidence limits](examples/mma20p1count/mean_intervals.md)
  compares `poisson` and `nbreg` using 5,908 person clusters. Use
  `predict fitted, mu interval` for the conditional mean or `predict future, n interval`
  for discrete future counts.
- [Any doctor visit and the number of visits](examples/mma20p1count/hurdle.md)
  separates participation from the size of positive counts using hurdle
  Poisson and NB2 with person-level inference.
- [Zero-inflated doctor visits](examples/mma20p1count/zero_inflated.md)
  compares structural and observed zeros, grouped uncertainty and fitted
  probabilities under Poisson and negative binomial mixtures.
- [Panel Poisson comparisons](examples/mma23p1pannonlin/mixed_poisson.md)
  for conditional fixed effects, gamma and normal random effects, and GEE.
  [Compare log-link GEE fits](examples/mma23p1pannonlin/gee_comparison.md)
  with the same predictors under Gaussian and Poisson working models.
  [Rebuild the labelled patent archive](examples/mma23p1pannonlin/patent_archive.md)
  in source order and verify the five lags after reopening it.
  [Table 23.1](examples/mma23p1pannonlin/patent_table.md) compares five
  elasticities and three SE conventions using 2,500 whole-firm refits.
  [R&D and patent counts over six years](examples/mma23p1pannonlin/distributed_lags.md)
  distinguishes a sum of elasticities from a joint test of the lag coefficients.
  [Whole-firm bootstrap tables](examples/mma23p1pannonlin/bootstrap_matrices.md)
  report uncertainty for four patent models. [Whole-commune resampling](examples/mma24p2poiscluster/individual_bootstrap_ratios.md)
  compares three Poisson models for pharmacy visits. [Household expenditure](examples/mma24p1olscluster/household_bootstrap_ratios.md)
  uses pooled OLS, within estimation and feasible GLS. [Compare seven fits](examples/mma24p1olscluster/household_comparisons.md)
  with separate within R² and Gaussian ML standard deviations.
  [Reopen both Vietnam source files](examples/mma24p1olscluster/native_sources.md)
  and compare clustered fits, numeric codes and labelled text exports.
  [Compare household profiles](examples/mma24p1olscluster/profiles.md)
  using pointwise intervals and joint tests across eight panel fits.
- [Nonlinear least squares and Gaussian likelihood](examples/mma05p2nls/gaussian.md)
  with explicit mean formulas, joint scale inference and saved comparisons.
- [Four censored-outcome and selection comparisons](examples/mma16p1tobit/comparisons.md)
  with saved Tobit and corrected Heckman two-step reports.
  [RAND expenditure](examples/mma16p3selection/reports.md) adds joint
  selection with analytic observed information, an independence test
  and optional AIC and BIC. [Original-scale means](examples/mma16p3selection/levels.md)
  compare Gaussian expectations with the author program's dollar calculations.
  [Inspect collinearity](examples/mma16p3selection/diagnostics.md) using
  `condition` on current columns or `estat condition` on a fitted design.
  [Check the second-stage residuals](examples/mma16p3selection/residuals.md)
  with `hettest` for constant variance and `sktest` for normality.
- [Censored median regression](examples/mma16p1tobit/clad.md) with a
  Gaussian benchmark, two boundary rules, bootstrap intervals and a check
  for lower-loss solutions.
- [Compare a $100 price change with a local slope](examples/mma15p1mnl/substitution.md)
  for each of four fishing options and trace the substitution to the other three.
- [Fishing-mode frequency charts](examples/mma15p1mnl/bar.md) show
  why an income-only multinomial logit predicts just two of four
  observed categories as most likely. `bar` shows counts and shares.
  [Compare predicted probabilities and uncertainty](examples/mma15p1mnl/probability_limits.md)
  across the income, price and catch, and combined models. `mlogit` and
  `clogit` support pointwise probability intervals and standard errors.
- [Standalone line graphs](examples/mma-curves/README.md) with up to four series,
  [censored and truncated mean overlays](examples/mma16p1tobit/figure.md),
  and [discrete or continuous histograms with
  optional kernel densities](examples/mma24p2poiscluster/individual_histogram.md) in SVG.
- Versioned JSON results for the supported command subset.

**Work in progress:** command discovery and parsing include forms that do not
execute. Remote or lazy loading and an MCP server are not
installed. Consult [SPEC.md](SPEC.md) for current capabilities and limits.

## Build and try

Use [rustup](https://rustup.rs/) with the pinned `rust-toolchain.toml`:

```sh
cargo build --locked
./target/debug/tabdat-explore-rs --help
./target/debug/tabdat-explore-rs
```

Save this small example as `data.csv` in your working directory:

```csv
x,y
1,2
2,5
3,5
4,9
```

Then, in the interactive session:

```text
use data.csv
describe
summarize
regress y x
predict fitted
head 4
exit
```

Use `help` or `?` for workflow guidance and `help regress` for a command topic.
Quote paths containing spaces: `use "data files/survey.csv"`. Supported variable
lists accept backtick-quoted names. Capable terminals provide Tab completion,
editing and session-local history; Ctrl-C cancels pending input, not an executing
command. Errors normally return to the interactive prompt; use batch/script
modes when command failures must determine the process exit code.

### Multiline queries

Enter `sql """` in a session and close the query with another `"""`.
Put an optional `into name` on the closing line. After `use data.csv`
from the example above, try

```text
sql """
SELECT x, y
FROM active
WHERE y IS NOT NULL
ORDER BY x, y
""" into complete
count
```

The editor shows `...>` while waiting and records the complete command as
one history entry. Ctrl-C discards pending input. Piped lines use the same
SQL grouping without prompts. An unfinished query at end of input produces
one error. Use `run` or `-f` for script directives and source locations.

## Batch, scripts and JSON

```sh
# Human-readable results; repeat -c to share one session.
./target/debug/tabdat-explore-rs --text -c "use data.csv" -c "summarize y"

# Run a script containing one command per line.
./target/debug/tabdat-explore-rs --text -f analysis.td

# Machine-readable, versioned line-delimited results for supported commands.
./target/debug/tabdat-explore-rs --json -c "use data.csv" -c "count"
```

Batch/script success is quiet unless `--text` or `--json` is selected. Text is a
human display, not a machine contract. Scripts and file writes are sequential,
not transactions: later failures do not undo completed effects.

## Documentation

| Need | Start here |
| --- | --- |
| Supported features and guarantees | [Capability map](SPEC.md) |
| CLI modes, paths, scripts, editing and recovery | [User guide](docs/guides/cli-and-editor.md) |
| Samples, missingness, state and structured fields | [Command and JSON contracts](docs/reference/command-results.md) |
| Current priorities | [Outcome roadmap](docs/TABDAT_RUST_PORT_ROADMAP.md) |
| Look up the status and evidence for a numbered MMA illustration | [43 figures and 102 tables](docs/reference/mma-illustrations.md) |
| Find a textbook program, dataset or related example | [MMA companion programs](docs/reference/mma-program-inventory.md) |
| Graduate-method gaps and textbook replication status | [Coverage ledger](docs/reference/microeconometrics-coverage.md) |
| Build checks and contribution workflow | [Contributing](CONTRIBUTING.md) |
| Module ownership and design boundaries | [Architecture](ARCHITECTURE.md) |
| All guides, evidence and historical material | [Documentation index](docs/README.md) |

## Repository layout

- `src/`, `crates/` — binary entry point and production Rust workspace.
- `tests/` — integration contracts and small reference fixtures.
- `examples/`, `tools/` — development measurements, reference capture and PTY checks.
- `fuzz/` — isolated parser-fuzz workspace.
- `spikes/` — isolated native feasibility prototypes, not production integrations.
- `_workspace/` — historical task evidence, not the current development checklist.

Core runtime needs no Python or R; some development reference/PTY tools use Python.
Local performance observations are documented in the
[measurement guide](docs/performance/core-workflow.md), not platform guarantees.
GitHub Actions are disabled; contributors run relevant checks locally. Native
packaging, redistribution and platform support require separate evidence.
