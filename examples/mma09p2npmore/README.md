# Chapter 9 nonparametric regression and finite differences

Figures 9.5–9.7 use the 100 archived synthetic responses at the design points
`x = 1,...,100`. The TabDat script fits the curves, exports all their values,
and renders the three comparisons as SVG.

Run from the repository root. The AWK step only adds a row key and CSV
delimiters to the archived data.

```sh
cargo build --locked --bin tabdat-explore-rs
smoothing_repo=$PWD
smoothing_output=$(mktemp -d)
cp examples/mma09p2npmore/smoothing.td "$smoothing_output/"
(
  cd "$smoothing_output" &&
    curl -fLO https://cameron.econ.ucdavis.edu/mmabook/mma09p2npmore.asc &&
    awk 'BEGIN {print "source_row,y,x"} {
      if (NF != 2) exit 1
      sub(/\r$/, "", $2)
      print NR "," $1 "," $2
    }' mma09p2npmore.asc > sample.csv &&
    "$smoothing_repo/target/debug/tabdat-explore-rs" --text -f smoothing.td
)
printf '%s\n' "$smoothing_output"
```

- `moving_averages.svg` overlays centered 5- and 25-row running means and
  linear OLS on the observed responses. Windows shrink at the ends. The
  CSV also includes both window counts and a rectangular kernel that
  includes observations at distance at most 12. On this equally spaced
  design the kernel returns the same curve as the 25-row running mean.
- `lowess_fit.svg` shows the span-0.25 LOWESS and cubic OLS fits. LOWESS
  uses a centered local linear fit with tricube weights. The neighborhood
  has radius 12 rows before trimming. The largest distance receives the
  small positive weight implied by the 1.0001 radius multiplier.
- `derivatives.svg` compares backward differences of both curves, divided
  by the step in `x`. The first row has no predecessor, so the two
  difference columns start with a blank and the plot starts at `x = 2`.

`smoothing.csv` holds all 100 input pairs in source order, with one column
for each curve and each difference. The script uses all observations and
rejects incomplete or nonfinite data and duplicate keys before publishing
the analysis. Each run uses a fresh output directory.

To run the reference audit, put the three author files linked below in one
directory and use a new audit output path.

```sh
python3 examples/mma09p2npmore/verify_smoothing.py \
  target/debug/tabdat-explore-rs author-files smoothing-audit
```

The base R comparison matches the 100 source pairs and all numeric columns.
The largest absolute curve difference was `5.69e-13`. Small differences
from Stata's printed diagnostics reflect finite precision in the archived
responses and Stata's generated columns. The plots reproduce the
underlying comparisons with TabDat's SVG layout.

[Author program](https://cameron.econ.ucdavis.edu/mmabook/mma09p2npmore.do) ·
[Original sample](https://cameron.econ.ucdavis.edu/mmabook/mma09p2npmore.asc) ·
[Historical log](https://cameron.econ.ucdavis.edu/mmabook/mma09p2npmore.txt)
