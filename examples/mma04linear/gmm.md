# Linear two-step IV GMM

Use [gmm.td](gmm.td) to follow the 10,000 saved rows in [MMA §4.8.8](README.md#table-44)
from preparation through structural prediction. The script adds the excluded
instrument z³ alongside z. The GMM exercise extends Table 4.4. Its estimates
are separate from the printed columns.

The [cigarette-demand exercise](../cigarettes_iv/gmm.td) introduces included
controls. Fit the log demand model with a constant and log real per-capita
income. Price is endogenous. Instrument log real price with the two real tax
variables. First use 1995, then add the 1985 observations, a 1995 indicator
and state clusters. The [external data notes](../cigarettes_iv/README.md)
identify the source and checksum. The pooled specification illustrates
correlated scores within state and does not estimate state fixed effects.

| Sample | 2SLS slope | GMM slope | Sandwich SE | Hansen J (1 df) | p |
| --- | ---: | ---: | ---: | ---: | ---: |
| Saved simulation, x | 0.510486 | 0.510574 | 0.009875 | 0.096513 | 0.756055 |
| 48 states in 1995, log price | −1.277424 | −1.298718 | 0.240128 | 0.334736 | 0.562884 |
| 96 state-years in 48 states, log price | −1.199570 | −1.208449 | 0.202903 | 0.061916 | 0.803493 |

In the cross-section, `lincom lrprice + 1` gives −0.298718 (95% interval
−0.769361 to 0.171925). Unit elasticity is compatible with these estimates.
`test (lrprice = -1) (lrincome = 0)` jointly imposes unit price elasticity and
zero income elasticity. Wald χ²(2) is 2.107019, p = 0.348712. Inference assumes
valid moments under the maintained model, strong identification and enough
independent rows or groups. A large J p-value cannot establish identification,
instrument validity or a causal interpretation.

## Reproduce

From the repository root, point `source_dir` to the original `mma04p3iv.asc`
and `CigarettesSW.csv`. Keep both outside the repository. The Python converter
checks the author's file. The second checksum must match the
[external source](../cigarettes_iv/README.md). Run in a fresh directory because
exports and reference files are created once.

```sh
cargo build --locked --release --bin tabdat-explore-rs
source_dir=/absolute/path/to/files
root=$PWD
exe=$root/target/release/tabdat-explore-rs
iv=$root/examples/mma04linear
cd "$(mktemp -d)"
python3 "$iv/prepare.py" "$source_dir" iv
cp "$source_dir/CigarettesSW.csv" .
shasum -a 256 CigarettesSW.csv
"$exe" --json -f "$iv/gmm.td" > iv.jsonl
"$exe" --json -f "$root/examples/cigarettes_iv/gmm.td" > demand.jsonl
Rscript "$iv/gmm_reference.R" "$source_dir/mma04p3iv.asc" CigarettesSW.csv
python3 "$iv/check_gmm.py"
```

Use `--text` in a second directory for terminal reports. Each script first
reports the 2SLS fit, first-stage diagnostics and overidentification score.
After GMM the script reports `estat overid`, a contrast and a joint test,
then exports fitted indices, SEs, 90% pointwise confidence limits and
structural residuals. Prediction uses the current structural regressors.
Only the residual needs the outcome. Excluded instruments, cluster IDs and
the original observation order are unnecessary for scoring. Fixed-design
intervals omit future disturbances and uncertainty about endogenous inputs.

## Reading the comparison table

Run `estimates store pilot` after the 2SLS command and `estimates store twostep`
after GMM. Use `estimates table pilot twostep`. The first column uses t
inference with the 2SLS correction. The second uses asymptotic normal z with
the fixed-weight HC0 or CR0 sandwich. The instrument roles and cluster
variables are shown per model. The three Hansen J rows apply to overidentified
GMM columns. The checker verifies the named estimates against the original
coefficient and covariance entries and compares retained indices and groups
across columns. A comparison makes no test of the difference between estimators.
Equal row counts alone cannot establish common samples.

## Which weight is used?

`ivregress gmm` requires `robust` (independent rows) or `cluster(id)`.
Both use the same joint finite sample for the pilot and second step.
Let X contain the optional constant, included controls and endogenous
variables. Z contains the same constant and controls followed by excluded
instruments. For residual vector u, sum zᵢuᵢ within each independent unit,
then sum the outer products of those vectors to obtain S. Scores are
uncentered. The row and cluster conventions are HC0 and CR0 with no adjustment.

With A = Z′X, b = Z′y and S₁ computed at 2SLS, use W = S₁⁻¹ and
D = (A′WA)⁻¹A′W. The second estimate is Db. The fixed-weight sandwich
is DS₂D′ using the new residuals to form S₂. The objective J = m′Wm uses
m = Z′u₂. This is the [two-step weighting convention](https://www.stata.com/manuals/rivregress.pdf)
with a [Hansen test](https://www.stata.com/manuals/rivregresspostestimation.pdf).
Its reference is χ²(L−K) for L instrument columns and K structural columns.
An exactly identified model has no J test. The [Chapter 22 example](../mma22p1panel/gmm.md)
also shows the book's updated-weight quantities separately.

### Why does J match the 2SLS score here?

With the same 2SLS pilot and uncorrected score units, the residualized 2SLS
overidentification test can have the same value as J even though the coefficients
change. Let Q span the null space of A′. Then ZQ is orthogonal to the
projected regressors P_Z X and Q′m is fixed for every coefficient vector.
Minimizing m′Wm subject to that constraint yields
(Q′m)′(Q′S₁Q)⁻¹(Q′m). That is the score quadratic on the residualized
instrument space. Changing the pilot, the score correction, the sample or
the weight can break the equality. The scripts compare the two statistics
independently in each design.

## Numerical limits and verification

Allow at most 10,000 complete rows, 8 structural columns and 72 instrument
columns. Count the intercept and included controls on both sides. Independent
units must outnumber instrument columns. The 2SLS projection and both score
matrices need full numerical rank. Degenerate residuals, undefined variances
or unrepresentable results fail. No observation weights, iterated weighting,
user-defined moments or weak-IV corrections are implemented here.

The implementation scales columns by powers of two before the pilot. With
an intercept it centers the slopes to reduce cancellation and restores the
original intercept and full covariance after fitting. It factors each score
array directly by QR, whitens the moment equations by triangular solves and
uses QR for the rectangular fit. The relative pivot cutoff is 10⁻⁶ on
unit-norm columns, corresponding to 10⁻¹² on the squared pivot. This avoids
forming the ill-conditioned score cross-product for the solve.

[Base R 4.6.2](gmm_reference.R) independently projects by `lm.fit`, whitens
with Cholesky and obtains the score direction by SVD. [The checker](check_gmm.py)
compares every retained index, cluster and data row, the pilot coefficients,
GMM estimates, covariance entries, z tests, intervals, J, 2SLS score, linear
combination, joint Wald test and five prediction columns. The absolute error
bound is 10⁻⁹ × (1 + |reference|) for differently scaled quantities and
10⁻⁷ relative for p-values (denominator floor 10⁻³⁰⁰). Across 121,853 values
the largest respective scaled and relative errors were 1.81 × 10⁻¹² and
1.03 × 10⁻¹¹. Text and JSON exports agreed byte for byte. A separate
[48-row fixture](gmm_control.R) checks the covariance and restrictions with
and without clustering. R and Python are development tools only.
