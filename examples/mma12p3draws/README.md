# Chapter 12 random variate illustrations

For Figure 12.1, compare [Halton and pseudorandom pairs](halton.md)
at the same scale and measure coverage in the unit square.

Section 12.8.2 illustrates inverse transformation in Figure 12.2 and the
accept-reject envelope in Figure 12.3. This workflow generates ordered CSV
data and both SVGs through the TabDat shell.

## Run

Create a fresh output directory and copy [inverse_draw.csv](inverse_draw.csv)
into it. From that directory run the script by its absolute path.

```sh
tabdat-explore-rs --text -f /path/to/examples/mma12p3draws/draws.td
```

Open `figure_12_2.svg` and `figure_12_3.svg` in an SVG-capable viewer. The
corresponding tables are `inverse_grid.csv` and `envelope_grid.csv`.
`inverse_summary.csv` records the supplied uniform draw, exact exponential
quantile, rounded quantile and CDF evaluated at the rounded quantile.

- Figure 12.2 evaluates the standard exponential CDF at 100 source coordinates
  from 0.05 through 5.00. The uniform value 0.64 gives the exponential quantile
  1.0216512475319814, which the companion program displays as 1.02. The
  plot's guides intersect at the full-precision quantile and probability.
- Figure 12.3 uses the companion program's modified envelope over 101 source
  coordinates from 0.05 through 10.05. Its target is the unit-variance normal
  density with mean 4. The envelope is 1.5 times the target plus 0.005. The
  table includes the target-to-envelope ratio at each plotted coordinate.

`inverse_draw.csv` takes exactly one finite value strictly between zero and
one. The calculation accounts for cancellation when the supplied value is
close to zero. Validation runs before any reports are written. Output paths
must be fresh. The shell preserves occupied files and stops script execution
at the failed output.

## Verify

Place the companion `.do` and `.txt` files in one directory. With Python
and R available, run the audit from the repository root.

```sh
python3 examples/mma12p3draws/verify_draws.py \
  target/debug/tabdat-explore-rs /path/to/author-files /path/to/fresh-audit
```

The audit checks 608 CSV values against R with a maximum absolute difference
of `1.11e-16`. It checks all 408 line vertices and both marker coordinates,
byte-identical reports in JSON and text modes, and input and file failures.

[Author program](https://cameron.econ.ucdavis.edu/mmabook/mma12p3draws.do) ·
[Author log](https://cameron.econ.ucdavis.edu/mmabook/mma12p3draws.txt)
