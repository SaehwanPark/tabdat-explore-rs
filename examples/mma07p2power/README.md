# Chapter 7 asymptotic Wald power

Section 7.6.3 and Figure 7.1 show the asymptotic power of a one-degree-of-freedom
Wald test at significance levels 0.01, 0.05 and 0.10. The workflow evaluates
the rejection probability at 201 noncentrality parameters from 0 through
20 in increments of 0.1.

## Run

```sh
cargo run --locked --release -p tabdat-stats --example mma07_wald_power -- mma07-power-results
```

Use a fresh output directory. The example writes `critical.csv` with the
central chi-square critical values and `power.csv` with the ordered curves.
Run the plotting script from that directory to generate `figure_7_1.svg`.

```sh
tabdat-explore-rs --text -f /path/to/examples/mma07p2power/power.td
```

For significance level `alpha`, the critical value is the square of the
standard-normal `1 - alpha/2` quantile `z`. Under noncentrality `lambda`,
a chi-square variate with one degree of freedom has the distribution of
`(Z + sqrt(lambda))^2`, with `Z` standard normal. The rejection
probability is the sum of the normal tails for
`Z > z - sqrt(lambda)` and `Z < -z - sqrt(lambda)`.

At zero noncentrality each rejection probability equals its significance
level. At noncentrality 5, the power at level 0.05 is about 0.609.
The CSV uses double precision and the SVG uses the same numerical points.

## Verify

Place the companion `.do` and `.txt` files in one directory and run the
audit from the repository root with Python and R available.

```sh
python3 examples/mma07p2power/verify_power.py \
  target/release/examples/mma07_wald_power target/debug/tabdat-explore-rs \
  /path/to/author-files /path/to/fresh-audit
```

The audit compares all 603 power values and the three critical values
against R's central quantiles and noncentral chi-square tails. The largest
absolute difference is `3.55e-15`. The four author checkpoints and displayed
summaries agree within `4.65e-8`. All 603 SVG vertices and the endpoint marker
are verified, and text and JSON runs produce byte-identical plots.

[Author program](https://cameron.econ.ucdavis.edu/mmabook/mma07p2power.do) ·
[Historical log](https://cameron.econ.ucdavis.edu/mmabook/mma07p2power.txt)
