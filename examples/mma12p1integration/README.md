# Chapter 12 normal integration

The companion program estimates `E[X]` and `E[exp(-exp(X))]` for a standard
normal `X`. Its midpoint rule uses 20, 200 and 2,000 points on `[-5,5]`. The
Monte Carlo table uses 10, 25, 50, 100, 500, 1,000, 1,000, 100,000 and
1,000,000 draws. Each run starts at seed 10101, so the draws at shorter
checkpoints are prefixes of the longer runs.
[Author program](https://cameron.econ.ucdavis.edu/mmabook/mma12p1integration.do)

| Calculation | Points or draws | Estimate of `E[exp(-exp(X))]` | Monte Carlo SE |
| --- | ---: | ---: | ---: |
| Midpoint | 20 | 0.381756245610 | |
| Midpoint | 200 | 0.381756180493 | |
| Midpoint | 2,000 | 0.381756179733 | |
| Monte Carlo | 100,000 | 0.383046289232 | 0.00084048 |
| Monte Carlo | 1,000,000 | 0.382096474783 | 0.00026547 |

R adaptive quadrature gives 0.381756179726 on `[-5,5]` and 0.381756464755
over the real line. The 2,000-point estimate is within `7.7e-12` of the
truncated integral. Truncating the domain omits about `2.85e-7`. The midpoint
estimate of `E[X]` is exactly zero by symmetry. The million-draw estimate
is −0.00149411 with Monte Carlo SE 0.00099882.

## Run

```sh
cargo run --locked --release -p tabdat-stats --example mma12_normal_integration -- /path/to/fresh-report
```

The Rust example writes `midpoint.csv` and `monte_carlo.csv`. It uses
Xoshiro256++ with 52-bit open-interval uniforms and the native normal
quantile function. The two Monte Carlo SEs use the sample variances divided
by the draw count, followed by a square root. The covariance column is the
sample covariance of the two integrands, with denominator `N-1`. Checkpoints
share draws and their errors are dependent.

To verify the output, place the author's `mma12p1integration.do` and
`mma12p1integration.txt` in one directory and run the audit with Python
and R available.

```sh
python3 examples/mma12p1integration/verify_integration.py \
  target/release/examples/mma12_normal_integration /path/to/author-files /path/to/fresh-audit
```

The reference independently regenerates one million uniforms and checks all
three midpoint and nine simulation rows. The largest difference in a Monte
Carlo summary field is `8.72e-15`. The audit also checks byte-identical replay
and existing-output preservation. The midpoint results round to the author log values. The
historical Monte Carlo results use Stata's stream, and the companion
program documents a separate stream for the printed textbook table.
[Author log](https://cameron.econ.ucdavis.edu/mmabook/mma12p1integration.txt)
