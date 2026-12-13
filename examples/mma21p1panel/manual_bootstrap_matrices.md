# Four bootstrap matrices for the manual panel regressions

[Run this script](manual_bootstrap_matrices.td) to see how much the estimated
log-wage slope moves when the same workers appear in a new sample. It
includes the [manual comparisons](manual_comparisons.md) and preserves their
two estimated quasi-demeaning weights. See the [program inventory](manual_inventory.md)
for the original data, program, output and SHA-256 digests.

## Run

Save the unmodified `MOM.dat` in a local directory and run from the repository root.
The optional independent check also needs `mma21p2panmanual.do` and `mma21p2panmanual.txt`.

```sh
source_dir=/absolute/path/to/author-files
repo=$PWD
work=$(mktemp -d)
ex="$repo/examples/mma21p1panel"
cargo build --locked -p tabdat-explore-rs
sh "$ex/prepare.sh" "$source_dir/MOM.dat" "$work/MOM.csv"
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --text -f "$ex/manual_bootstrap_matrices.td")
```

The last table and `panel_manual_bootstrap_matrices.csv` use the source display
order. `panel_manual_bootstrap_draws.csv` records each paired slope and
intercept, replicate number and actual sample size. For example, compare
replicate 32 between `remlebootse` and `reglsbootse` to hold the sampled
workers fixed and change just the transformation.

| Matrix | Draws | Slope SE | Intercept SE | Logged slope SE | Logged intercept SE |
| --- | ---: | ---: | ---: | ---: | ---: |
| `bebootse` | 200 | 0.02318553 | 0.06235270 | 0.02394857 | 0.06483965 |
| `febootse` | 500 | 0.08497538 | < 1e-15 | 0.08446309 | 6.497e-09 |
| `remlebootse` | 500 | 0.05143796 | 0.05677364 | 0.05181879 | 0.05710419 |
| `reglsbootse` | 500 | 0.05129138 | 0.05685850 | 0.05167569 | 0.05719414 |

The Between sample has one observation per person. The remaining regressions
use all ten years whenever a person is selected, including repeat selections.
Within each person the centered outcome and regressor sum to zero. Thus
the FE auxiliary intercept, its spread and the resulting estimate/SE ratio
are dominated by roundoff. Ignore that ratio. The within slope has the largest
resampling SE of the four, about 3.7 times the Between SE. The two RE rows
use an intercept on the transformed scale. To also re-estimate the variance
components on every draw use the [level-panel workflow](bootstrap_matrices.md).

## Inspect the resamples

In an interactive session started in the working directory, run the script
once with `run` and its absolute path. Then try

```text
use fe_draws
sql """select * from active where replicate = 32 order by coefficient_index"""
```

The four `coefdraws` outputs remain available as `be_draws`, `fe_draws`,
`ml_draws` and `gls_draws`. The [table contract](../../docs/reference/command-results.md#ordered-ols-coefficient-draws)
uses the same coefficient order as the fitted model. The example checks
and joins by replicate and coefficient index before computing sample
standard deviations with divisor B−1. It puts the slope first for display.

## Independent check

```sh
Rscript --vanilla "$ex/manual_bootstrap_matrices_reference.R" "$source_dir/MOM.dat" "$work/ref"
python3 "$ex/check_manual_bootstrap_matrices.py" "$repo/target/debug/tabdat-explore-rs" "$source_dir" "$work/ref"
```

The [R reference](manual_bootstrap_matrices_reference.R) reconstructs the
designs and uses the independent [Python draw generator](../../crates/tabdat-stats/tests/fixtures/bootstrap/draws.py)
to select 500 ordered samples of 532 people. The source specifies no preceding
seed reset for Between. Here each command starts at seed 10001, so the first
200 samples also apply to the mean regressions. The [checker](check_manual_bootstrap_matrices.py)
compares all 3,400 coefficients from 1,700 QR fits, 64 summary and covariance
entries, the final display and five CSV files across text and JSON. An absolute
tolerance of 1e-11 accommodates QR and CSV rounding, including values near
zero. The largest observed coefficient difference was below 6.4e-13.

Five of eight original coefficients agree with the saved output at printed
precision. Repeating the preparation with binary32 storage also reconciles
the Between slope, centered FE intercept and GLS slope. All eight logged
SEs agree with the more detailed log sections within their rounding windows.
The logged normal-form intervals are consistent with the observed estimate
plus or minus the 97.5th percentile of t with B−1 degrees of freedom times
the logged SE. TabDat reports type 7 empirical percentile bounds. None of the
eight new SEs matches the logged matrix to its full displayed precision.
The original random stream and individual resamples remain unverified.
