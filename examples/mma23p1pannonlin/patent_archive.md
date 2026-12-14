# Save and reopen the patent panel

This example follows lines 93–154 of the [Chapter 23 program](inventory.md#pinned-publisher-sources).
It keeps the source's column names, two-digit years and single-precision
storage. Use the [full-decade analysis](decade_preparation.md) for calendar
years and double precision. Those files remain the inputs to the
[five-estimator comparison](patent_table.md).

## Run the archive

Build from the repository root. Use a fresh output directory. The converter
and the save step refuse an existing destination. The source files remain
outside the checkout.

```sh
set -e
cargo build --locked --release -p tabdat-explore-rs
exe="$PWD/target/release/tabdat-explore-rs"
p="$PWD/examples/mma23p1pannonlin"
work=$(mktemp -d)
base=https://cameron.econ.ucdavis.edu/mmabook
curl -fsSL "$base/patr7079.asc" -o "$work/patr7079.asc"
curl -fsSL "$base/mma23p1pannonlin.txt" -o "$work/mma23p1pannonlin.txt"
sh "$p/prepare.sh" "$work/patr7079.asc" "$work/patents_wide.csv" --wide
(cd "$work" && "$exe" --json -f "$p/patent_archive.td" > report.jsonl)
(cd "$work" && "$exe" --text -c 'use patr7079.dta' -c 'label list' \
  -c 'keep if year >= 75' -c 'summarize year PAT LOGR LOGRL5')
printf '%s\n' "$work/patr7079.dta"
```

The [script](patent_archive.td) accepts 2 to 346 complete firms for
the example and its small controls. The source audit requires the
[pinned files](inventory.md#pinned-publisher-sources) and all 346 firms.

| Step | Rows × columns | What to check |
| --- | --- | --- |
| Wide records | 346 × 26 | Read 25 free-format tokens per firm. Append the record number as `id`. Ten firms have a missing industry code. |
| Annual records | 3,460 × 9 | `reshape long` pairs log R&D and patents by suffix. The temporary underscore names follow the installed reshape syntax. Restore `year` to a byte between 70 and 79. |
| Derived columns | 3,460 × 22 | Use 0.5 for zero patents only in `NEWPAT` and its logarithm. Retain the counts, indicators, R&D levels, five lag columns and four year effects. |
| Saved file | 3,460 × 21 | Drop `NEWPAT`. Save and reload `patr7079.dta`, check the keys, inspect labels and run `summarize` and `xtsum, i(id)`. |
| Analysis window | 1,730 × 21 | Apply `year >= 75` to the reloaded data. Every remaining row has five prior annual R&D values. The saved file retains all ten years. |

The fifth lag first becomes available in 1975. Filtering the data before
creating it would remove the entire earlier history. The industry code
`ARDSSIC` contributes 3,360 observations in 336 firms. Its missing values
leave the other summaries unchanged.

## Check the source independently

From the same shell, run the [optional checker](check_patent_archive.R)
with R 4.6, `jsonlite` and `readstata13`.

```sh
Rscript --vanilla "$p/check_patent_archive.R" "$work/patr7079.asc" \
  "$work/mma23p1pannonlin.txt" "$work"
```

The checker verifies the two source hashes. It indexes the raw tokens
by firm and year, rounds through four-byte storage at each source step,
and builds all lag references directly from the ten original R&D entries.
The independent reader checks the 72,660 cells including missing positions
exactly, along with column order, 20 float columns, one byte column and
11 variable labels. All three historical descriptions, four ordered
native schemas and 78 variable summaries agree. After reloading, all
21 overall, between and within reports agree with the independent calculation.
Counts are exact. Means, sample standard deviations and extrema use
`1e-10 + 1e-12 × |reference|` for floating-point summation order.
The original log is checked separately at half a printed decimal unit
plus a rounding allowance of one millionth of that unit.

[Offline tests](../../tests/mma23_patent_archive.rs) exercise a synthetic
40-firm input, a split record, missing industry code, early lag boundaries,
both batch modes and refused overwrites. Invalid records, inexact patent
counts for this layout, reordered identifiers and implausible R&D inputs
fail before publishing a new archive.

The archive uses [Stata release 118](../../docs/reference/command-results.md#saving-stata-files).
The checks concern analytical values and labels. Historical file bytes,
timestamps, display formats and saved time-series declarations are outside
the scope. Use `panel id year` after loading to declare the calendar.
