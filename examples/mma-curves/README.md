# Kernel shapes, inverse Mills ratio and Weibull functions

The Chapter 9 supplement and Figures 16.2 and 17.2 of Cameron and Trivedi
(2005) use known curves. Each example computes a grid in DuckDB, labels it,
draws one or more native `line` graphs and exports the values in source order.
There is no estimated model, random sample, smoothing step or confidence band.

## Run the examples

From the repository root, run the following in a shell. Each script can run
independently with its own `*_grid.csv`. Use a fresh output directory on each
run. Artifacts are published one at a time and existing files are protected.

```sh
cargo build --locked
app="$PWD/target/debug/tabdat-explore-rs"
example="$PWD/examples/mma-curves"
work=$(mktemp -d)
cp "$example"/*_grid.csv "$work"
cd "$work"
"$app" --text -f "$example/kernels.td"
"$app" --text -f "$example/mills.td"
"$app" --text -f "$example/weibull.td"
```

The last variable of `line` is x. A series can have a different finite sample
from the other lines. Points at finite x with missing y break that series.
Ties keep original candidate order. Sorting for display leaves the exported rows
unchanged. Each SVG includes the raw coordinates and original row indices.

### Kernel functions

[kernels.td](kernels.td) implements the [§9.3.3 supplementary program](https://cameron.econ.ucdavis.edu/mmabook/mma09p3kernels.do).
Its 251 points run from −2.5 through 2.5 by 0.02. `kernel_shapes.svg`
compares uniform, ordinary and unit-variance Epanechnikov and Gaussian kernels.
The support tests are strict. In particular the uniform curve is zero at
both −1 and 1. Straight segments connect sampled points even next to a jump.
`kernel_compact.svg` compares triangular, quartic, triweight and tricube
kernels. `kernel_fourth.svg` shows the negative lobes of two fourth-order
kernels. The 13 columns of `kernel_curves.csv` include z and two support
indicators. These are evaluations of the functions themselves. The
[PSID comparison](../mma09p1np/kernels.md) uses kernels to estimate a density.

### Inverse Mills ratio

[mills.td](mills.td) follows the authors’ [November 2006 correction](https://cameron.econ.ucdavis.edu/mmabook/mma16p2mills.do)
for §16.3.4 p. 540. The overview says Figure 16.1, but the correction and
graph block identify Figure 16.2. For a standard normal Z, equation 16.22
gives E[Z | Z > −c] = φ(c)/Φ(c). The denominator matters. At c = −2
the result is approximately 2.373216. At c = 0 it equals √(2/π).
`cutoff_curves.csv` preserves 100 cutoffs descending from 1.96 to −2.
`figure_16_2.svg` plots the ratio, CDF and density from left to right.
The input guard rejects a spacing whose lower-tail CDF underflows to zero.

### Weibull curves

[weibull.td](weibull.td) reproduces the four panels of
[§17.6.1 Figure 17.2, p. 585](https://cameron.econ.ucdavis.edu/mmabook/mma17p3weib.do).
The grid contains 800 positive durations from 0.1 to 80. The cumulative
hazard is H(t) = 0.01 t^1.5. The hazard h(t) is its derivative, survival is
S(t) = exp(−H(t)), and density is h(t)S(t). The four files
`figure_17_2a.svg` through `figure_17_2d.svg` show density, survival,
hazard and cumulative hazard in that order. `weibull_curves.csv` retains
all four columns and time. Nonpositive parameters, overflow and survival
underflow fail before publication. This uses separate SVG panels in place of
the historical combined graphic.

## Check the results

The [checker](check.py) requires Python 3.10+ and base R (verified with
4.6.2) only for development. Put the unmodified
[kernel table](https://cameron.econ.ucdavis.edu/mmabook/mma09p3kernels.asc)
and [Mills log](https://cameron.econ.ucdavis.edu/mmabook/mma16p2mills.txt)
in one directory. Their SHA-256 digests are pinned in the checker. No
author data files are included. With the paths from the first block, run

```sh
python3 "$example/check.py" "$app" /absolute/path/to/author/files
```

- [reference.R](reference.R) uses factored polynomial kernels, standard normal
  log-probabilities and R's Weibull distribution with scale 0.01^(−1/1.5).
  All 7,663 numeric cells must agree within 1e−13 absolute or 1e−12 relative,
  allowing for the special functions and decimal serialization.
- The source kernel audit separately emulates single-precision storage for
  the grid and generated columns. It compares the 3,263 cells to half the
  last decimal place (5e−8 below unit magnitude and 5e−7 otherwise).
  The corrected Mills log has 100 observations per column and 16 summary
  statistics checked within 6e−7, including displayed rounding and storage.
- Each of the eight SVGs has the expected series and source indices. All
  6,010 vertices must match exported coordinates exactly and the implied
  display coordinates within 1e−9 SVG units for affine arithmetic.
  [CLI tests](../../tests/mma_curve_figures.rs) also exercise invalid grids,
  counts, no-clobber behavior and the descending cutoff export. There is no
  claim of historical fonts, pixel positions, WMF or printer layout parity.
