# Chapter 21 pooled hours and wages reports

[gee_p4.td](gee_p4.td) reproduces the two coefficient tables in the
[fourth author program](gls_inventory.md) on the same 532 people observed
in 1979–1988. For each working correlation it estimates a population-averaged
regression of log hours on a constant and log wages. It saves two columns
per fit, so every pair shares its coefficients and observations.

## Run

Place `MOM.dat` in a local source directory. The independent log comparison
also needs `mma21p4pangls.do` and `mma21p4pangls.txt`. The
[source inventory](gls_inventory.md) links the files and records their digests.
Run from the repository root in a fresh working directory.

```sh
source_dir=/absolute/path/to/author-files
repo=$PWD
work=$(mktemp -d)
ex="$repo/examples/mma21p1panel"
cargo build --locked -p tabdat-explore-rs
sh "$ex/prepare.sh" "$source_dir/MOM.dat" "$work/MOM.csv"
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --text -f "$ex/gee_p4.td")
```

Use `--json` in a fresh directory for full precision. The script verifies
source positions, unique keys, all eight input fields and complete ten-year
panels before estimation. It reports the data description and summaries
then exports `panel_gee_p4_predictions.csv` in original row order. Existing
destinations are protected. Both the terminal and saved models report
the group correction. To compare the four sandwich columns in an interactive
session after running the script, enter

```text
estimates table indrob exchrob ar1rob unstrrob
```

| Working correlation | Wage slope | Working SE | Adjusted unit SE | Adjusted p |
| --- | ---: | ---: | ---: | ---: |
| Independent | 0.082744 | 0.009123 | 0.029268 | 0.0047 |
| Exchangeable | 0.119547 | 0.013651 | 0.051543 | 0.0204 |
| AR(1) | 0.084378 | 0.012343 | 0.037176 | 0.0232 |
| Unstructured, pooled pivots | 0.091002 | 0.013771 | 0.050134 | 0.0695 |

### Read the uncertainty

The working variance assumes each chosen correlation structure. The unit
sandwich permits within-person dependence and assumes independent people.
`sandwich(adjusted)` multiplies that entire covariance matrix by G/(G−1).
Here G is 532. SEs increase by the square root of 532/531 relative to
the raw sandwich. The reported two-sided tests still use normal z, with
chi-square for the joint slope test. There is no residual Student t
reference. The correction alone does not ensure reliable inference with
few independent groups.

The point estimates suggest a positive association. The adjusted 95%
interval includes zero only for the last specification. Its
[pooled-pivot calculation](pooled_pivot.md) uses all years for scale and
moments, while 1983 has zero weight in the coefficient score. Read its
inference conditional on that selection. To examine the default
period-standardized fit and raw sandwich, use the
[baseline comparison](gee_comparison.md).

## Verify

```sh
Rscript --vanilla "$ex/gee_p4_reference.R" "$source_dir/MOM.dat" "$work/ref"
python3 "$ex/check_gee_p4.py" "$repo/target/debug/tabdat-explore-rs" "$source_dir" "$work/ref"
```

The [reference](gee_p4_reference.R) runs QR and dense group-score checks
for all four working assumptions. The [auditor](check_gee_p4.py) tests
all eight saved samples, both full covariance matrices for each fit, normal
intervals and tests, slope Wald tests, 42,560 source fields and 42,560
fitted values and residuals. It also compares the exports byte for byte.
Covariance and scale use 1e−11 absolute tolerance, predictions 1e−10 and
other fit values 1e−9 to allow summation and QR differences. Nonzero p-values
use 1e−8 relative tolerance.

All 40 source summary entries and all 40 populated comparison cells agree at
printed precision. The 56 blank statistics remain unavailable, including
likelihood, R² and residual degrees of freedom. Of 120 detailed fit entries,
116 agree directly. Reading the two model columns through binary32 reconciles
the independent wage slope printed twice, its adjusted upper endpoint and
the adjusted intercept lower endpoint. The program retains double precision.
The last unstructured convergence update differs in the final digit. The
source table labels conflict. [Run the three bootstrap listings](gee_bootstrap_matrices.md)
to inspect each refit and the source's missing unstructured result.
