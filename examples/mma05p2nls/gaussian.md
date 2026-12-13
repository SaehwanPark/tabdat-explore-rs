# NLS by Gaussian maximum likelihood

Cameron and Trivedi's [companion program](https://cameron.econ.ucdavis.edu/mmabook/mma05p3nlsbyml.do)
for §5.9.2–3, pp. 159–163, compares two Gaussian fits of the exponential mean.
Table 5.7 uses the standard errors from the [ordinary NLS program](README.md).
This companion explains why identical mean estimates can have different
standard errors.

## Reproduce the comparison

Obtain the original [generated sample](https://cameron.econ.ucdavis.edu/mmabook/mma05data.asc)
and [author output](https://cameron.econ.ucdavis.edu/mmabook/mma05p3nlsbyml.txt)
as `mma05data.asc` and `mma05p3nlsbyml.txt` in a local source directory.
The files remain external. From the checkout, set `source_dir` to its absolute
path and run the following.

```sh
cargo build --locked -p tabdat-explore-rs
binary="$PWD/target/debug/tabdat-explore-rs"
example="$PWD/examples/mma05p2nls"
python3 -B "$example/check_gaussian.py" "$binary" "$source_dir"
work=$(mktemp -d)
python3 "$example/prepare.py" "$source_dir/mma05data.asc" "$work/nls.csv"
(cd "$work" && "$binary" --text -f "$example/gaussian.td")
```

The checker uses a fresh temporary directory and requires Python 3.10+ and
base R. The application runs [gaussian.td](gaussian.td) directly. The final
export `gaussian_predictions.csv` keeps the input order and adds the conditional
mean and raw residual. Use a fresh directory for a second run with `--json`.
An existing export is protected.

| Source | SHA-256 |
| --- | --- |
| mma05p3nlsbyml.do | `a3f7019949520e223cde666d412347396c607bb60a6f5b036c0bb65d92d01bf8` |
| mma05p3nlsbyml.txt | `ff043c5927a62a07fa8c74a23dded212f5919801f9e7869b9e1ba43dfa4d4dd3` |
| mma05data.asc | `460f5d731f1848c8695d78a1fbf0db348d0daced4b8b5b0c2734bffa20b3e31c` |

## Read the results

All four fits use the 10,000 generated pairs in source order, no weights,
`µ = exp(-a-b*x)`, and starts `a=1, b=0`. Dense source IDs, positive finite
y and varying finite x are requirements of this example. The native command
also accepts signed outcomes and drops rows missing a required input.

| Parameter | Estimate | Observed-information SE | Joint-score sandwich SE |
| --- | ---: | ---: | ---: |
| a | 1.88756230 | 0.02957013 | 0.12783200 |
| b | -0.95746831 | 0.00934710 | 0.05634625 |
| sigma | 1.00746530 | 0.00712386 | 0.05617143 |

The negative b implies an increasing mean. A unit rise in x multiplies the
mean by `exp(-b)`. Under the generating exponential law, variance changes with
the mean. Treat this Gaussian likelihood as a working criterion. The sandwich
allows nonconstant conditional variance for independent observations. Its much
larger slope SE is consequential here.

The Gaussian profile maximum has `sigma² = RSS/N` and log likelihood
approximately −14263.761, including the normalizing constant. Ordinary NLS
uses Gauss–Newton covariance with homoskedastic or HC1 scaling, and approximate
Student t with 9,998 residual degrees of freedom. The Gaussian versions keep
those 9,998 df for RMSE, use normal z inference for mean parameters and retain
the joint curvature in mean and scale. The symmetric delta interval for sigma
can include negative values. The scale ratio is descriptive. A test of
sigma=0 is outside the regular model.

## Independent checks

[Base R](gaussian_reference.R) profiles the mean amplitude for each slope,
solves a scalar equation on [−2, 0], checks the total scores and positive
curvature, and evaluates the density row by row. With mean Jacobian J,
per-row mean Hessians Hᵢ and residuals rᵢ, the information's mean block is
`(J'J − Σ rᵢ Hᵢ)/sigma²`. Its cross block is `2 J'r/sigma³`. The scale entry
at the profile maximum is `2N/sigma²`. If V is the inverse joint information
and S contains the per-row scores for both mean and scale, robust covariance
is `N/(N−1) V S'S V`.

[The checker](check_gaussian.py) verifies the exact sample and design, both
3×3 covariance matrices and mean blocks, named comparisons, coefficient
inference, Gaussian likelihoods, and all 20,000 exported means and residuals.
Absolute tolerances are 1e−10 for estimates, covariance, intervals and
projections and 1e−8 for the summed log likelihood. These allow independent
root solving and summation on 10,000 rows. Nonzero p-values use 1e−7 relative
error so tiny tails cannot be replaced with zero. Underflowed zeros must match.
The two author outputs add 42 detailed cells and 22 comparison cells within
half the last printed unit, with exact sample sizes. The one-slope Wald test
uses the squared slope z and its two-sided p-value. The scale zero-test
p-values in the original log are deliberately excluded.

For offline validation, `Rscript examples/mma05p2nls/reference.R NEW_DIRECTORY`
regenerates [the synthetic joint reference](../../tests/fixtures/nls/gaussian.csv)
for six distinct fits under both covariance choices. The same fixture set
includes a stationary maximum, zero residual variance, rank deficiency and
an unattained infimum. Tests also cover response units, a zero scale SE,
reserved `sigma`, incomplete data, invalid source IDs, malformed stored
covariance, failed refits and immutable reporting.
