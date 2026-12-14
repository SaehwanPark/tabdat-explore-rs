# Which Vietnam summaries can be recovered?

MMA Table 24.3 (2005, p. 850) combines two levels of observation.
[Compare four samples](summary_comparison.td) and keep the original
measurements beside the alternative definitions. These are unweighted
descriptions. The two files of households line up with each other. There is
no link here between individual people and households.

## Reproduce from the repository root

```sh
set -eu
cargo build --locked --release -p tabdat-explore-rs
h="$PWD/examples/mma24p1olscluster"
bin="$PWD/target/release/tabdat-explore-rs"
work=$(mktemp -d)
echo "$work"
cd "$work"
base=https://cameron.econ.ucdavis.edu/mmabook
for f in vietnam_ex1.dta qreg0902.dta vietnam_ex2.dta
do
  curl -fsSL "$base/$f" -o "$f"
done
"$bin" --json -f "$h/summary_comparison.td" > summary.jsonl
cat source_moments.csv
```

Each row gives the group, sample, variable, available count, mean, sample
standard deviation, minimum and maximum. A singleton has missing SD.
`household_positions.csv` and `individual_positions.csv` preserve input order,
codes, missing values and derived columns. The final active table is
`source_moments`. Start each run in a clean folder. Existing exports are
protected and a late error can leave earlier exports in place.

## Household definitions

The [Chapter 24 file](https://cameron.econ.ucdavis.edu/mmabook/vietnam_ex1.dta)
contains `farm` and a diploma code. The
[Chapter 4 program](https://cameron.econ.ucdavis.edu/mmabook/mma04p2qreg.do)
uses [another file](https://cameron.econ.ucdavis.edu/mmabook/qreg0902.dta)
with `urban98` and `educyr98`. All **5,999** positions match on sex, age, farm,
household size and both logged expenditures, including missing values. Each
six-field combination occurs once. The script requires equal sizes, uniqueness
and exact agreement at every position before using either extra field.
`source_row` identifies a position in these files only.

The DTA label codes a female household head as 2 and a male head as 1.
The indicator `female` therefore subtracts one. Of the 1,730 urban households
190 are also farms. Two schooling values have fractional years. The
[regression program](https://cameron.econ.ucdavis.edu/mmabook/mma24p1olscluster.do)
keeps `sex` as 1 or 2 and uses `farm` and `comped98`. The preparation
[retains these codes](household_source.td).

| Variable | Available mean | Sample SD | Comparison with the book |
| --- | ---: | ---: | --- |
| Annual health expenditure, log | 6.3106 | 1.5931 | Both agree for 5,006 observed outcomes |
| Head's age | 48.0128 | 13.7702 | Both agree |
| Female head | 0.2707 | 0.4444 | Both agree after recoding |
| Household size | 4.7523 | 1.9543 | Book gives 4.73 and 1.96 |
| Urban | 0.2884 | 0.4530 | Both agree using Chapter 4 |
| Years of schooling | 7.0944 | 4.4161 | Mean agrees, SD rounds to 4.42 (printed 4.41) |
| Total expenditure, exp of log | 14,599.23 | 12,582.31 | Book gives 15,273 and 13,020 |

Every other household field uses 5,999 observations.
`observed_log` excludes 993 missing outcomes and retains both zeros on the
log scale. The restricted sample gives a household size of 4.8326 (SD 1.9526)
and expenditure of 14,893.51 (SD 12,745.44). Neither restriction accounts for
both discrepancies. See the [original program summaries](household_descriptives.md)
for the independent check against the Stata log.

## Individuals

The [individual file](https://cameron.econ.ucdavis.edu/mmabook/vietnam_ex2.dta)
has 27,765 observed people. The [source check](../mma24p2poiscluster/individual_source.td)
retains one empty row. `before_blank` restricts summaries to the first 27,733
people, the [sample matching the printed visit counts](../mma24p2poiscluster/visits.md).
Agreement with printed means and SDs is unchanged under that restriction.

| Variable | Available mean | Sample SD | Comparison with the book |
| --- | ---: | ---: | --- |
| Pharmacy visits | 0.5118 | 1.3134 | Both agree |
| Age as stored | 2.9775 | 0.9671 | Years are unverified |
| Sex code | 0.5111 | 0.4999 | Mean agrees, SD rounds to 0.50 |
| Married | 0.3989 | 0.4897 | Both agree |
| Diploma code | 3.3907 | 1.9312 | Book gives 3.38 and 1.94 |
| Illness count | 0.6220 | 0.8995 | Both agree |
| Injury indicator | 0.0097 | 0.0980 | Printed pair repeats illness |
| Illness days | 2.8040 | 5.4582 | Mean agrees, SD rounds to 5.46 |
| Limited activity days | 0.0657 | 1.1159 | Both printed values agree with truncation |
| Insurance | 0.1626 | 0.3690 | Both agree |

Exponentiating the stored age yields values within 0.000018 of integers
from 1 through 99. This diagnostic gives a mean of 27.8648 and SD of 20.0264,
far from the printed 29.7 and 9.67. The model uses the original age column.
For a binary injury indicator the sample SD is bounded by
`0.5 * sqrt(n / (n - 1))`, below 0.501 here. The printed 0.90 cannot describe
that variable on this sample.

Three individual measures remain unavailable in these files. Overall medical
expenditure, positive medical expenditure and its log cannot be inferred from
the household totals. The [individual program](https://cameron.econ.ucdavis.edu/mmabook/mma24p2poiscluster.do)
renames `lnhhinc` to `LNHHEXP`. Its [observed summary](../mma24p2poiscluster/individual_descriptives.md)
is separate from all three. The files cannot identify the historical definition
or sample behind the remaining discrepancies.

## Independent check

Continue in the same shell with R (tested with 4.6.2), `foreign` and `jsonlite`.

```sh
Rscript "$h/check_summary.R" summary.jsonl
```

[The checker](check_summary.R) pins all three binaries by SHA-256. It checks
six common fields directly in R, DTA labels, all records of both position
exports, the JSON diagnostics and all 46 rows of both the CSV and preview.
Keys, codes, counts, ordering and missingness are exact. Numerical bounds
scale by `max(1, abs(reference))`. Allow 4e-16 for decimal parsing of raw
continuous values, 4e-15 for exponentials and extrema, and 1e-12 for means
and SDs accumulated over up to 27,765 people. The distance to a rounded age
allows 4e-14 absolute for subtraction at ages up to 99. Printed comparisons
use half a unit at the displayed precision. The
[small fixtures](../../tests/mma24_summary_comparison.rs) exercise singleton
SDs, source mismatches, duplicate field combinations, invalid codes,
nonfinite transformations and both terminal modes.
