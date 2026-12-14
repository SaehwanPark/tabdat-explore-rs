# Halton and pseudorandom normal draws

Figure 12.1 (pp. 410–411) compares four samples from a bivariate normal
distribution. The [authors' figure index](https://cameron.econ.ucdavis.edu/mmabook/mmafigures.html)
lists the figure without a companion graphic or generating program. We can
identify the second panel's 100 locations from the printed axes. For the
three other panels this example specifies a reproducible comparison stream.

## Run the four panels

From the repository root, build once and use a fresh directory.

```sh
set -eu
cargo build --release --locked -p tabdat-explore-rs
p="$PWD/examples/mma12p3draws"
bin="$PWD/target/release/tabdat-explore-rs"
work=$(mktemp -d)
echo "$work"
cd "$work"
cp "$p/halton_design.csv" "$p/panels.html" .
"$bin" --text -f "$p/halton.td" > report.txt
cat coverage.csv
```

Open [panels.html](panels.html) **in the output directory** to compare
the four SVGs side by side. Select any plot to enlarge it. Each panel
uses the same scale and has 100 observations. The four additional plot
rows set the extents of the zero lines and have no scatter markers.
`normal_draws.csv` gives the source uniforms, their standard normal
quantiles and the index within the generating sequence for every pair.

| Panel | Method | Empty cells | Most draws in one cell | Centered discrepancy |
| --- | --- | ---: | ---: | ---: |
| 1 | Pseudorandom | 36 | 4 | 0.00751256 |
| 2 | Halton | 23 | 2 | 0.00012131 |
| 3 | Pseudorandom | 33 | 4 | 0.00186574 |
| 4 | Pseudorandom | 41 | 4 | 0.00424419 |

A 10 by 10 grid of uniform deciles gives 100 **equal-probability** cells
under independent standard normals. Each cell has probability 0.01 even
though the cells in the tails cover more space. Panel 2 leaves the fewest
empty cells and has the smallest [centered discrepancy](https://docs.scipy.org/doc/scipy/reference/generated/scipy.stats.qmc.discrepancy.html)
on the unit square. Lower values indicate more even coverage. Both results
describe these four samples. They provide no sampling uncertainty or general
ranking of integration error.

## Which points?

- [The script](halton.td) uses the standard unscrambled
  [Halton sequence](https://docs.scipy.org/doc/scipy/reference/generated/scipy.stats.qmc.Halton.html).
  Reverse the digits of a positive integer in bases 2 and 3 and put the
  reversed digits after the radix point. Apply the inverse normal CDF
  coordinate by coordinate. The first coordinate is vertical. The
  second is horizontal. For index 20 the uniform pair is `(5/32, 20/27)`.
- The page 410 subdivision example orders the fifth base-2 and fourth
  base-3 fractions differently from standard digit reversal. Its suggested
  skip of 20 *positive* terms would give indices 21–120. The raster check
  below instead supports **20–119**, equivalent to skipping 20 terms when
  counting from the all-zero point. Starting at 21 gives 24 empty cells
  and discrepancy 0.00021054. No uniform at the origin enters a quantile.
- The pseudorandom panels use consecutive blocks of 100 pairs from the
  Park–Miller recurrence `s[k] = (16807 s[k−1]) mod 2147483647`. Divide
  the two successive states in each pair by the modulus. The first state
  follows seed 12345. The original generator and seed are unknown.
- Edit [halton_design.csv](halton_design.csv) in a fresh directory to try
  a different start or seed. Supply one integer index from 1 through
  1,000,000 and one integer seed from 1 through 2,147,483,646.
  Invalid input stops before export. A collision preserves existing files
  and earlier outputs and prevents later exports.

## Independent verification

Continue in the same shell with NumPy and SciPy available to the development
interpreter. TabDat generates the reports without either library.

```sh
python3 -B "$p/check_halton.py" "$bin" checks
```

[The checker](check_halton.py) uses modular exponentiation for each
pseudorandom state, SciPy's unscrambled two-dimensional Halton generator,
`ndtri`, a histogram, sample moments and `qmc.discrepancy(method="CD")`.
It checks all 1,600 pairs and rendered markers across the shipped design,
the alternative start and the two boundary cases. With NumPy 2.5.5 and
SciPy 1.18.1 the largest absolute differences were 2.22e-16 in uniforms,
1.18e-14 in quantiles and 2.00e-15 in summary fields. The limits of
6e-16, 5e-13 and 2e-13 allow for digit weights, inverse-CDF sensitivity and
summation of 10,000 ordered pair terms. Pixel limits allow 1e-10 after
coordinate scaling. Text and JSON produce byte-identical tables and SVGs.
[Offline tests](../../tests/mma12_halton_workflow.rs) cover both starts,
the seeded stream, summaries, chart samples and invalid input and files.

For the optional printed comparison, use a local copy of the 2005 edition
with printed page 411 on PDF page 435 and Poppler's `pdfimages`. Set `BOOK`
to its absolute path. The checker verifies the hash of the second PPM.

```sh
pdfimages -f 435 -l 435 "$BOOK" page
python3 -B "$p/check_halton.py" "$bin" with_print --panel page-001.ppm
```

The 454 by 369 raster has its origin at approximately pixel (242, 167)
with 51.25 and 38.875 pixels per unit. For each candidate from 1 to 120,
round its projected center and count pixels below 150 on the 0–255 gray
scale in a 5 by 5 square. A majority excludes isolated thin axis lines.
Indices 20–119 have at least 15 such pixels each. The other 20 candidates
have at most five. This checks locations at print resolution. The historical
sequence order within the panel and the underlying code remain unknown.
