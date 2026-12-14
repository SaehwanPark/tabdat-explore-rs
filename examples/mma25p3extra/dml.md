# How sensitive is an adjusted earnings contrast to the split?

The [MMA §25.8 supplement](README.md) compares average 1978 earnings of
185 NSW participants and 260 experimental controls. Its raw difference is
$1,794.34. Here we use eight baseline measurements to predict both earnings
and treatment, then compare the residuals. This is an additional analysis
of the same 445 people. There is no DML target printed in the supplement.

## Results

The [script](dml.td) reports earnings in thousands of dollars. This table
converts the output back to dollars.

| Seed | Penalty | Slope | Conventional SE | HC1 SE | 95% HC1 t interval |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 42 | 0.01 | 1,534.90 | 632.09 | 657.03 | 243.64 to 2,826.17 |
| 2025 | 0.01 | 1,800.86 | 632.28 | 660.02 | 503.71 to 3,098.01 |
| 42 | 0.05 | 1,594.48 | 630.17 | 669.98 | 277.75 to 2,911.22 |

Changing the split with the penalty held fixed changes the point estimate
by **$265.96**. At seed 42 the larger penalty changes the estimate by
$59.58. Treat these as sensitivity checks. The standard errors condition
on the chosen procedure and do not measure variability across seeds.
For an experiment the raw comparison is still a useful benchmark.
Report the split and penalty alongside an adjusted estimate.

With seed 42 and penalty 0.01, `estat dml` shows held-out RMSE of 6.647623
for earnings in thousands and 0.495830 for the treatment indicator.
The latter predictions range from 0.157772 to 0.607462. All lie inside
[0,1] for this fit. A linear treatment regression can predict outside that
interval. The raw predictions are always used for residuals. The first
three nuisance-treatment summaries in the table clip to [0,1] for
compatibility. Check the raw range and the number outside [0,1] as well.

## Reproduce

Follow the [source instructions](README.md#run) for the two original DTA
files. Keep controls first, participants second, and the source order within
each group. The script validates the original 260/185 counts and source
indicators. Sorted order matters for seeded cross-fitting. From this
repository use a new scratch directory.

```sh
source_dir=/absolute/path/to/author-files
ex="$PWD/examples/mma25p3extra"
app="$PWD/target/debug/tabdat-explore-rs"
cargo build --locked -p tabdat-explore-rs
cd "$(mktemp -d)"
ln -s "$source_dir/nswre74_control.dta" .
ln -s "$source_dir/nswre74_treated.dta" .
"$app" --text -f "$ex/dml.td"
"$app" --json -f "$ex/dml.td" > events
```

The two commands below are optional development checks in the same
directory. The [reference](dml_reference.py) reads both files independently
and uses NumPy 2.4.4, pandas, scikit-learn 1.8.0 and statsmodels 0.14.6.
The [checker](check_dml.py) compares 90 numbers, each fold's validation
size and treatment count, final degrees of freedom and three diagnostic
tables. The maximum absolute numerical difference was below 3 × 10⁻¹².
Tolerances allow for separate coordinate optimizers and t quantiles.

```sh
python3 -B "$ex/dml_reference.py" "$source_dir"
python3 -B "$ex/check_dml.py"
```

In another empty directory, `python3 -B "$ex/dml_reference.py" --fixture`
regenerates the four files in the [137-row fixture](../../crates/tabdat-stats/tests/fixtures/dml).
That test compares every held-out prediction and fold, both intercept
settings, both covariance choices and out-of-range treatment fits.
Separate tests perturb all responses in a held-out fold and require that
neither prediction for that fold changes. Invalid treatment values on
complete rows, repeated controls and near-zero residual treatment variation
must fail without changing data.

## Design and interpretation

The controls are age and schooling in tens of years, indicators for Black,
Hispanic, married and no degree, and 1974 and 1975 earnings in thousands.
The outcome is 1978 earnings in thousands. Exact source float32 earnings
are widened before division. The scale matters because the same penalty
is applied in both regressions. Decide on units before selecting a penalty.

1. Shuffle complete row positions with the seed, following the
   [KFold](https://scikit-learn.org/stable/modules/generated/sklearn.model_selection.KFold.html)
   split. Each of five folds has 89 validation rows here.
2. On the other 356 rows, fit separate
   [Lasso](https://scikit-learn.org/stable/modules/generated/sklearn.linear_model.Lasso.html)
   regressions of outcome and treatment. Each minimizes half the mean
   squared error plus the penalty times the sum of absolute slopes. Center
   within training data, leaving the intercept unpenalized. Internal column
   rescaling compensates the penalty so the objective stays in the
   supplied units.
3. Assign each row the two predictions from the fit that excluded it.
   Let U be outcome minus predicted outcome and V treatment minus predicted
   treatment. Estimate θ = ΣVU / ΣV² without a final intercept.
   With e = U − θV, the conventional variance is Σe² / [(N−1)ΣV²].
   HC1 is N/(N−1) × Σ(Ve)² / (ΣV²)². Both intervals use Student t
   critical values with 444 degrees of freedom.

This is [partialling out in a partially linear model](https://docs.doubleml.org/stable/guide/models.html).
The `ATE` label assumes a constant additive effect with conditional
exogeneity and overlap. With heterogeneous effects the slope may target a
variance-weighted effect. Require independent sampling and sufficiently
accurate nuisance fits for the usual large-sample interpretation.
[Cross-fitting](https://arxiv.org/abs/1608.00060) alone cannot justify
ignorability, restore lost overlap or correct poor nuisance models.
The reported t intervals use the original residual-regression convention.

## Numerical compatibility

Rust checks all standardized-coordinate KKT conditions after each sweep.
The largest violation relative to the largest absolute training cross-product
must be at most 10⁻¹². The reference requests a stringent scikit-learn
tolerance of 10⁻¹³. These stopping rules differ. To reproduce the previous
Python default, run the reference with `--legacy` after the source directory
or `--fixture` in a separate empty directory. With tolerance 10⁻⁴ the
splits match and the three earnings slopes differ from the strict solution
by at most $0.0143. With no supplied seed Rust uses 0. It never selects a
favorable split by inspecting the result.
