# Why does the training estimate change?

Table 25.4 on p. 891 reports **$995** for the last row. The revised
[author log](https://cameron.econ.ucdavis.edu/mmabook/mma25p1treatment.txt)
reports **$1,562.7274**. The [program](https://cameron.econ.ucdavis.edu/mmabook/mma25p1treatment.do)
mentions the reversal of two unemployment indicators. Reconstructing both
score designs and both outcome calculations shows a second difference.

| Flags in the assignment logit | Treated in range | Controls in range | Treated used | Group differences | Adjusted regressions |
| --- | ---: | ---: | ---: | ---: | ---: |
| As supplied | 177 | 1,067 | 177 | $1,002.43 | **$994.98** |
| Corrected | 179 | 1,146 | 166 | **$1,562.73** | $2,703.26 |

The original coding gives the exclusions on p. 893. Combining it with the
program's named controls gives 994.9834705, which rounds to the book's
value. The unadjusted rule described there gives 1,002.4331866. In the
revised log, the assignment to `XLIST` is part of a continued comment.
All nine supported contrasts agree with unadjusted means. The exact code
used for the book is unknown. Agreement at whole-dollar precision alone
cannot identify it.

## Run

Use the original [NSW/PSID data](https://cameron.econ.ucdavis.edu/mmabook/nswpsid.da1)
from a fresh directory. From the repository root run the following.

```sh
set -eu
cargo build --locked --release -p tabdat-explore-rs
p="$PWD/examples/mma25p1treatment"
bin="$PWD/target/release/tabdat-explore-rs"
work=$(mktemp -d)
echo "$work"
cd "$work"
base=https://cameron.econ.ucdavis.edu/mmabook
curl -fsSL "$base/nswpsid.da1" -o nswpsid.da1
python3 -B "$p/prepare.py" nswpsid.da1 nswpsid.csv
"$bin" --json -f "$p/training.td" > results.jsonl
cat training_totals.csv
```

[Preparation](prepare.py) verifies the source hash. [The analysis](training.td)
runs in TabDat. Use `--text` in a separate directory for the six-model
comparison. Earlier exports remain if a later file exists.

## What each standard error means

Read the third `EstimateTableResult` and the six `LincomResult` records
for coefficient comparisons. Outcomes are real earnings in 1982 dollars.

| Comparison | Estimate | Row HC1 SE | Person-clustered SE |
| --- | ---: | ---: | ---: |
| 1978 difference | −15,204.776 | 655.914 | |
| 1978 adjusted difference | 217.944 | 767.881 | |
| 1978 minus 1975 for trainees | 4,817.090 | 624.974 | 609.246 |
| Difference in changes | 2,326.505 | 748.502 | 644.752 |

All four HC1 SEs agree with the printed integers. The first three point
estimates also round to the book. The last rounds to 2,327 in the log.
The book gives 2,326. The [cross-sectional fits](comparison.td) use
one observation per person. The [two-period fits](paired.td) use the
same people twice. Row HC1 applies `N/(N−K)` with a t reference on
`N−K` DF. Its independence assumption ignores pairing. The sensitivity
fits aggregate scores within person, apply `G/(G−1) × (N−1)/(N−K)` and
use `G−1` DF for `G` people. The respective samples have 185 and 2,675
people. See `treatment_predictions.csv` and `paired_predictions.csv`
for the original and stacked keys, earnings and fits.

## How the last row is constructed

1. [Fit both scores](score_codings.td) on all 2,675 people. The interaction
   with the Black indicator uses either the supplied U74 or a flag for
   zero earnings in 1974. See [group means and support](earnings.md) for the
   full logit and the `group_means.csv` and `support.csv` exports.
2. Intersect the treated and control score ranges inclusively. Within each
   coding, form ten equal-width probability intervals open on the left and
   closed on the right. Keep excluded rows in `training_members.csv`.
3. [Compute both contrasts](training_cells.td) within each supported bin.
   Adjust for a constant, age, squared age, education, fewer than twelve
   years of schooling, Black and Hispanic indicators and earnings in
   1974 and 1975. Regress treatment on these controls. For residual `v`,
   the adjusted coefficient is `sum(v × RE78) / sum(v²)`. The auxiliary
   fits serve only to partial out controls. Predictions from other cells
   never enter the sums.
4. The script checks each omitted column before fitting. In supported bins
   7–10 the two race indicators sum to a constant. In corrected bin 4 the
   Hispanic indicator is constant. Original bin 10 has constant no-degree
   and both earnings controls. Corrected bin 10 has constant 1974 earnings.
   Altered support, an unexpected dependence, or a residual sum of squares
   at most `1e-12` times the treated count stops the comparison.
5. Read `training_bins.csv` for the estimates and weights. In corrected
   bin 9, all 13 observations are treated. Both contrasts are missing and
   its weight is zero. Each supported bin receives its share of the remaining
   trainees, including any bin with an estimated contrast of zero. The
   corrected top bin alone gets 79/166 of the weight and has seven controls.

`training_totals.csv` leaves the stratified SE empty. The source reports
none. Estimated boundaries, changing membership and sparse cells make
fixed-bin uncertainty inadequate. The participants and comparison group
come from different sources. These estimates alone establish neither
exchangeability nor parallel trends. They do not identify the effect for
all trainees. See the [experimental benchmark](../mma25p3extra/README.md).

## Verify

Continue in the same shell with R and `jsonlite` available for development.

```sh
curl -fsSL "$base/mma25p1treatment.txt" -o mma25p1treatment.txt
Rscript "$p/training_reference.R" . .
```

[R 4.6.2](training_reference.R) compares 19,432 values including the six
models' covariance matrices, coefficient tests, treatment intervals and
predictions, both logit information matrices, every score and every supported
residual. It verifies membership by key, estimates the outcome directly with
all controls and requires treatment to increase rank in each of 19 bins.
Storing earnings as binary32 separately verifies the ten historical estimates,
including the unsupported bin's printed zero. The largest scaled error was
3.27e-10. Allow 1e-9 at unit or relative scale for QR and accumulation order,
1e-7 relative for probabilities and 1e-10 scaled for historical contrasts.
Text and JSON give identical CSVs.

[Offline tests](../../tests/mma25_training_comparisons.rs) check known
effects, a genuine zero, failed rank and support conditions, invalid keys and
file collisions. The [earnings checks](earnings.md) additionally pin the
author program and log and verify the shared score workflow.
