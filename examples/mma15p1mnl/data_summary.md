# Fishing-mode data summaries for Table 15.1

`data_summary.td` reproduces the data-summary block for Table 15.1 on p. 492 of
Cameron and Trivedi (2005). It reads the original 1,182 fishing decisions in
source order. The report shows monthly income in thousands, four prices, four
catch rates and four chosen-mode indicators. For each variable it gives
count, mean, sample standard deviation, minimum and maximum, pooled and
within the observed chosen mode. Group counts are 134 beach, 178 pier,
418 private boat and 452 charter boat.

The summaries use the authors' Stata 8 storage conventions. Each source field
is read as binary32 for this report. The income field is divided by 1,000 in
double precision and rounded once more to binary32. TabDat aggregates the
stored values in double precision. The output uses mode code 0 for the pooled
sample and codes 1–4 for the observed modes. Variables follow the author
program order within each group.

## Run and check

Run from the repository root. The input and author log are downloaded into a
fresh directory. The script creates one summary table and one CSV export.

```sh
(
set -eu
cargo build --locked --bin tabdat-explore-rs
repo="$PWD"
work="$(mktemp -d)"
printf 'Work directory: %s\n' "$work"
cd "$work"
curl -fsSLO https://cameron.econ.ucdavis.edu/mmabook/Nldata.asc
curl -fsSLO https://cameron.econ.ucdavis.edu/mmabook/mma15p1mnl.txt
printf '%s  Nldata.asc\n' \
  1fb6f7d5abaf790d4df2c6a13a499ca42c0db4f950d941ba92565c30b4ab6c22 | shasum -a 256 -c -
awk -f "$repo/examples/mma14p1binary/nldata_to_csv.awk" Nldata.asc > Nldata.csv.tmp
mv Nldata.csv.tmp Nldata.csv
"$repo/target/debug/tabdat-explore-rs" --json \
  -c "run \"$repo/examples/mma15p1mnl/data_summary.td\"" > data_summary.jsonl
python3 "$repo/examples/mma15p1mnl/check_data_summary.py" "$PWD"
)
```

Use `--text` in a fresh working directory to view all 65 rows in the terminal.
`fishing_data_summary.csv` is the export destination. TabDat preserves any
file already at that path.

The verifier checks the source and log checksums, all 18,912 source values and
their row identities, and 325 summary quantities against Python's independent
`statistics` module. The maximum absolute numerical difference was 7.11e-14.
All 65 rows also agree with the [author log](https://cameron.econ.ucdavis.edu/mmabook/mma15p1mnl.txt)
within half a unit of its last displayed digit. The largest difference was
0.4964 of one displayed unit. The `ydiv100` token in the [author program](https://cameron.econ.ucdavis.edu/mmabook/mma15p1mnl.do)
is a Stata abbreviation of the generated `ydiv1000` column.
