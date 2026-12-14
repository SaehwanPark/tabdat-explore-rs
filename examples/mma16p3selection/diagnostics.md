# Does the selection correction add independent variation?

In the RAND year-2 sample, the selection and spending equations have
the same 17 regressors. They already explain 95.81% of the variation
in the fitted inverse Mills ratio. The two-step fit relies on the
nonlinearity of the selection correction to distinguish its coefficient
from those of the other columns.

This example follows sections 2C and 2D of the
[original program](https://cameron.econ.ucdavis.edu/mmabook/mma16p3selection.do)
for MMA §16.6, pp. 553–556 and 565. It compares an auxiliary regression,
a design diagnostic and a manual second stage. These measure different
aspects of the same identification concern.

## Run the analysis

Use the [DTA preparation](twopart.md#run-on-the-original-data) through
the checksum. Start in a fresh directory containing `randdata.dta`.
The [script](diagnostics.td) invokes the [dollar comparison](levels.md)
and exports `rand_two_part.csv`, `rand_levels.csv` and
`rand_diagnostics.csv`. Run with `--json` in a second fresh directory for
the full matrices and exact sample positions.

```sh
"$repo/target/debug/tabdat-explore-rs" --text -f "$ex/diagnostics.td"
```

The 69-column final export keeps the original record number alongside
the year-2 position. Records are ordered by that position. The original
probit uses 5,574 records. A single missing education record has already
been excluded. The outcome regression uses the 4,281 positive spenders.

## Inspect the design

The authors invert the stored selection probability to obtain `zprimea`.
Explaining the inverse Mills ratio with this index alone gives R²
0.938332. Adding its square gives 0.999828. Regressing the ratio on the
17 original columns gives 0.958122. All three fits include a constant.
The script reports both native type-7 percentiles and a separate SQL
table using the historical rank convention. At integer Np the latter
averages adjacent values. Otherwise it takes the rank rounded up.

The original matrix calculation uses **all 5,574 rows**, including
nonspenders. Each column, including the intercept, is divided by its
Euclidean length without centering. This is why the Pearson correlation
matrix of the covariates cannot supply the same diagnostic.

| Design | N | Rank | Second largest index | Largest index |
| --- | ---: | ---: | ---: | ---: |
| Original covariates | 5,574 | 18 | 20.990872 | 36.660119 |
| Add fitted ratio | 5,574 | 19 | 24.558474 | 82.333696 |
| Add fitted ratio, positive spenders | 4,281 | 19 | 26.998042 | 83.328093 |
| Manual second stage | 4,281 | 19 | 26.998042 | 83.328093 |
| Add squared manual ratio | 4,281 | 20 | 34.652773 | 161.717408 |

The first two rows reproduce all four published indices. The other
three measure sensitivity to the sample, intermediate precision and
the extra term. The first row is identical when obtained via
`estat condition` after the auxiliary regression and via `condition`
on current columns. On the second row the weakest component contributes
83.6% of the ratio coefficient's design variance and 99.2% of the
intercept's. The ratio is difficult to separate from other columns
despite full numerical rank. An index has no universal significance
cutoff. See the [calculation and JSON contract](../../docs/reference/command-results.md#design-condition-indices).

## Reconstruct the second stage

The manual calculation reuses the identical two-part probit. It stores
its probability and linear prediction as binary32 before dividing the
normal density by the probability. It then stores the ratio and its
square at the same precision. It fits log spending among spenders and
predicts the fitted equation on all rows.

| Estimate | Coefficient | SE | Reference |
| --- | ---: | ---: | --- |
| Corrected two-step ratio | 0.23580476 | 0.50181174 | Normal |
| Manual ratio | 0.23580498 | 0.50237836 | t, 4,262 df |
| Squared ratio in expanded manual model | −1.04335737 | 0.71322654 | t, 4,261 df |

The ordinary second stage treats the generated regressors as fixed.
Use the corrected two-step covariance for two-step inference. Neither
fit here accounts for within-household clustering or establishes causal
identification. The manual and automatic probabilities coincide at stored
precision. The order of rounding changes 1,915 stored ratios by at most
2⁻²³ and 116 stored log predictions by at most 2⁻²¹. The ordinary
second-stage R² moves from 0.136681 to 0.137114 after adding the square.

## Independent checks

Fetch the [four pinned files](twopart.md#check-the-calculation), then run

```sh
python3 -B "$ex/check_diagnostics.py" "$repo/target/debug/tabdat-explore-rs" "$work"
```

The [checker](check_diagnostics.py) reads fresh text and JSON runs and
requires byte-identical exports. The [base R calculation](reference_diagnostics.R)
starts from independent DTA extraction, probit and selection references.
It uses `lm`, `svd` and a second decomposition by `eigen` of the normalized
cross-product. It checks every retained position, 44,592 generated values,
five OLS fits including 1,098 covariance entries, six spectra and 2,131
variance shares. The R round trip prints 15 significant digits. Absolute
bounds allow 3×10⁻¹⁴ for float-stored values and 10⁻¹¹ for fitted log values.
The SVD index bound is 5×10⁻¹². The independent cross-product route
allows 5×10⁻¹⁰ because it squares the condition number. The checker
also verifies both quantile conventions, tails, variance, skewness and
non-excess kurtosis. The earlier [ML extrema discrepancies](levels.md#independent-checks-and-historical-differences)
remain separate.

All 402 directly compared numbers in the two sections agree at printed
precision. These comprise 50 summary cells, 80 detailed fields, four
indices, 20 fit statistics and 248 coefficient, SE, t and p fields.
Separately, 115 of 124 confidence endpoints from R match. The other nine
differ by less than one last displayed unit. The checker pins the affected
terms and sides. For each affected model it intersects the critical-value
ranges that would yield the printed endpoints at the fitted coefficients
and standard errors. The upper ends lie about 2.2×10⁻⁸ to 5.4×10⁻⁸ below
the R critical values. The historical implementation is unresolved. The
endpoint comparison uses R because the ordinary regression result does
not include interval endpoints. No simulation, exclusion restriction
or historical software equivalence is assumed.
