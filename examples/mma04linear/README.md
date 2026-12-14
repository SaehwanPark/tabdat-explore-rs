# Chapter 4 linear comparisons

Cameron and Trivedi (2005), *Microeconometrics: Methods and Applications*,
§4.5.3 pp. 84–85 and §4.8.8 pp. 102–103. These two exercises compare
uncertainty under alternative weights and under endogeneity. The independent
scripts use the authors' saved ASCII observations in their original order.

The [two-step GMM extension](gmm.md) uses z and z³ to compare the 2SLS
overidentification score and Hansen J, with structural prediction intervals.
The [control-function extension](control_function.md) uses the same IV
sample to compare structural slopes, stacked standard errors and augmented
predictions under three instrument choices.
The [IV probit extension](iv_probit.md) thresholds the saved outcome and
checks structural and conditional probabilities under exact identification.

## Reproduce

Get `mma04p1wls.asc`, `mma04p3iv.asc` and the matching two `.txt` logs from
the [authors' program index](https://cameron.econ.ucdavis.edu/mmabook/mmaprograms.html).
Keep original bytes in a local folder. No source observations are distributed.
[prepare.py](prepare.py) and [check.py](check.py) pin the data and log SHA-256
digests. The conversion reads finite whitespace-separated decimals, retains the
original tokens and adds a one-based row ID. These ASCII inputs have no variable
labels, missing codes or storage metadata to recover.

From the repository root with Python 3.11+ and base R available for verification,
run the following with the path to your files.

```sh
cargo build --locked
source_dir=/absolute/path/to/author/files
root=$PWD
app="$root/target/debug/tabdat-explore-rs"
example="$root/examples/mma04linear"
python3 -B "$example/check.py" "$app" "$source_dir"
```

To keep the plots, predictions and readable comparisons, continue in a fresh
directory. The Rust application needs no R or Python after conversion.

```sh
work=$(mktemp -d)
cd "$work"
python3 "$example/prepare.py" "$source_dir" weighted
python3 "$example/prepare.py" "$source_dir" iv
"$app" --text -f "$example/weighted.td"
"$app" --text -f "$example/iv_explore.td"
"$app" --text -f "$example/iv.td"
```

Use `--json` in a separate fresh run for the full-precision comparison, including
fit-time indices, effective weights, covariance matrices and instrument roles.
Reports live in the running session. Each script stops at its first failure.
Pre-existing files can prevent publication. Earlier outputs remain in place.

## Table 4.3

[weighted.td](weighted.td) fits an intercept and slope on all 100 observations
of `y x e u`. It compares OLS, WLS with precision 1/|x| and diagonal GLS
with variance scale x² (effective weight 1/x²), each with conventional and HC1
covariance. Zero x, nonfinite weights and missing analysis values fail before
estimation. The last regression divides the response and both design columns
by signed x, without an implicit intercept. Its first coefficient is the GLS
slope and its second is the original intercept. Its uncentered fit statistic
has a different interpretation. `weighted_predictions.csv` includes the GLS
fitted mean and all transformed columns.

The [source program](https://cameron.econ.ucdavis.edu/mmabook/mma04p1wls.do)
uses |x| in the mean in its generation command. In the saved observations 51
values of x are negative. The largest discrepancy from 1+x+u is 0.00001,
compared with 22.105781 for 1+|x|+u. We use the recorded response. The GLS
intercept HC1 SE is 0.00789227, consistent with the authors'
[correction to 0.008](https://cameron.econ.ucdavis.edu/mmabook/mma04p1wls.txt).
Raw analytic weights determine weighted RMSE. Rescaling may change that value.

## Table 4.4

[iv_explore.td](iv_explore.td) calculates the 15 upper-triangle sample
covariances and Pearson correlations of y, x, z, u and v. It writes one SVG
for each of the ten unique pairs. The panels share the source sample of
10,000 complete rows. Each SVG embeds the observations. The source matrix
layout and the historical random number generator are outside this replay.

[iv.td](iv.td) follows the equations and estimation commands in the
[source program](https://cameron.econ.ucdavis.edu/mmabook/mma04p3iv.do).
The structural regressor is x. The excluded instrument is z or z³. Some
comments there reverse these roles. With one instrument and an intercept,
the IV slope equals the reduced-form slope divided by the first-stage slope.
All regressions retain those same rows. A missing instrument stops the script.
`iv_predictions.csv` includes z³, the IV structural mean evaluated at **observed**
x and the first-stage prediction xhat.

| Stored name | Method | Slope | HC1 SE |
| --- | --- | ---: | ---: |
| olswrong | OLS on endogenous x | 0.902152 | 0.005731 |
| iv | 2SLS using z | 0.510498 | 0.009879 |
| twosls | Manual OLS on xhat | 0.510498 | 0.014314 |
| ivineff | 2SLS using z³ | 0.508643 | 0.011687 |

The manual second stage gives the same slope but uses the wrong residuals for
IV inference. The comparison keeps xhat on its own row. The data-generating
slope is 0.5. Instrument strength and exogeneity are separate assumptions.
Conventional t inference can be misleading with weak instruments.

## Independent checks

[reference.R](reference.R) uses base R 4.6.2 weighted QR fits and, for IV,
direct moment inversion with A = (Z′X)⁻¹, b = AZ′y and structural errors
e = y − Xb. The usual IV covariance is A(Z′Z)A′ times e′e/(N−2). HC1 uses
the cross-product of row scores (zᵢeᵢ for IV or wᵢxᵢeᵢ for weighted regression)
with multiplier N/(N−2). Coefficient tests use t(N−2). A separate stress check
groups adjacent source rows into 20 equally sized **artificial** clusters.
It uses group score sums with multiplier (20/19)(N−1)/(N−2) and t(19).
These three auxiliary reports carry no substantive cluster interpretation.

The checker compares 17 fits, ten named table columns, both prediction files,
all matrix entries and all 100,000 plotted observations. It also checks
the three auxiliary reports after switching datasets. Row IDs, input values,
terms and effective weights must agree exactly. Absolute tolerance 1e−10
allows for QR versus moment inversion and accumulation order. Nonzero two-sided
p-values use relative tolerance 1e−8 to retain small tails down to about 1e−262.
Reference underflows require zero. All 60 populated
[weighted](https://cameron.econ.ucdavis.edu/mmabook/mma04p1wls.txt) and
[IV](https://cameron.econ.ucdavis.edu/mmabook/mma04p3iv.txt) table cells must
agree within 0.0005, half the final displayed decimal unit, with N checked
exactly against each source. Synthetic [CLI tests](../../tests/mma04_linear_comparisons.rs)
cover both output modes, invalid samples and no-clobber plot publication.
