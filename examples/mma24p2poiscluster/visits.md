# Why the number of people reporting zero pharmacy visits changes

Table 24.5 (MMA, 2005, p. 852) gives 20,639 zeros. The
[authors' Stata log](https://cameron.econ.ucdavis.edu/mmabook/mma24p2poiscluster.txt)
gives 20,668. The physical position of **one wholly missing record** explains
the difference arithmetically. In the
[original DTA](https://cameron.econ.ucdavis.edu/mmabook/vietnam_ex2.dta),
row 27,734 separates 27,733 complete records from 32 more complete records.

| Pharmacy visits | Before the blank | After the blank | All observed |
| --- | ---: | ---: | ---: |
| 0 | 20,639 | 29 | 20,668 |
| 1 | 3,827 | 2 | 3,829 |
| 2 | 1,716 | 0 | 1,716 |
| 3 | 776 | 1 | 777 |
| 4–9 | 660 | 0 | 660 |
| 10 or more | 115 | 0 | 115 |
| Total | 27,733 | 32 | 27,765 |

All eleven printed counts, including each count from 4 through 9, match the
first segment exactly. The final 32 records account for **every** difference
with the [full frequency report](individual_distributions.md). This comparison
cannot establish how the book sample was originally assembled. Keep every
observed person for the [companion analysis](README.md).

In the first segment 7,094 people (25.58%) have at least one visit. The
fraction with at most three is 97.21%, above the approximate 95% in the
surrounding text. The printed fractions add to 0.997. Rounding the counts
divided by 27,733 to three places gives 0.138, 0.002 and 0.001 for one,
seven and eight visits. The corresponding printed fractions agree with
truncation at those three cells. The other eight agree with rounding.

## Run from the repository root

```sh
set -eu
cargo build --locked --release -p tabdat-explore-rs
p="$PWD/examples/mma24p2poiscluster"
bin="$PWD/target/release/tabdat-explore-rs"
work=$(mktemp -d)
echo "$work"
cd "$work"
base=https://cameron.econ.ucdavis.edu/mmabook
curl -fsSL "$base/vietnam_ex2.dta" -o vietnam_ex2.dta
"$bin" --json -f "$p/visit_counts.td" > visits.jsonl
cat visit_groups.csv
```

[Source preparation](individual_source.td) preserves file order, checks the
single internal break, complete records, integer counts and commune keys,
and retains `lnhhinc` under the [program's name
`LNHHEXP`](https://cameron.econ.ucdavis.edu/mmabook/mma24p2poiscluster.do).
`source_row` is a position in this file. [The report](visit_counts.td)
exports those positions, the segment and both forms of the count to
`visit_positions.csv`. A blank stays missing. In `visit_groups.csv` group 10
contains all counts of at least ten. Each distribution uses its own observed
denominator. Empty cells have zero counts. The script ends on `individuals`.
Use a new folder for each run. An existing file stops the export and earlier
successful exports remain.

## Independent check

In the same shell, use R (tested with 4.6.2), `foreign` and `jsonlite`.

```sh
curl -fsSL "$base/mma24p2poiscluster.txt" -o mma24p2poiscluster.txt
Rscript "$p/check_visits.R" vietnam_ex2.dta mma24p2poiscluster.txt visits.jsonl
```

[The checker](check_visits.R) pins the two inputs by SHA-256, reads the DTA
independently and checks all 27,766 positions, the 22 ungrouped counts and
printed percentages in the log, the two exports, segment summaries and JSON
preview. Positions, missingness and counts must agree exactly. For unit-scale
ratios an absolute tolerance of 1e-14 covers binary64 division and decimal
conversion. Log percentages allow half a unit of their last printed digit.
[Small fixtures](../../tests/mma24_visit_counts.rs) exercise absent levels,
the upper tail, invalid records, missing or ambiguous breaks, both interfaces
and output collisions.
