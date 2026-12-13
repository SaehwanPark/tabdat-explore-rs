# Compare panel estimators with their transformed regressions

Run [manual_comparisons.td](manual_comparisons.td) for the four comparisons
and the two auxiliary wage tests in the [second Chapter 21 program](manual_inventory.md).
The sample contains 532 people observed annually from 1979 through 1988.
The dependent variable is log hours. The slope measures the association
with log wages under the stated model.

## Run the comparison

From the repository root, put the unmodified `MOM.dat` in a local source
directory. For the optional reference check also put `mma21p2panmanual.do`
and `mma21p2panmanual.txt` there. See the [source links and digests](manual_inventory.md#publisher-catalog-and-provenance).

```sh
source_dir=/absolute/path/to/author-files
repo=$PWD
work=$(mktemp -d)
ex="$repo/examples/mma21p1panel"
cargo build --locked -p tabdat-explore-rs
sh "$ex/prepare.sh" "$source_dir/MOM.dat" "$work/MOM.csv"
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --text -f "$ex/manual_comparisons.td")
```

Use a fresh directory for each run. The [Between block](native_between.md)
audits the 5,320 source keys, retains the ordered level rows as `manual_levels`
and exports `panel_native_between.csv` with 532 means. The script then saves
`MOM2.csv` with the 14 long-form source variables, `source_row` and both
fitted transformation weights. `_est_bebyols` and `_est_behet` mark membership
in the two complete mean regressions, joined back by person. The command
checks ID and year uniqueness and retains the original source positions.
Exports refuse existing paths. A later failure leaves earlier exports in
place. This artifact represents the analytical data in CSV. Historical
DTA byte layout and display formats are outside this comparison.

## Read the columns

| Source block | Wage slope | Model SE | Auxiliary row HC1 SE | Auxiliary person CR1 SE |
| --- | ---: | ---: | ---: | ---: |
| Between | 0.06684 | 0.01966 | 0.02432 on 532 people | — |
| Within FE | 0.16768 | 0.01887 | 0.06009 | 0.08497 |
| RE-GLS | 0.11933 | 0.01363 | 0.04269 | 0.05140 |
| Gaussian marginal ML | 0.11955 | 0.01375 | See source label below | 0.05155 |

**Source label.** Lines 302–303 fit the GLS-transformed outcome and wage
with row HC1, then store the result as `remlehet`. The ML table keeps
that name and places its slope on `reglsdlnwg`. It repeats the GLS slope
0.11933 and SE 0.04269. The two actual ML-transformed regressions use
`remledlnwg`. The script prints this distinction before the table.

- The [Between comparison](native_between.md) gives each person one vote.
  Both auxiliary fits have 530 residual degrees of freedom.
- The [within comparison](manual_fe_covariance.md) uses both the absorbed
  FE fit with 4,787 residual degrees of freedom and OLS on deviations from
  person means with 5,318. A centered auxiliary intercept is zero by
  construction. Its t and p values can reflect rounding noise, especially
  when the clustered SE also vanishes. Use the normalized intercept in
  `fextreg` for the level estimate. The source FE total sum of squares
  uses the overall mean (433.831). Within R² uses the smaller denominator
  about person means (263.677).
- Each RE transformation subtracts theta times the original person mean
  from both log hours and log wages. `predict ..., theta` returns 0.58470924
  for [GLS](manual_gls_covariance.md) and 0.58648100 for
  [ML](manual_ml_covariance.md). The auxiliary intercept is the population
  intercept multiplied by 1 − theta. The working OLS log likelihood uses
  RSS/N, including the centered representation for FE. Only the native
  ML column uses the marginal random-intercept likelihood. Avoid likelihood
  comparisons between these different response scales.
- Auxiliary IID and row HC1 inference treat observations as independent.
  Demeaning can create dependence. Person CR1 uses the grouped scores and
  multiplier G/(G−1) × (N−1)/(N−K), with 531 denominator degrees of freedom.
  This requires independent people and adequate cluster asymptotics.
  Native RE uses normal references. The auxiliary ML transform holds theta
  fixed and omits the joint component uncertainty of native ML.

## Interpret the extra within-wage term

The augmented regression uses the GLS quasi-transformed response, the
corresponding wage, an intercept and within-person wage deviations.
The last report checks the extra term by projecting it off the first two
design columns and using the full augmented residuals. Its squared t values
agree with both `test mdlnwg = 0` results.

| Reference | F | Denominator DF | p |
| --- | ---: | ---: | ---: |
| [Working IID](iid_hausman.md) | 13.690345 | 5,317 | 0.000218 |
| Person CR1 | 1.649507 | 531 | 0.199586 |

The evidence against a zero extra slope weakens materially when observations
for the same person can be correlated. This is the program's regression
contrast. It does not establish exogeneity or identify a causal wage effect.

## Independent evidence

```sh
Rscript --vanilla "$ex/manual_comparisons_reference.R" "$source_dir/MOM.dat" "$work/ref"
python3 "$ex/check_manual_comparisons.py" "$repo/target/debug/tabdat-explore-rs" "$source_dir" "$work/ref"
```

The [development reference](manual_comparisons_reference.R) uses base R,
`plm`, `sandwich` and the independent [ML information and nlme check](random_effects_ml_probe.R).
The [auditor](check_manual_comparisons.py) reruns the CLI in separate text
and JSON directories and compares both CSVs byte for byte. It checks 74
Between and 236 additional fit and test values, including full covariance
matrices, reported inference, component uncertainty, fit scales and both
diagnostics. It checks all 5,320 × 17 prepared cells and 43 summary rows.
Source keys, membership and original values are exact. The transformed
columns use 2e−11 absolute tolerance for numerical centering and separate
ML root solves. Fit fields use 2e−9 relative tolerance with a 2e−11 absolute
floor for near-zero non-probabilities. Nonzero p values retain the relative
test and underflow to zero must agree exactly.

| Historical block | Direct agreement | Separate binary32 sensitivity |
| --- | ---: | ---: |
| Four compact comparisons | 158 of 159 numbers, 83 blank data cells | ML log likelihood rounds to −266.912 |
| Source, wide and prepared summaries | 212 of 215 | 1986 log-hours SD and two centered means |
| Thetas and auxiliary statistics | 1 of 4 | Both weights and the IID statistic |

A second calculation rounds source values, saved means and transformed
variables through binary32. It accounts for all seven differences at the
printed precision. This is sensitivity evidence. The estimator and CSV
remain double precision. The [detailed Between check](native_between.md)
and historical ML uncertainty differences are separate. See the
[four fixed-transform bootstrap matrices](manual_bootstrap_matrices.md) to
inspect individual resamples and the end-of-program SE comparison.
