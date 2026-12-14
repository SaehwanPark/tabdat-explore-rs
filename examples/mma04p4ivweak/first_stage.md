# Instrument relevance after 2SLS

[Table 4.5](table_4_5.md) fits the author's earnings equation and checks
the printed results. [This extension](first_stage.td) uses the same data,
sample order, float storage and instruments. It also investigates the
minimum eigenvalue mentioned in section B of the [original program](https://cameron.econ.ucdavis.edu/mmabook/mma04p4ivweak.do).
The authors did not compute it there.

## Run the diagnostics

From the repository root, with the original `DATA66.dat` and `DATA66.dct`
as in the [Table 4.5 instructions](table_4_5.md), run

```sh
source_dir=/path/to/original/files
cargo build --locked --bin tabdat-explore-rs
example="$PWD/examples/mma04p4ivweak"
binary="$PWD/target/debug/tabdat-explore-rs"
work=$(mktemp -d)
awk -f "$example/data66_to_csv.awk" "$source_dir/DATA66.dat" > "$work/DATA66.csv"
(cd "$work" && "$binary" --text -f "$example/first_stage.td")
```

Use `estat firststage` immediately after an `ivregress 2sls` command
or later while the same model is retained. The observations, controls,
instruments and cluster groups come from that fit. The command leaves
the fit and the active data unchanged. `--json` returns a `FirstStageResult`.
See the [field contract](../../docs/reference/command-results.md#linear-inference-fields-and-conventions).

## Why the original minimum eigenvalue is unavailable

The first three excluded-instrument tests on the 3,010 selected records are

| Equation | Partial R² | Shea partial R² | Classical F(3, 2980) | HC1 Wald F(3, 2980) |
|---|---:|---:|---:|---:|
| `grade76` | 0.008056 | 0.006408 | 8.06710 | 8.48989 |
| `exp76` | 0.640794 | 0.087626 | 1772.02745 | 1759.10229 |
| `expsq76` | 0.608260 | 0.082940 | 1542.36031 | 1179.77774 |

The classical tests match the inline 2SLS report. HC1 uses the first-stage
residuals and sample correction. Schooling still has the lowest partial R².
Tests of joint exclusion do not establish instrument validity or give
weak-IV-robust coefficient inference.

Every selected record satisfies `grade76 + exp76 = age76 - 6`.
The constant and `age76` are in the instrument matrix. Removing their
linear projection makes the schooling and experience disturbances sum
to zero. The three disturbances span just two dimensions. Individual
first-stage F tests exist, but the usual inverse of the joint disturbance
covariance does not. TabDat returns `singular_first_stage_residuals`
for the classical minimum eigenvalue. The structural 2SLS design still
has full rank.

## Recovering the same structural effect with two endogenous variables

After checking the identity row by row with `assert`, substitute
`exp76 = age76 - 6 - grade76` in the equation. Keep `expsq76` unchanged.
Include `age76` as an exogenous regressor and use `col4` and `agesq76`
as the two remaining excluded instruments. This preserves the instrument
space and the fitted wage equation. The first-stage nulls change.

| Equation | Classical F(2, 2980) | HC1 Wald F(2, 2980) |
|---|---:|---:|
| `grade76` | 11.17355 | 11.33159 |
| `expsq76` | 80.14710 | 70.20491 |

**Only in this two-equation representation** the classical Cragg–Donald
minimum eigenvalue on the F scale is 6.01496230. No critical values or
instrument-strength decision are attached to it. The new schooling slope
equals the old schooling slope minus the old experience slope. The new age
slope equals the old experience slope. Run `lincom grade76 + age76` to
recover 0.13244845 with classical SE 0.04934188 or HC1 SE 0.04878509.
This is conventional inference. See the [separate AR workflow](README.md)
for a homoskedastic projection that leaves both experience coefficients free.

## Independent checks

The [Stata postestimation manual](https://www.stata.com/manuals/rivregresspostestimation.pdf),
examples 3 and 4 and the methods for `estat firststage`, supplies a separate
check on the definition and scaling. Download the [housing data](https://www.stata-press.com/data/r19/hsng.dta)
to `"$work/hsng.dta"`. The [housing script](first_stage_hsng.td) uses the
first region as the base and the same 50 observations. The additional HC1
and division-clustered fits illustrate the covariance choices. Nine divisions
give only eight denominator df for CR1, so the large-group approximation
deserves caution.

```sh
(cd "$work" && "$binary" --text -f "$example/first_stage_hsng.td")
python3 -B "$example/check_first_stage.py" "$binary" "$source_dir" "$work/hsng.dta"
```

The [development checker](check_first_stage.py) verifies file hashes and
runs both scripts in text and JSON. R uses [independent fixed-width input](reference_table_4_5.R)
and a direct decode of the pinned housing data block. The [reference](reference_first_stage.R)
and [synthetic calculations](../../crates/tabdat-stats/tests/fixtures/first_stage_report.R)
use OLS QR, squared residual correlations, score sums grouped before
forming CR1 covariance and generalized eigenvalues of the two cross-products.
The housing roots round to 13.2978 with one endogenous regressor and 2.51666
with two. All 11 numerical comparisons use half the last printed unit.

The reference checks 17 first-stage rows, three defined roots, the singular
case and both sets of 30 coefficients and 900 transformed covariance entries.
The intercept adjustment adds six times the new age coefficient. With age
and its square in original units, HC1 covariance formed through a sandwich
and through the QR influence matrix gives F relative differences below
1.7e-10. The checker allows 4e-10 relative on those F values and 3e-8
relative on the corresponding small F tails. Replacing age by age minus
29 and recomputing its square preserves the instrument space. This
additional check requires agreement within 2e-11 relative for F and 2e-10
for its tail, including probabilities near 1e-30.
