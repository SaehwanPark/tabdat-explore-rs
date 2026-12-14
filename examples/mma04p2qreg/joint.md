# Are the expenditure slopes equal across quantiles?

[Run the native analysis](joint.td) for MMA §4.6.4, pp. 88–90.
Lines 93–98 of the [author program](https://cameron.econ.ucdavis.edu/mmabook/mma04p2qreg.do)
estimate 19 conditional quantiles and compare two slopes. Use the
[original Stata file](https://cameron.econ.ucdavis.edu/mmabook/qreg0902.dta).
Keep household data outside the checkout. From the repository root

```sh
source_dir=/path/to/original/files
cargo build --locked --release --bin tabdat-explore-rs
bin="$PWD/target/release/tabdat-explore-rs"
ex="$PWD/examples/mma04p2qreg"
work=$(mktemp -d)
cp "$source_dir/qreg0902.dta" "$work/"
(cd "$work" && "$bin" --json -f "$ex/joint.td" > events)
```

The sample contains 5,006 of 5,999 households in source order. Missing
log medical expenditure excludes 993 households. The two observed
zeros stay in the fit. Each equation has an intercept and one slope on
log total expenditure. Use the reported equation names for contrasts
and prediction. For example, run these lines after `sqreg` in a session.

```text
test q25__lntotal = q75__lntotal
lincom q75__lntotal - q25__lntotal
test (q25__lntotal = q50__lntotal) (q50__lntotal = q75__lntotal)
predict q3, equation(q75) xb interval level(90)
```

## Results

| Question | Estimate | Paired SE | 95% t interval |
|---|---:|---:|---:|
| Slope at .75 minus slope at .25 | 0.33823 | 0.04603 | 0.24798 to 0.42847 |
| Conditional log expenditure spread at log total expenditure 9.3 | 2.00834 | 0.03487 | 1.93998 to 2.07670 |

At a fixed level of total expenditure the fitted interquartile spread
is the difference of the fitted conditional quartiles. A 0.1 increase
in log total expenditure is associated with a 0.03382 increase in this
spread, in log points. Causal interpretation needs additional assumptions.

The first slope comparison gives F(1, 5004) = 53.98493. Testing all
three slopes together gives F(2, 5004) = 28.13935. Each p-value is below
1e−12 under the stated approximation. The [Stata 8 log](https://cameron.econ.ucdavis.edu/mmabook/mma04p2qreg.txt)
reports 55.14 for the first statistic. Seed 10101 selects the native
xoshiro256++ stream. Its 200 draws need not coincide with historical
draws. See the [precision and SE audit](original_dta.md) for the
remaining historical differences.

## What the uncertainty measures

Each of 200 replications samples 5,006 complete rows with replacement
once, then fits every equation on that same sample. The common draws
allow [cross-equation comparisons](https://www.stata.com/manuals/rqreg.pdf).
The reported joint covariance has divisor 199. The fit gives marginal
type-7 percentile limits. `lincom` and `test` use the covariance of
the linear forms evaluated on paired refits. Their approximate t and
Wald F references use N−K denominator df, counting K in one equation.
At least one more draw than independent restrictions is required.
A failed refit stops the command. No draw is discarded or replaced.

`joint_profiles.csv` retains all rows. For example, `lowerq_lower`
and `lowerq_upper` are pointwise 90% confidence limits for the 25th
percentile. A household with missing medical expenditure can receive a
fitted quantile, while `median_error` is empty. Intervals hold current
predictors fixed. They give no simultaneous coverage or prediction
limits for individual outcomes. Quantile curves can cross. The analysis
assumes independent households and does not adjust for survey design.

## Independent checks

The [R reference](joint_reference.R) uses quantreg 6.1 simplex fits with
a [separate draw generator](../../crates/tabdat-stats/tests/fixtures/bootstrap/draws.py).
It forms the joint test covariance by matrix multiplication. To compare
the native fit, all 1,444 covariance entries, tests, intervals, predictions
and missingness with R 4.6.2, continue from the first block.

```sh
python3 -B crates/tabdat-stats/tests/fixtures/bootstrap/draws.py \
  --draws 10101 5006 200 "$work/draws.csv"
Rscript "$ex/joint_reference.R" "$work/qreg0902.dta" "$work/draws.csv" "$work/ref"
python3 -B "$ex/check_joint.py" "$work/events" "$work/joint_profiles.csv" "$work/ref"
```

The [checker](check_joint.py) makes 61,678 comparisons plus exact
checks of source values and order. The bound of 1e−10 times the larger
of 1 and the expected magnitude allows simplex, LP and summation
roundoff. For p-values the tolerance is 1e−8 relative with a 1e−300
scale floor for underflow. This also checks tails near 1e−13.

### Unequal clusters

The [synthetic script](joint_cluster.td) retains 100 rows in 20 groups.
It draws 20 whole groups with replacement 80 times. Replicate row
counts range from 93 to 108. The tests use G−1 = 19 denominator df
with no additional covariance multiplier. This illustrates the method.
Accuracy with few groups is uncertain. See the
[draw fixtures](../../crates/tabdat-stats/tests/fixtures/cluster-quantile-bootstrap/cluster_draws.csv).

```sh
fc="$PWD/crates/tabdat-stats/tests/fixtures/cluster-quantile-bootstrap"
sim=$(mktemp -d)
cp "$fc/inputs.csv" "$sim/"
(cd "$sim" && "$bin" --json -f "$ex/joint_cluster.td" > events)
Rscript "$ex/joint_reference.R" "$fc/inputs.csv" "$fc/cluster_draws.csv" "$sim/ref"
python3 -B "$ex/check_joint.py" "$sim/events" "$sim/joint_profiles.csv" "$sim/ref"
```

The synthetic check covers all 80 replicate counts, the full 9 × 9
covariance, two tests, two contrasts and ten derived cells on each of
103 source rows. A missing predictor blanks the predictions. A missing
cluster key affects estimation only.
