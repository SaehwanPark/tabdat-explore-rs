# RAND doctor visits before fitting a count model

Use [visits.td](visits.td) for Tables 20.3 and 20.4 on p. 672. It reads the
[original Stata file](https://cameron.econ.ucdavis.edu/mmabook/randdata.dta)
directly. The [authors' program](https://cameron.econ.ucdavis.edu/mmabook/mma20p1count.do)
uses all five years and excludes four missing education values. The
[log](https://cameron.econ.ucdavis.edu/mmabook/mma20p1count.txt) and
[July 2007 corrections to p. 672](https://cameron.econ.ucdavis.edu/mmabook/mmacorrections.html)
provide separate comparisons with the first printing.

From the repository root, run the first block to produce the tables. The
second block is an optional development check in the same shell.

```sh
set -eu
cargo build --release --locked -p tabdat-explore-rs
p="$PWD/examples/mma20p1count"
bin="$PWD/target/release/tabdat-explore-rs"
work=$(mktemp -d)
echo "$work"
cd "$work"
curl -fsSL https://cameron.econ.ucdavis.edu/mmabook/randdata.dta -o randdata.dta
"$bin" --json -f "$p/visits.td" > results.jsonl
```

```sh
for f in mma20p1count.asc mma20p1count.txt
do
  curl -fsSL "https://cameron.econ.ucdavis.edu/mmabook/$f" -o "$f"
done
python3 "$p/check_visits.py" . .
```

Use `--text` in another fresh directory to read the results in the terminal.
The exports are the same for both modes. An existing destination stops the
script and preserves earlier files.

## Which observations count?

`visit_sample.csv` records the original position, person, study year and 18
analysis fields. Positions 9,746, 10,153, 10,400 and 10,859 have missing
`educdec`. The 20,186 retained observations come from 5,908 people. Each
person-year has equal weight, so someone present for five years contributes
five times as much as someone present for one year. The reported standard
deviations use denominator 20,185. For person-clustered inference see
[the separate regression example](mean_intervals.md).

## What does the last percentage include?

In `visit_frequencies.csv`, all 59 observed counts match the log, including
their percentages and cumulative percentages. There were 57,746 contacts and
6,308 observations with zero visits. Round directly from the unrounded shares.
For instance, the zero share is 31.24938%, which rounds to 31.2% at one decimal.
All 17 printed percentages for 0 through 16 and the maximum of 77 agree.

`visit_tail.csv` keeps the two cutoffs separate. The 22 observations with
exactly 21 contacts account for the difference.

| Condition | Person-years | Percent | One decimal |
| --- | ---: | ---: | ---: |
| More than 21 | 183 | 0.906569 | 0.9 |
| At least 21 | 205 | 1.015555 | 1.0 |

The printed value matches the inclusive calculation. The printed inequality
is strict. Both calculations use the same denominator.

## Reading the variables

`visit_statistics.csv` follows Table 20.4 order. All 36 means and sample
standard deviations match the log to its displayed precision. The original
edition agrees on 29 of 36 cells. The authors corrected both moments of
three variables, bringing the tally to 35 of 36.

| Field | Meaning in this calculation | Mean | SD |
| --- | --- | ---: | ---: |
| LC | Supplied log cost share `logc` | 2.384 | 2.042 |
| IDP | Individual deductible plan indicator `idp` | 0.260 | 0.439 |
| FMDE | Supplied expenditure limit transformation `fmde` | 4.030 | 3.471 |
| CHILD | Age below 18 | 0.401 | 0.490 |

`CHILD` equals the strict age test on every row. The exact fraction is
8,103 / 20,186 = 0.4014168. The book shows 0.402. Its origin remains unknown.
Rebuilding `LC` as `ln(1 + coins)` changes 4,854 observations by more than
1e-6. In 3,779 observations `IDP` is one and `FMDE` is nonzero. Keep the
provided columns when comparing with the companion regressions.

- `MDU` counts physician visits. `LPI`, `LINC` and `LFAM` are the recorded
  log transformations of the incentive, family income and family size.
- `AGE` uses years including fractions. `FEMALE` and `CHILD` are indicators
  and `FEMCHILD` is their product. `EDUCDEC` records years of schooling of
  the decision maker.
- The race measure `BLACK` and limitation measure `PHYSLIM` contain 251
  and 1,052 fractional entries respectively. Preserve them. The chronic
  disease measure `NDISEASE` also has fractions. Its DTA mean is
  11.244499876, which rounds to 11.244. The rounded ASCII export changes
  the mean to 11.244500759 and the three-decimal display to 11.245.
- `HLTHG`, `HLTHF` and `HLTHP` indicate good, fair and poor health.
  The reference group has all three indicators zero.

## Independent checks

[The R calculation](visits_reference.R) uses `foreign::read.dta`, checks
the four omitted positions and the ASCII projection and exports binary
doubles for an exact comparison of all 423,906 retained cells.
[The Python checker](check_visits.py) pins all three downloads, checks JSON
against CSV, compares 351 statistics with R, parses the log and tests both
printed table fingerprints with the stated exceptions. Integer counts must
match exactly. Other summary differences allow `2e-12 * max(1, abs(reference))`
for summation order and R text serialization. The maximum observed absolute
difference was 2.1e-13. Neither language is needed to run the analysis.

[Offline CLI tests](../../tests/mma20_visit_summaries.rs) substitute a small
CSV input and exercise boundary counts, age 18, missing education, fractional
values, duplicate keys, invalid indicators and an occupied output file.
