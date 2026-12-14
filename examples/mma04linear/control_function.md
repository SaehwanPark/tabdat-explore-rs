# Residual inclusion and structural IV slopes

This extension uses the saved 10,000 rows from MMA §4.8.8, pp. 102–103.
[Table 4.4](README.md#table-44) remains the separate printed comparison.
The [additional script](control_function.td) fits the linear control function
with z alone, z³ alone and both instruments together. The last specification
also checks an overidentified structural equation. Each design includes an
intercept. There are no weights or clusters in this illustration.

## Reproduce

Obtain `mma04p3iv.asc` from the [authors' program index](https://cameron.econ.ucdavis.edu/mmabook/mmaprograms.html).
Start in the repository root. The preparer checks the source digest and
retains one-based row order. Use a fresh directory for each output mode.

```sh
cargo build --locked
source_dir=/absolute/path/to/author/files
root=$PWD
app="$root/target/debug/tabdat-explore-rs"
example="$root/examples/mma04linear"
cd "$(mktemp -d)"
python3 "$example/prepare.py" "$source_dir" iv
"$app" --json -f "$example/control_function.td" > cf.out
Rscript "$example/control_function_reference.R" "$source_dir"
python3 -B "$example/check_control_function.py"
```

Replace `--json` with `--text` for the human-readable report. The application
only needs the converted CSV. R and Python supply independent verification.
A missing x, y or z or an unexpected source row count stops the example
before fitting. In ordinary use the estimator selects complete finite
observations jointly across both equations. If requested, the cluster key
must be present on every such observation.

## Read the results

| Excluded | First-stage R² | x slope | System SE | Robust SE | Control coefficient | Control robust SE |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| z | 0.509768 | 0.510498 | 0.009771 | 0.009879 | 0.798916 | 0.011550 |
| z³ | 0.377703 | 0.508643 | 0.011369 | 0.011686 | 0.632350 | 0.013494 |
| z and z³ | 0.509776 | 0.510486 | 0.009771 | 0.009879 | 0.798955 | 0.011548 |

The structural slope agrees with 2SLS. The cubic term alone explains less of x,
and the robust slope SE increases. Adding it to z has little effect here.
Conditional on the included regressors, the estimated unexplained part of x
has a positive coefficient. `estat endogenous` tests a zero control coefficient
under valid instruments, strong identification and the linear specification.
Neither this test nor a high first-stage R² establishes instrument validity.
Use the corresponding 2SLS fit for first-stage F and applicable Anderson–Rubin
inference. The IV and control-function `estat firststage` reports differ.

`predict yhat` computes the **augmented** fitted value using the observed x
and the control recalculated from the current row. `predict e, residuals`
subtracts that fit from current y. Missing y alone leaves the fit available.
The reported final R² uses the augmented equation. With `noconstant` both
stages omit an intercept and each R² uses the uncentered sum of squares.

## Inference and limits

For included columns C, instruments Z including C, and observed x, set
v = x − Zπ, W = [C, x, v], e = y − Wδ. Write ρ for the last component of δ
and a for the last coordinate vector. The stacked row moments are zᵢvᵢ and
wᵢeᵢ. The negative derivative A of their sum is block lower triangular.
Its diagonal blocks are Z′Z and W′W. Its lower-left block is
a(e′Z) − ρW′Z. Dropping the first term can change the empirical Jacobian
when there is more than one excluded instrument.

Following the [stacked-moment approach in the Stata methods discussion](https://www.stata.com/manuals/rcfregress.pdf),
the joint covariance is A⁻¹ B A⁻ᵀ. TabDat uses the following conventions.

- The default assumes independent rows, constant system error covariance,
  orthogonal first-stage and augmented errors conditional on Z and constant
  augmented error variance given Z and x. B has diagonal blocks
  (v′v/N) Z′Z and (e′e/N) W′W. The sample v′e vanishes by construction.
- `robust` sums full row-score outer products and multiplies by N/(N−1).
- `cluster(id)` aggregates full scores by id before taking outer products
  and multiplies by G/(G−1). At least two groups are required. Reliability
  requires many independent clusters.

The reference distribution is asymptotic normal with two-sided tests and
95% intervals. For comparison, fitting `lm(y ~ x + vhat)` in R as though
vhat were observed gives 0.005840 for the conventional SE of the x slope
with z. The stacked system gives 0.009771. This change from the pinned Python
implementation at `16b45d9` is deliberate. TabDat also rejects rank failures
and numerically perfect equations, including a first stage with x equal to z.
A real predictor called `cf_residual` remains a predictor. The generated term
is positional, with a distinct report label on collision.

Only one endogenous variable, linear stages and the listed covariance
choices are supported. Nonlinear first stages, interactions with controls,
weights, weak-identification guarantees and exact Stata output parity are
outside this comparison.

## Independent checks

[Base R](control_function_reference.R) fits both stages with `lm.fit`,
recomputes the control inside each score evaluation and numerically
differentiates the full system at two step sizes. Coordinate-wise scores
are at most quadratic, so centered differences are exact in real arithmetic.
It also compares structural coefficients to direct 2SLS. The
[checker](check_control_function.py) verifies the original fields and z³,
all six fits including all 172 joint covariance cells, first-stage and
residual-inclusion tables, and 60,000 row predictions and residuals.
Across 376 statistics the largest absolute difference was below 6.64e−11,
on a z statistic. Prediction discrepancies were below 1.37e−13. The 1e−10
absolute limit allows for accumulation order and differencing. For two-sided
p-values use 1e−8 relative tolerance with exact underflow agreement.

To regenerate the separate synthetic reference, run the R script with
`--fixture` in an empty directory and compare with the
[checked-in fixture](../../crates/tabdat-stats/tests/fixtures/control_function).
It uses 120 rows and 24 groups with interleaved observations, a covariate
and two instruments. The [kernel tests](../../crates/tabdat-stats/tests/control_function.rs)
cover all three covariance choices, with and without intercepts, unit changes,
bad samples and rank failures. [Runtime tests](../../crates/tabdat-runtime/tests/cfregress_contract.rs)
check exact decimal keys, missing rows, names, predictors changed after
estimation, saved models and failure state.
