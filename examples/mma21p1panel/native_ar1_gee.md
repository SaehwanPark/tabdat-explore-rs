# Native Chapter 21 Gaussian AR(1) GEE

[P4-AR1](gls_inventory.md) fits an intercept and `lnwg` to `lnhr` on the
original MOM panel, with all 5,320 person-years from 532 people observed
in 1979–1988. The fitted slope describes a marginal association. The
working covariance assumes the chosen variance and AR(1) correlation.
Entity-sandwich inference requires independent entities and a correctly
specified marginal mean. Both use normal coefficient inference and a
chi-square slope Wald test, with no finite-sample degrees of freedom.

```text
xtgee lnhr lnwg, family(gaussian) link(identity) corr(ar1) id(id) time(year)
predict fitted, xb
predict resid, residuals
estimates store ar1_model, covariance(working)
estimates store ar1_entities, covariance(sandwich)
estimates table ar1_model ar1_entities
```

Every entity must have exactly one complete row at each of the same 2–10
consecutive integer periods. Time values must be within ±(2^53−1)
and are checked before numeric conversion. The unweighted numeric design
includes an intercept and up to 32 slopes. The command allows 40,000
candidate rows, 10,000 entities and 20,000,000 row-parameter-squared units.
There must be more entities than coefficients. Estimation groups and sorts
by the supplied keys. The active relation, sample provenance and appended
predictions retain their physical row order. Predictions require the current
numeric predictors. Residuals also require the current outcome. Missing
or nonfinite required inputs produce NULL predictions.

At each update the estimator uses Pearson scale `phi = RSS/N` and divides
the sum of within-entity adjacent residual products by `G(T−1)*phi`.
The resulting rho sets `R[t,s] = rho^abs(t−s)`. Scaled QR solves the pooled
start and the whitened GLS updates. The relative coefficient step must be
at most 1e−12 within 100 updates. A fresh residual-based GLS solve checks
the inverse-bread-scaled score against 1e−10. Invalid samples, rank or scale,
`1−rho² <= 1e−10`, failed convergence, and unestimable sandwich inference
leave data and prior model state intact.

The working covariance is `phi * (sum X' R^-1 X)^-1`. The native sandwich
uses the uncorrected outer-product sum of group influences. On MOM, rho is
0.47959006751, the wage slope is 0.08437767906, and the working and raw
sandwich SEs are 0.01234280623 and 0.03714144377. The working SE agrees at
the author's printed precision. The separate [P4 composition](ar1_gee.md)
uses G/(G−1), giving an adjusted SE of 0.03717640044, comparable to the
historical log. A [separate whole-person bootstrap](ar1_gee_bootstrap.md)
implements 500 refits with explicit time keys. The historical omission of
the time key and bootstrap-vector reporting are tracked in the [companion inventory](gls_inventory.md).

## Reproduce and verify

From the repository root, after building with `cargo build --locked`:

```sh
root="$PWD"
work=$(mktemp -d)
curl -fsSL https://cameron.econ.ucdavis.edu/mmabook/MOM.dat -o "$work/MOM.dat"
sh examples/mma21p1panel/prepare.sh "$work/MOM.dat" "$work/MOM.csv"
(cd "$work" && "$root/target/debug/tabdat-explore-rs" --json \
  -f "$root/examples/mma21p1panel/native_ar1_gee.td" > output.jsonl)
Rscript examples/mma21p1panel/ar1_gee_reference.R "$work/MOM.dat" "$work/reference" --dense-only
python3 examples/mma21p1panel/check_native_ar1_gee.py "$work" "$work/reference" "$work/MOM.dat"
```

The checker pins the publisher data SHA256 and compares all source fields,
current-row means and residuals, the full working correlation and both full
covariance matrices, 28 coefficient and Wald quantities, and both named
snapshots. Base R 4.6.2 supplies an independently solved dense score iteration,
working covariance and all 532 group influences. The checker reconstructs
normal tails and Wald inference and uses absolute tolerances of 1e−11 for
matrix entries, 1e−10 for predictions, and 1e−9 for unscaled inference quantities.
Positive p-values have a relative tolerance of 1e−8, and reference
underflow zeros must agree exactly. Interleaved 32-person inputs generated
by `gaussian_pa_synthetic.py positive|negative` exercise both signs of rho.
Use a fresh directory and the matching `--synthetic` flag for each control.
