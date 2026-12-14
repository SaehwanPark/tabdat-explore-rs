# How prior variance and sample size affect the two-equation fit

The [Table 13.3 companion program](https://cameron.econ.ucdavis.edu/mmabook/mma13p2bayesgibbs.sas)
names two sample sizes, two retained chain lengths and three coefficient
prior variances. This sensitivity analysis crosses them in 12 settings.
Only the first configuration is active in the SAS source. The remaining
combinations explore its suggested settings. The printed book used a
clock-based seed, so this comparison uses a reproducible native stream.

## Produce the comparison in Rust

Run from the repository root with an unused output path. The sampler
generates the paired observations internally. No source download is needed.

```sh
cargo build --locked --release -p tabdat-stats --example mma13_bayesian_sur
binary=target/release/examples/mma13_bayesian_sur
"$binary" --sensitivity sur-grid
```

- `sur-grid/sensitivity.csv` has 168 rows. For each of seven parameters it
  reports the mean, posterior SD and mean divided by SD over all retained
  draws and over their last half.
- `sur-grid/autocorrelation.csv` has 1,680 rows. Each entry describes the
  full retained series of a parameter at one lag from 0 through 19.
- The first six fields of each row give N, burn-in, retained count,
  coefficient prior variance τ, seed and Wishart prior df. Both files order
  the results by N (1,000 then 10,000), τ (10, 1, 0.1) and retained count
  (50,000 then 100,000). An existing output directory is refused.

Open the summary table in TabDat. The following selects the first slope
for each full chain.

```text
use sur-grid/sensitivity.csv
keep if parameter == "beta1_slope"
keep if segment == "all"
keep n retained tau mean sd
head 12
```

Use the [single-run form](README.md) for the raw observations and ordered
draws of any setting. For example, the more concentrated prior at N = 10,000
uses `"$binary" concentrated 10000 5000 100000 0.1 10101`.

## Reading the results

Both equations have a true slope of one. The independent zero-mean normal
priors use τ as a variance. The precision prior is Wishart with five degrees
of freedom and identity scale. Each run uses seed 10101 and discards 5,000
initial sweeps. With the same innovations, the 50,000 retained draws form
the beginning of the longer chain. The two estimates are dependent.

| N | τ | First slope, 50k mean | First slope, 100k mean | First SD, 100k | Second slope, 100k mean | Second SD, 100k | Σ₁₂, 100k mean |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1,000 | 10 | 0.980732 | 0.980822 | 0.026454 | 1.031432 | 0.027493 | −0.539195 |
| 1,000 | 1 | 0.980142 | 0.980232 | 0.026446 | 1.030711 | 0.027484 | −0.539205 |
| 1,000 | 0.1 | 0.974278 | 0.974366 | 0.026366 | 1.023554 | 0.027395 | −0.539281 |
| 10,000 | 10 | 0.993178 | 0.993208 | 0.008682 | 1.003682 | 0.008654 | −0.535893 |
| 10,000 | 1 | 0.993111 | 0.993141 | 0.008681 | 1.003616 | 0.008654 | −0.535893 |
| 10,000 | 0.1 | 0.992442 | 0.992472 | 0.008679 | 1.002950 | 0.008651 | −0.535893 |

At N = 1,000 the 100,000-draw first slope falls by about 0.00646 when τ
falls from 10 to 0.1. At N = 10,000 that difference is about 0.00074.
Here the larger sample makes the estimates less sensitive to the prior.
Increasing the number of retained draws changes Monte Carlo precision.
The posterior SD in the table describes uncertainty about a coefficient.

The sampler factors `Z = [1, x1, x2, y1, y2]` once using orthogonal
rotations. For a draw β the two residual vectors form `E = Z A(β)`.
If `Z = QR`, then `E′E = (RA)′(RA)`. Only five rows enter the residual
cross-products at each sweep. The prior and random-number sequence
are unchanged. Floating-point accumulation order can affect low digits.

## Run the independent checks

Use Python 3.10+ and base R. Place the author's source, log and listing in
a fresh directory. These files are only used by the audit.

```sh
mkdir author-sur
for ext in sas log lst
do
  curl -fsSL "https://cameron.econ.ucdavis.edu/mmabook/mma13p2bayesgibbs.$ext" \
    -o "author-sur/mma13p2bayesgibbs.$ext"
done
python3 -B examples/mma13p2bayesgibbs/verify_sensitivity.py \
  "$binary" author-sur fresh-sur-audit
```

The [audit](verify_sensitivity.py) verifies the source hashes and regenerates
both samples and the innovation streams. The [R implementation](reference.R)
computes the residual matrix from every original observation on each sweep.
It solves the conditional systems independently. The audit compares
900,000 retained draws across the 12 separate runs, including the repeated
prefixes. All 6,300,000 parameter fields, 168 summaries and 1,680
autocorrelations passed. Release-build maximum absolute differences were 7.33e−15,
7.68e−13 and 6.22e−16 respectively. The tolerance of 2e−11 times one
plus the absolute reference accommodates different factorization and
accumulation orders. Independent normal-quantile implementations use a
2e−10 scaled bound when checking generated observations.

Covariance draws must be positive definite. The six prefix checks and
all compact table values must match the separate Rust runs exactly
within each build. Debug and release builds both passed against R.
On the validation machine the maximum differences between the builds
were 7.11e−15 in the compact summaries and 4.67e−18 in autocorrelations.
Compare across builds using numerical tolerances.

The audit also checks invalid arguments and variance, reproducibility
and output protection.
