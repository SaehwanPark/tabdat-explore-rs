# A binary outcome with a continuous endogenous predictor

Threshold the saved outcome in Cameron and Trivedi (2005), §4.8.8,
pp. 102–103. The [companion program](https://cameron.econ.ucdavis.edu/mmabook/mma04p3iv.do)
generates `z` independently, `x = z + v` and `y = 0.5x + u`. Both
disturbances have unit variance and correlation 0.8. Follow the generating
equations for the variable roles. Several source comments reverse the names
of the instrument and regressor.

The [native exercise](iv_probit.td) uses `event = 1[y > 0]`. Under the
generating law the structural probit slope is 0.5. This is a method
extension of the saved simulation. [Table 4.4](README.md#table-44)
compares linear estimates of the original continuous outcome.

## Run in a new directory

Download `mma04p3iv.asc` from the [authors' program index](https://cameron.econ.ucdavis.edu/mmabook/mmaprograms.html).
Build with `cargo build --release --locked` in the checkout. Set `repo`
and `source_dir` to absolute paths, then use the following commands from
a fresh directory.

```sh
ex="$repo/examples/mma04linear"
python3 "$ex/prepare.py" "$source_dir" iv
"$repo/target/release/tabdat-explore-rs" --json -f "$ex/iv_probit.td" > iv_probit.jsonl
Rscript "$ex/iv_probit_reference.R" "$source_dir"
python3 "$ex/check_iv_probit.py"
```

The [preparer](prepare.py) verifies SHA-256
`e857d8c38575fa405b385ba648158f76482e6d5b0d1dc226045e649658b7cb59`.
It keeps all 10,000 rows in source order. The executable needs only the
CSV. The last two commands use base R and Python 3.10+ for independent
checks. Use a fresh directory for `--text` output as well. The two CSV
files and SVG produced by the script require new paths.

## Compare the estimates

There are 7,437 positive outcomes. The ordinary probit slope is 1.097985.
The endogenous regressor is correlated with the structural error, so the
ordinary probit does not recover the structural slope.

```text
ivprobit event, endog(x) iv(z) robust
estat firststage
estat endogenous
predict structural, pr interval
predict conditional, prcond interval
```

| Joint ML inference | Structural x slope | SE | 95% interval | Excluded slope χ²(1) | Exogeneity χ²(1) |
| --- | ---: | ---: | --- | ---: | ---: |
| Inverse observed information | 0.525162 | 0.021871 | [0.482296, 0.568027] | 10398.506 | 1874.399 |
| Row score sandwich | 0.525162 | 0.022023 | [0.481997, 0.568327] | 10041.367 | 1856.401 |

The fitted first-stage slope is 1.012360, R² is 0.509768 and the
Gaussian residual scale is 1.005745. The estimated correlation is
0.796336. The first statistic tests a zero excluded-instrument coefficient.
The second tests `atanh(rho) = 0`. The simulation specifies why z is
excluded and exogenous. A large first-stage test alone cannot establish
those facts. With weak identification, ordinary Wald inference can be
misleading. No repeated-sample coverage or bias claim follows from this run.

## Which probability?

The [joint fit contract](../../docs/reference/command-results.md#exactly-identified-iv-probit)
distinguishes two questions. Write `a` for the structural index,
`v = (x - predicted_x)/sigma` for the standardized first-stage residual
and `Phi` for the standard normal CDF.

- `pr` evaluates `Phi(a)` with x fixed, using the marginal structural error.
- `prcond` evaluates `Phi((a + rho*v)/sqrt(1-rho²))`. It conditions on
  the observed x and instrument and uses the information in the residual.

`iv_probit_predictions.csv` keeps both probabilities, their delta SEs,
normal index-based 95% limits, first-stage means and indices under each
covariance choice. The conditional probability averages 0.743989 and
its Brier score is 0.071663. The mean of the fixed-x probabilities over
the observed x values is 0.792919. Only the conditional probability
targets the observed event frequency at a given x and z.

The script then predicts on a grid covering −3 through 6 in increments
of 0.05. It writes `iv_probit_grid.csv` and `iv_probit.svg`. At x = 2,
the fitted structural probability is 0.845741. Conditional probabilities
at z = 1, 2 and 3 are 0.998633, 0.952626 and 0.635192. As z increases at
fixed x, the inferred first-stage disturbance falls. Positive error
correlation then lowers the conditional event probability. Some grid
combinations are rare under the simulated distribution.

## Independent verification

The [R replay](iv_probit_reference.R) reads the original ASCII rows.
[Direct structural optimization](../../crates/tabdat-stats/tests/fixtures/iv_probit/reference.R)
starts at zero correlation, optimizes the full likelihood by BFGS and
refines the gradient solution by numerical Newton steps. Centered
differences with Richardson extrapolation give the observed joint
information and probability-index derivatives. The conditional equation
is recovered by projecting its fitted index on the complete reduced
design. Its covariance is checked through an independently differenced
transformation. The ordinary probit has a separate optimization.

The [checker](check_iv_probit.py) requires 50,000 matching input fields,
10,002 ordinary probit values, 108 inference fields, 90 covariance cells,
18 likelihood, scale and diagnostic values, two covariance multipliers,
200,000 projection fields, 905 grid values and 1,448 SVG coordinates.
It compares small positive p-values on the log scale. Numerical
differentiation, original-unit scaling and the conditional solver's
1e−10 step criterion motivate tolerances times one plus the absolute
reference. These are 1e−10 for estimates, tests and log tails, 2e−12
for covariance, 2e−11 for predicted fields and 2e−10 for SVG geometry.
Maximum observed covariance and prediction differences were below
4.1e−14 and 2.4e−13 respectively.

[Additional fits](../../crates/tabdat-stats/tests/iv_probit.rs) use a
negative first-stage slope, 17 unequal groups, an included covariate and
both intercept conventions. [Session checks](../../crates/tabdat-runtime/tests/iv_probit_contract.rs)
cover an invalid exact decimal, missing group keys, missing columns and
failed refits. The solver requires a nondegenerate first stage, full-rank
conditional design and finite interior maximum. A failed fit clears
current inference and leaves the data and named estimates intact.
