# Chapter 9 four-kernel density comparison

Figure 9.4 compares Epanechnikov, Gaussian, biweight and rectangular
density estimates on the same 177 log wages used in Figures 9.1–9.3.
The script uses the shared PSID preparation and the archived bandwidth
formulas. The kernel widths are obtained by multiplying
`1.3643 × min(sample SD, IQR/1.349) / N^0.2` by `1.7188`, `0.7764`,
`2.0362` and `0.5 × 1.3510`, respectively. Quantiles use linear interpolation.

`psid_kernels.csv` reports all four widths and densities on a common
512-point grid. The grid extends beyond the sample extrema by six
Gaussian bandwidths or the largest compact support, whichever is
greater. Each kernel already integrates to one. The sample of ordinates
leaves the rectangular discontinuities and the Gaussian tails in their
original scales. In the SVG, Epanechnikov evaluations appear as points
and the other three kernels as lines.

Use the original fixed-width file and a fresh directory as in the
[Figure 9.1 workflow](histogram.md), then run `kernels.td` using
`tabdat --text -f`. To reproduce the independent comparison, put the
three author files in one directory and run from the repository root.

```sh
cargo build --locked --bin tabdat-explore-rs
python3 examples/mma09p1np/verify_kernels.py \
  target/debug/tabdat-explore-rs author-files kernel-audit
```

Base R reconstructs the raw-data cohort and evaluates the kernels
directly. The audit checks all 2,048 ordinates, the four archived
bandwidth displays and the SVG series. The maximum absolute difference
against R was `1.78e-15`. The small bandwidth differences in the
archived log reflect the historical generated-float wages. Text and JSON
runs produce identical CSV and SVG files.

[Original PSID sample](https://cameron.econ.ucdavis.edu/mmabook/psidf3050.dat) ·
[Author program](https://cameron.econ.ucdavis.edu/mmabook/mma09p1np.do) ·
[Historical log](https://cameron.econ.ucdavis.edu/mmabook/mma09p1np.txt) ·
[Stata kernel formulas](https://www.stata.com/manuals/rkdensity.pdf#page=9)
