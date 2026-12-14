# Exact periods on declared panels

Use `panel id year` with the original observations. `xtdata` joins each
row to the same unit at exactly t−k for a lag or difference and t+k for
a lead. Rows can be interleaved or sorted in either direction. Gaps are
preserved and no operation changes the number or order of rows.

| Command | New column | Value at time t |
| --- | --- | --- |
| `xtdata x, lag(1)` | `x_lag1` | x at t−1 |
| `xtdata x, lead(2)` | `x_lead2` | x at t+2 |
| `xtdata x, diff(3)` | `x_diff3` | x at t minus x at t−3 |

A shift uses the neighbor even if the current value is missing. Differences
require both endpoints. For periods 1, 3 and 4, `lag(1)` at 3 gives NULL
and `diff(2)` at 3 uses periods 3 and 1. The latter is a single change over
two periods. Only the requested endpoints matter. No interpolation or
calendar conversion occurs. The distance k is a positive integer at most
4,294,967,295 in units of the time key.

The unit key stays in DuckDB's native type. Time must be numeric, integral
and fit signed 64 bits. For FLOAT and DOUBLE it must have magnitude below
2^24 and 2^53 respectively for exact adjacent periods. Key arithmetic is
widened before adding or subtracting k. Lags and leads keep their original
numeric type. Differences are DOUBLE, with close integer and decimal
values subtracted before conversion. A missing neighbor yields NULL.
An invalid time, name collision or nonfinite result rejects the entire
command. Filtering before a shift changes which endpoints are available.

## Table 21.2 using first differences

[calendar.td](calendar.td) fits log hours changes on log wage changes
and an intercept, as in the [existing first-difference analysis](first_difference.td).
Starting from all 5,320 person-years preserves the 532 first observations
in the exported table. Each has a missing one-period change. The finite
estimation sample consists of the same 4,788 consecutive pairs as in the
explicit SQL workflow. The [MOM source and author audit](README.md#reproduce)
document the source checksum and the published float32 distinction.

```sh
source_dir=/absolute/path/to/author-files
ex="$PWD/examples/mma21p1panel"
app="$PWD/target/debug/tabdat-explore-rs"
cargo build --locked -p tabdat-explore-rs
cd "$(mktemp -d)"
sh "$ex/prepare.sh" "$source_dir/MOM.dat" MOM.csv
"$app" --json -f "$ex/calendar.td" > events
Rscript "$ex/reference.R" "$source_dir/MOM.dat" ref
python3 -B "$ex/check_calendar.py" "$source_dir/MOM.dat" ref
```

The slope is 0.108985. Standard errors are 0.021335 under homoskedastic
independent errors, 0.068851 with HC1 and 0.083727 with CR1 by person.
Changes for the same person share underlying observations. The third
estimate allows dependence within persons and assumes independent people.
Its two-sided test of zero slope gives p = 0.193591 on 531 degrees of
freedom. This association alone does not establish a wage response.

[The checker](check_calendar.py) uses raw person-year lookups and the
[original R 4.6.2 and sandwich 3.1-1 reference](reference.R).
It compares 90 scalar results across the three covariance choices,
including all covariance entries, tests and contrasts. The nine shifted
or differenced columns and two prediction columns give 51,604 numeric
values (maximum absolute discrepancy 9.33e−15) and 6,916 exact NULL
locations. The earlier fixed tolerances of 1e−9 absolute and 1e−8 relative
for nonzero p-values allow for independent QR, accumulation and tail
algorithms. Zero reference tails must stay zero.

## Chapter 23 patent history

[calendar_lags.td](../mma23p1pannonlin/calendar_lags.td) covers lines
126–137 of `mma23p1pannonlin.do`. Compute lagged log R&D for k = 1 through
5 on 1970–1979, then keep 1975–1979 for analysis. The 1975 observation
needs 1970 for its fifth lag. See the [full preparation and source](../mma23p1pannonlin/decade_preparation.md).

```sh
source_dir=/absolute/path/to/author-files
ex="$PWD/examples/mma23p1pannonlin"
app="$PWD/target/debug/tabdat-explore-rs"
cargo build --locked -p tabdat-explore-rs
cd "$(mktemp -d)"
sh "$ex/prepare.sh" "$source_dir/patr7079.asc" patents_decade.csv --full-decade
"$app" --json -f "$ex/calendar_lags.td" > events
Rscript "$ex/decade_preparation_reference.R" "$source_dir/patr7079.asc" ref
python3 -B "$ex/check_calendar_lags.py" ref
```

[The lag check](../mma23p1pannonlin/check_calendar_lags.py) compares
all five lags with [direct indexing of raw R&D histories](../mma23p1pannonlin/decade_preparation_reference.R).
The 3,460 rows have 17,300 lag cells and exactly 5,190 early-period
missing values. The 1,730 selected rows have all 8,650 lag values.
All observed lag values agree exactly. The analysis keeps the source
firm ordinal as the identifier. This checks preparation only. The author
models with an empty extra-regressor list still omit the lags.

The R and Python steps above are optional development checks. Both
analyses also run with `--text` and produce identical CSV exports in
fresh directories. Tests cover [order, filtering and invalid times](../../crates/tabdat-runtime/tests/xtdata_contract.rs)
and [wide keys and numeric types](../../crates/tabdat-data/src/panel.rs).
