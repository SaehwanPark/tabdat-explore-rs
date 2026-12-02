# Chapter 9 log-wage histogram

Figure 9.1 uses 20 equal-width bins on a density scale. The script retains
the 177 eligible positive earners of age 36 from the original 4,856
PSID rows. It applies the same education selection, earnings cap and
hourly wage calculation as the [density workflow](README.md).

Build the binary in the repository and run the workflow from a fresh
analysis directory containing the original fixed-width file.

```sh
histogram_repo=/absolute/path/to/tabdat-explore-rs
python3 "$histogram_repo/examples/mma09p1np/prepare.py" psidf3050.dat psid.csv
"$histogram_repo/target/debug/tabdat-explore-rs" --text \
  -f "$histogram_repo/examples/mma09p1np/histogram.td"
```

The histogram SVG is `psid_histogram.svg`. The terminal reports the
numeric interval, count and density for every bin. The first edge is the
smallest log hourly wage and the rightmost edge is the largest. A value
on an interior edge enters the upper bin. The density heights are counts
divided by the sample size and realized bin width.

Put the three author files linked below in one directory and run the
following from the repository root with a fresh output path.

```sh
cargo build --locked --bin tabdat-explore-rs
python3 examples/mma09p1np/verify_histogram.py \
  target/debug/tabdat-explore-rs author-files histogram-audit
```

Independent R calculations from the raw fixed-width data validate the 20
counts and all edges and densities. The audit also checks unit total area,
SVG bar positions and heights and the archived program's bin count. The
rendering uses TabDat's SVG layout and double-precision log wages.

[Original PSID sample](https://cameron.econ.ucdavis.edu/mmabook/psidf3050.dat) ·
[Author program](https://cameron.econ.ucdavis.edu/mmabook/mma09p1np.do) ·
[Historical log](https://cameron.econ.ucdavis.edu/mmabook/mma09p1np.txt)
