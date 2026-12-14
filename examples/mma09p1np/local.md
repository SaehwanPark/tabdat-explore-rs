# How does the local schooling slope vary across the wage sample?

On the 177 Chapter 9 PSID observations, a local linear fit at 12 years
has slope 0.2653 log hourly wage units per school year. Its pointwise
HC1 standard error is 0.0752. The fit uses 120 observations strictly
within three years of 12. At grade 3, only six contribute and the slope
SE rises to 0.6840. Always inspect neighborhood sizes with the curve.

## Reproduce

Use a fresh directory. Build `cargo build --locked --release` in the repo.
The [companion program](https://cameron.econ.ucdavis.edu/mmabook/mma09p1np.do)
uses a bandwidth of three and a 100-point grid in its additional
regression (6). The local constant column follows that design. The linear
fit, derivative and HC1 inference extend the exercise. No printed historical
confidence limits or exact third-party estimator output are claimed.

```sh
repo=/absolute/path/to/tabdat-explore-rs
example="$repo/examples/mma09p1np"
base=https://cameron.econ.ucdavis.edu/mmabook
curl -fsSLO "$base/psidf3050.dat"
curl -fsSLO "$base/mma09p1np.do"
curl -fsSLO "$base/mma09p1np.txt"
python3 "$example/prepare.py" psidf3050.dat psid.csv
"$repo/target/release/tabdat-explore-rs" --json -f "$example/local.td" > native.jsonl
```

The [script](local.td) runs [shared preparation](prepare.td) on all 4,856
women. Select age 36, positive earnings and schooling other than missing
or codes 0, 98 and 99. Cap earnings at 100,000 and take the log of the
ratio to positive hours, following the [source definition](linear.md).
Each finite pair contributes once. No marital group or survey weights
enter the model.

## Interpret the fit

```text
lpoly lnhwage educatn, bwidth(3) kernel(epan2) degree(1) generate(linear) se(linear_se) slope(slope) slopese(slope_se) neighbors(neighbors)
```

At target t the conventional Epanechnikov kernel weights each observation
by a constant times `1-((x-t)/3)^2` for absolute distances below three.
The local linear regression uses an intercept and `x-t`. Its intercept
estimates the fitted level and the slope is a local rate of change, both
in log hourly wage units. `degree(0)` uses a weighted mean. The kernel
name follows the [alternative Epanechnikov spelling](https://www.stata.com/manuals/rlpoly.pdf).
Only this fixed-bandwidth kernel and the two degrees are implemented.

| Years | Observations | Log wage | SE | Local slope | Slope SE |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 3 | 6 | 2.1588 | 0.5798 | −0.4371 | 0.6840 |
| 8 | 20 | 1.7151 | 0.2108 | −0.1561 | 0.0963 |
| 12 | 120 | 2.0040 | 0.0704 | 0.2653 | 0.0752 |
| 14 | 135 | 2.3830 | 0.0816 | 0.1536 | 0.0412 |
| 16 | 66 | 2.7215 | 0.0844 | 0.1564 | 0.0805 |
| 17 | 40 | 3.0624 | 0.1126 | 0.3918 | 0.1417 |

The table evaluates observed grades in `local_observed.csv`. Equal x values
have the same result regardless of input order. To evaluate elsewhere, the
script appends 100 rows with a finite grid value and no training pair.
The original training rows have a NULL grid value. `at(grade)` thus scores
the new grid with exactly the same 177 observations. Inspect `local_grid.csv`
and the four SVGs.

- `local_compare.svg` compares the local mean and local line. The largest
  absolute difference is 0.3451 log points at the upper boundary.
- `local_limits.svg` shows pointwise normal limits using 1.959964 times
  the local HC1 standard error.
- `local_slope.svg` shows local slopes. Schooling is discrete, so a
  derivative reflects the fitted line within the chosen window.
- `local_n.svg` shows support from six to 144 observations. Several
  neighborhoods use overlapping observations.

HC1 uses squared kernel weights in the residual sandwich and N/(N−p)
within each neighborhood. It assumes independent rows and conditions on
predictor values, evaluation locations and bandwidth. These intervals
exclude smoothing bias. They do not guarantee simultaneous coverage or a
causal interpretation. The historical [rank-window tie discrepancy](neighborhoods.md)
is a separate question.

## Check the reference

```sh
"$repo/target/release/tabdat-explore-rs" --json -f "$example/neighborhoods.td" > composition.jsonl
Rscript "$example/local_reference.R"
python3 "$example/check_local.py"
```

[Base R](local_reference.R) reselects the fixed-width input. It recomputes
each local regression using weighted QR and an explicit HC1 sandwich in
original units. [The audit](check_local.py) checks three source hashes,
23 events, 885 input fields, 377 local counts, 708 observed-row fit and
SE fields, 900 grid numbers and 1,400 SVG coordinates. A further 300
checks compare the local constants, counts and grid against the prior
[SQL implementation](neighborhoods.td). Counts are exact. Allow 2e−11 times
one plus the reference magnitude for QR, centering and the independent grid
construction, and 2e−10 for rendered positions. [Runtime checks](../../crates/tabdat-runtime/tests/lpoly_contract.rs)
include singular windows, a saturated line, missing grid values, name
conflicts, arithmetic errors, unsupported types and the work bound.
