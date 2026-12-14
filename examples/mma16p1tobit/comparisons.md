# Censored outcomes, selection and four comparison tables

The [March 2005 program](https://cameron.econ.ucdavis.edu/mmabook/mma16p1tobit.do)
follows Figure 16.1 with estimation and reporting in §§2A–2B.
This is an author-program comparison on the original simulated
observations. Keep it distinct from a published coefficient table,
the [rounded ASCII analysis](README.md), the [unexecuted truncated
MLE extension](truncreg.md) and [§16.9.3 CLAD](clad.md).

## Reproduce

Run from the repository root with a fresh working directory.

```sh
repo=$PWD
ex="$repo/examples/mma16p1tobit"
work=$(mktemp -d)
cargo build --locked -p tabdat-explore-rs
cp "$ex/mma16_seed.csv" "$work/"
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --text -f "$ex/comparisons.td")
```

The [script](comparisons.td) reconstructs the [seeded data](figure.md)
and sorts by log wage. It saves eight estimates, prints four ordered
comparisons and exports `mma16_comparison_predictions.csv`. Every
prediction covers all 200 current rows, even when the estimation
sample has only 130 rows. The `source_row` column joins to the original
unsorted simulation. In a fresh directory use `--json` to inspect both
the live results and the [named reports](../../docs/reference/command-results.md).

## Interpreting the slopes

| Table | Stored name | Outcome or rule | N | Log wage slope | SE |
| --- | --- | --- | ---: | ---: | ---: |
| 1 | `ols` | Latent outcome, HC1 | 200 | 1,010.39 | 102.95 |
| 1 | `censols` | Observed, censored at zero, HC1 | 200 | 611.81 | 66.67 |
| 1 | `truncols` | Positive outcomes, HC1 | 130 | 442.63 | 94.27 |
| 2 | `censtobit` | Gaussian lower-censored ML | 200 | 956.49 | 116.84 |
| 2 | `probit` | Indicator of a positive outcome | 200 | 1.17 | 0.19 |
| 3 | `heck2step` | Manual second stage, classical | 130 | 176.65 | 418.24 |
| 3 | `heck2srobust` | Manual second stage, HC1 | 130 | 176.65 | 379.17 |
| 4 | `heckman` | Corrected two-step outcome | 200 eligible, 130 selected | 176.65 | 425.00 |

The true latent slope is 1,000. Replacing negative values with zeros or
keeping only positive responses changes the regression. The probit
slope is on the standardized latent scale. Its population target is
1,000 / 1,000 = 1 in this design. The Tobit prediction `ycenstob`
is the latent index. For the observed censored mean use `predict ..., mean`
immediately after a Tobit fit.

The manual regressions keep `probity` and the inverse Mills ratio
`invmills` at binary32 precision as in the simulation. Both condition
on the estimated ratio as a fixed predictor. HC1 alone cannot account
for first-stage estimation. The corrected fit uses the full precision
probit and propagates first-stage uncertainty. The correlation between
log wage and the ratio is −0.9745. With no excluded regressor, the
correction relies on functional form. The large slope SE is a warning
against a strong interpretation. See [the two-step derivation](heckman.md).

`estimates table heckman` shows eligible and selected N separately.
The selection probit and corrected outcome plus Mills each have their
own normal inference and covariance. There is no joint likelihood.
For Tobit, the common covariance order ends in `lnsigma`. The scale
row displays σ = 896.68, delta SE 59.15 and their descriptive ratio
15.16. No test of σ = 0 is defined. OLS uses t with 198, 128 or 127
residual degrees of freedom. Likelihoods for different responses or
samples cannot be used for an ordinary likelihood-ratio comparison.

## Independent verification

Use the [three original files](README.md) in a local source directory.
R and Python are required only for verification. The external
`sampleSelection` function is pinned by revision and digest.

```sh
source_dir=/absolute/path/to/author-files
curl -fsSL https://raw.githubusercontent.com/cran/sampleSelection/5115e01a03d09a46ac1b92813c785c5799b4d654/R/heckitVcov.R -o "$work/heckitVcov.R"
(cd "$work" && printf '%s\n' '7506c7a0d7151f909ecc41d4597bfb11f21dc21222f561729fea79fc7decc769  heckitVcov.R' | shasum -a256 -c)
Rscript --vanilla "$ex/reference_figure.R" "$work/figure"
Rscript --vanilla "$ex/reference_comparisons.R" "$work/figure/means.csv" "$work/heckitVcov.R" "$work/ref"
python3 -B "$ex/check_comparisons.py" "$repo/target/debug/tabdat-explore-rs" "$source_dir" "$work/ref"
```

[The R reference](reference_comparisons.R) uses `lm`, `sandwich` HC1,
`survival::survreg`, observed derivatives and the pinned `heckitVcov`
with a separate covariance reconstruction. The [checker](check_comparisons.py)
compares the model order, fit-time row sets, degrees of freedom,
coefficients, inference, full matrices, scale, predictions and
summaries. Candidate positions, generated binary32 Mills variables
and text/JSON CSV equality are exact. Other numbers allow 2e−9
absolute or 1e−11 relative for independent solvers, matrix products
and CSV rounding. Nonzero p-values use a relative bound of 1e−8.
The checks include all 1,200 published data fields, 2,600 additional
cells, 15 summary fields and two correlations.

## What agrees with the log

All 81 displayed numbers and four blanks in the [four compact tables](https://cameron.econ.ucdavis.edu/mmabook/mma16p1tobit.txt)
agree at printed precision. The detailed output has 104 agreements
in 144 comparisons. These include both repeated probit fits, the
selection equation, ancillary displays and separately reconstructed
R intervals for OLS. Historical rounding is evaluated at half a printed
unit. It never changes the independent solver tolerances.

* A historical stopping probe starts at the constant probit. Its first
  four likelihoods match both printed traces. Holding the information
  at iteration 3 and updating coefficients once more recovers the
  detailed probit and corrected two-step displays. Applying binary32
  storage to that index and its Mills ratio leaves only two lower
  OLS interval endpoints different in the 130 non-Tobit fields, one
  in the latent regression and one in the manual HC1 stage. This
  calculation is a possible explanation of old arithmetic. The native
  fits always use information evaluated at convergence.
* Six Tobit fields differ. The intercept SE and scale SE differ in
  their final digits. Four logged limits label inference as t while
  native inference is normal. Allowing each printed estimate, SE and
  endpoint its full rounding range, t(199) is compatible with both
  intervals. The adjacent t(198), t(200) and normal multipliers are
  incompatible. This checks the historical reference law independently
  of the two unresolved SE differences.
