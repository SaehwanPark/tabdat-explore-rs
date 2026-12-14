# Resampling the matched earnings comparisons

[Run the three assignment designs](bootstrap.td) for MMA (2005), §25.8.5,
pp. 893–896, Table 25.6. The [companion program](https://cameron.econ.ucdavis.edu/mmabook/mma25p2matching.do)
restarts seed 10101 for each comparison. This example uses TabDat's versioned
IID stream to ask how much the [observed differences](matching.md) vary
across 200 draws of 2,675 whole rows from the NSW/PSID sample.

The [October 2007 correction for pp. 895–896](https://cameron.econ.ucdavis.edu/mmabook/mmacorrections.html)
warns against using the bootstrap SEs reported in Tables 25.6 and 25.7
for inference. Table 25.6 distinguishes those entries (c) from analytical
calculations (d). Keep both separate from the resampled values here.
[Table 25.7](study.md) takes its figures from a study reporting 500 draws.

**Use the spread as a diagnostic.** For DW02 at radius 0.001, giving every
matched treated person equal weight yields a difference of $1,045.96 and
a draw SD of $2,010.13. Weighting controls by their total number of links
yields −$7,808.24 and an SD of $2,858.31. Changing the weight changes the
comparison itself. A resampling calculation cannot establish causal
identification or repair limited overlap. The ordinary bootstrap can fail
for fixed-neighbor matching even in large samples
([Abadie and Imbens](https://www.nber.org/papers/t0325)).

## Run and check

Build the release CLI with `cargo build --locked --release`. In a fresh
directory put the original [data](https://cameron.econ.ucdavis.edu/mmabook/nswpsid.da1)
and [log](https://cameron.econ.ucdavis.edu/mmabook/mma25p2matching.txt).
Set `repo` to the checkout. Python and base R are used for preparation and
independent verification.

```sh
ex="$repo/examples/mma25p2matching"
bin="$repo/target/release/tabdat-explore-rs"
python3 "$repo/examples/mma25p1treatment/prepare.py" nswpsid.da1 nswpsid.csv
"$bin" --text -f "$ex/bootstrap.td" > bootstrap.txt
"$bin" --json -f "$ex/bootstrap.td" > bootstrap.jsonl
python3 -B "$ex/check_bootstrap.py" --draws draws.txt
Rscript "$ex/bootstrap_reference.R" nswpsid.da1 draws.txt reference
python3 -B "$ex/check_bootstrap.py" nswpsid.da1 mma25p2matching.txt bootstrap.jsonl bootstrap.txt reference
```

## What gets re-estimated

The [design](matching_design.td) rebuilds zero-earnings flags and checks
source order. Keep the 185 treated people and 2,490 controls eligible before
resampling. Each sampled copy counts separately. Within a design, the
methods use identical draws. Each command also restarts the stream.
See the [command limits](../../docs/commands/psmatch.md#iid-resampling).

- Nearest, strict radius and Gaussian kernel (bandwidth 0.06) share an
  intercept logit refitted on each draw. Keep all ties and allow reuse.
  Compare outcomes for the matched treated subset, which can change by draw.
- The source passes the previously fitted scores and block IDs to
  [`atts`](https://www.stata-journal.com/software/sj2-4/st0026/atts.ado).
  Learn the full-sample adaptive grid once, starting at 5 blocks for DW02
  and 200 for DW99 with alpha 0.005. Carry the original probability and
  interval ID on each copy. The additional DW02 specification has no
  stratification row.
- In either case reselect controls in the inclusive range of the draw's
  treated probabilities before matching. Recompute arm counts and means.
  The [strict-radius convention](https://www.stata-journal.com/software/sj2-4/st0026/attr.ado)
  uses raw control reuse for the historical comparison. The native result
  also includes the equal-treated comparison.
- Subtract the original estimate from the replication mean for bias.
  Compute the SD with denominator 199 and type 7 empirical percentiles.
  The original/SD ratio is descriptive. A bad refit, loss of support or
  empty match aborts with its draw number. There is no retry or deletion.

## Spread in 1978 earnings units

Both native columns use all 200 draws. The last two columns transcribe
the compact bootstrap SE and the usable count in the corresponding detailed
table of the 2005 log. Numeric methods denote radii.

| Assignment | Method | Equal-treated SD | Pair-frequency SD | 2005 SE | 2005 usable |
| --- | --- | ---: | ---: | ---: | ---: |
| DW02 | Nearest | 1,323.981 | — | 1,275.405 | 200 |
| DW02 | 0.001 | 2,010.131 | 2,858.310 | 3,770.093 | 200 |
| DW02 | 0.0001 | 3,220.829 | 5,018.661 | 5,618.880 | 200 |
| DW02 | 0.00001 | 3,156.446 | 5,244.359 | 7,030.204 | 199 |
| DW02 | Gaussian | 965.674 | — | 933.867 | 200 |
| DW02 | Strata | 976.813 | — | 913.129 | 200 |
| DW02 + RE75² | Nearest | 1,356.766 | — | 1,094.969 | 200 |
| DW02 + RE75² | 0.001 | 2,116.348 | 2,645.166 | 3,794.466 | 200 |
| DW02 + RE75² | 0.0001 | 3,073.829 | 4,368.811 | 5,211.110 | 200 |
| DW02 + RE75² | 0.00001 | 3,866.677 | 4,719.098 | 7,009.510 | 200 |
| DW02 + RE75² | Gaussian | 985.531 | — | 958.180 | 200 |
| DW99 | Nearest | 1,155.226 | — | 1,331.294 | 200 |
| DW99 | 0.001 | 2,168.502 | 2,736.519 | 3,079.824 | 200 |
| DW99 | 0.0001 | 3,230.684 | 4,251.693 | 4,850.874 | 200 |
| DW99 | 0.00001 | 3,525.137 | 4,601.482 | 5,608.927 | 199 |
| DW99 | Gaussian | 897.557 | — | 808.339 | 200 |
| DW99 | Strata | 1,128.814 | — | 1,276.237 | 200 |

## Evidence and limits

The [checker](check_bootstrap.py) regenerates Xoshiro256++ with SplitMix64
and rejection sampling in Python. It compares every ordered index against
the JSON output for each design. The [R reference](bootstrap_reference.R)
reads the raw data, uses separately scaled Fisher scoring with a bound on
changes in the logit index and a likelihood search, and constructs dense
treated-by-control weight matrices. Original block IDs come from the
[score reference](score_reference.R). The checks cover 603 logit fits,
8,025 original probabilities, 3,417 matching records, 5,226 differences,
all 26 distribution summaries and their text displays. Every count must
agree. The absolute bound of 1e-9 for coefficients and log likelihood
allows for solver termination and CSV precision. Comparing probabilities
uses relative 1e-9. The 5e-8 dollar bound covers propagation through the
Gaussian weights and summation order. The largest observed difference was
1.40e-8 dollars or less. Ratios use 1e-10 absolute.

The log omits the historical draw indices. Its 17 requests for 200
replications led to 3,398 usable comparisons. Two narrow-radius rows report
199. The log gives no basis for attributing either loss to a specific
record. The checker verifies the rounded ratio and the historical normal
reference endpoints against the displayed estimate plus or minus
`qt(.975, usable - 1)` times its SE, allowing half a printed place for each
input and output. It checks the labels and ordering of the printed
percentile and bias-corrected endpoints. The historical biases, SEs and
empirical quantiles cannot be regenerated from the log alone.

Fourteen compact bootstrap point estimates agree directly at displayed
precision. DW02 and DW02 + RE75² at radius 0.001 differ in their last digit
even between the two historical displays. The extra specification at
0.00001 also differs from the native value in its last digit. DW99
stratification retains the [source count discrepancy](matching.md).
These differences stay visible. [Failure and state checks](../../tests/mma25_score_balance.rs)
and [two-group numerical controls](../../crates/tabdat-stats/src/matching/bootstrap.rs)
cover invalid inputs, an unidentified resample, duplicate people,
reselected support and unchanged fitted models.
