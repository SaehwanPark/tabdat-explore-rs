# Random-effects idiosyncratic residual correlations

[random_effects_residual_correlations.td](random_effects_residual_correlations.td)
implements the RE residual block of Cameron–Trivedi (2005) §21.3.4 pp713–715,
author [residual program](residual_inventory.md) lines85–87 and95–109, output
lines 344–362. It fits Swamy–Arora RE-GLS, predicts unit effects and
idiosyncratic residuals, then reports all 100 cross-person year-pair
correlations. These measures describe dependence across years. They do
not supply a serial-correlation test, covariance correction or causal inference.

## Predict after fitting

```text
xtreg lnhr lnwg, re id(id) time(year)
predict population_xb, xb
predict population_residual, residuals
predict fitted_theta, theta
predict fitted_unit, u
predict fitted_conditional, xbu
predict fitted_idiosyncratic, e
```

The same selectors work after one-way `mle` and `re vcmethod(equal_group_between)`,
including supported unit-cluster fits. After FE, `e` aliases `residuals`.
Only linear RE supplies `theta`.

| Request after linear RE | Value | Required current columns |
| --- | --- | --- |
| `xb` or default | Fitted intercept plus current X times slopes | X |
| `residuals` | y − xb, including the unit component | y, X |
| `theta` | Quasi-demeaning weight for the fitted unit count | ID |
| `u` | Predicted random intercept | ID |
| `xbu` | xb + u | ID, X |
| `e` | y − xbu | ID, X, y |

The ID name and logical type must match. Lookup uses retained keys even after
reordering, edits or loading different rows. Missing and unseen IDs yield
NULL for all four keyed selectors. Current time is unnecessary. A missing
required column, incompatible type or existing target fails atomically.
When the unit variance is zero, known units have zero `u` and `theta`.
The predictions depend on the fitted working covariance. Unit-cluster
inference changes coefficient uncertainty without changing these predictions.
The command supplies no intervals for individual effects.

## Sample, prediction and state

Original MOM.dat contains532 people x10 years1979–1988, N5320. Supported inputs
have3..532 complete ten-year people, unique exact integer source_row/id/year in
ranges1..5320/1..532/1979..1988, finite abs(lnhr/lnwg)<=20, identified within/
between wage designs, positive finite within variance and finite theta in[0,1).
Each year requires positive finite cross-person idiosyncratic-residual variance;
all100 cells must be finite/identified and use the same complete G people. Missing/
incomplete samples fail instead of being silently changed; no weights, extra
regressors or imputation. Negative raw unit variance is truncated to zero: theta0
and shrink0 are valid. Source rows preserve all nine raw/key fields and original
order; the matrix/table has100 ordered `(year_a,year_b,people,correlation)` rows.

For the [author's conditional residual](https://www.stata.com/manuals/xtxtregpostestimation.pdf)
use `e`. With T equal to each person's retained count,
s = T sigma_u² / (sigma_e² + T sigma_u²) = 1 − (1 − theta)².
The fitted intercept deviation equals s times the person's original mean
population residual. This uses fitted level residuals before quasi-demeaning.
The script independently derives the balanced variance components in SQL
and checks the resulting theta against the fitted weight. On this sample
theta is 0.58470924 and the random-intercept multiplier is 0.82753358.

An [independent dense R calculation](../../crates/tabdat-stats/tests/fixtures/random_effects_unit_predictions.R)
uses the 24 by 24 marginal covariance and its symmetric inverse square root
on six unequal-count GLS and ML designs. The [Rust tests](../../crates/tabdat-stats/tests/random_effects_unit_predictions.rs)
check 48 unit effects and 48 weights including singletons, shifted interleaved
data and exact zero-variance boundaries. The 1e-9 absolute tolerance allows
for independent component fits, stored decimal precision and eigendecomposition.

Native RE covariance uses quasi-RSS/(N-2) and normal inference, not FE/cluster
inference. After the matrix is materialized, the script returns to its saved source
frame and verifies native RE xb prediction still matches the original; general
native RE `lincom` is not installed and is not claimed.

Year variances and all matrix cells are checked before the first export. The SQL
boundary currently reports generic `sql failed` on guard failure; the preceding
scope note explains the positive-variance requirement. Fix the input or choose a
different specified analysis when a year has undefined Pearson correlation.
Exports never overwrite existing targets or source, but the two-export script is
not a whole-session filesystem transaction: a second-target collision leaves the
first row export. Use fresh paths and remove or rename an unwanted first export
before retrying.

## Independent and failure evidence

The [R4.6.2/plm2.6.7 reference](random_effects_residual_correlations_reference.R)
uses independent within/between moments and plm Swamy–Arora coefficients/full
covariance plus `ranef`, then reshapes person/year residuals and calls `cor`. The
[auditor](check_random_effects_residual_correlations.py) checks30 RE coefficient/
full covariance/component/normal-inference fields, all5,320x24 source/prediction
cells, person means and population/conditional/e/shrink identities, retained RE
prediction and all100 matrix/table cells. Raw/key fields are exact; numerical abs
1e-9, p-relative1e-8/exact underflow0. The pinned [author output](residual_inventory.md)
checks all45 off-diagonal historical `ure` entries at printed four decimals
(absolute difference <=0.00005; max0.0000467673). This comparison does not widen
R tolerance or claim historical internal-precision parity. Original reference
regeneration and both text/JSON exported files are byte-identical across modes.

Two [interleaved dyadic16-person controls](manual_gls_covariance_synthetic.py)
cover positive unit variance and negative raw variance truncated to theta0/shrink0;
they add60 independent fields/7,680 source-prediction cells/200 matrix cells.
Frozen [references](../../tests/fixtures/mma21_re_residual_correlations/) are
consumed by [four actual-script tests](../../tests/mma21_re_residual_correlations_workflow.rs):
both CLI modes, original RE prediction after SQL, shrink-vs-theta and conditional
identities, nine duplicate/incomplete/missing/fractional/within-between rank/
component/constant-year failure variants, and both export-owner collision paths
including partial first export. Fourteen forged fit-covariance/theta/sample/table/
retained-state/note/export/raw/unit/shrink/e/matrix/fractional year/count traces are
rejected by the standalone auditor. Dyadic controls avoid the documented
[R decimal-parser discrepancy](manual_gls_covariance.md).

## Reproduce

From repo root with a current binary (`cargo build --locked`), locally obtained
publisher MOM.dat and author output, and R/plm for independent reference only:

```sh
repo=$PWD
raw=/absolute/path/to/MOM.dat
log=/absolute/path/to/mma21p3panresiduals.txt
work=$(mktemp -d)
sh examples/mma21p1panel/prepare.sh "$raw" "$work/MOM.csv"
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json \
  -f "$repo/examples/mma21p1panel/random_effects_residual_correlations.td" > random_effects_residual_correlations.jsonl)
Rscript examples/mma21p1panel/random_effects_residual_correlations_reference.R "$raw" "$work/reference"
python3 examples/mma21p1panel/check_random_effects_residual_correlations.py "$work" "$work/reference" "$raw" --author-log "$log"
```

Use a separate fresh directory and `--text` for readable output. Converter/export
refuse existing targets; R requires a fresh reference directory and raw eight-column
MOM.dat, not prepared MOM.csv. Synthetic audit uses `--synthetic`, waiving original
input hash and author-log requirement only. No publisher data/program is
redistributed; R/Python are not production dependencies. FD/level/individual
correlation blocks and full program/chapter/book coverage remain open.
