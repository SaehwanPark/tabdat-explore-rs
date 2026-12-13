# Between regression on panel means

Use `xtreg ..., be` to ask how people with different average wages differ
in average hours worked. For the 532 men in the 1979–1988 MOM panel, the
slope of mean log hours on mean log wages is 0.06684. Its classical SE is
0.01966 and its HC1 SE is 0.02432. The fitted line associates a 1% wage
difference with about 0.067% higher hours. Persistent differences between
people can confound this association.

```text
xtreg lnhr lnwg, be id(id) time(year)
estimates store classical
xtreg lnhr lnwg, be id(id) time(year) robust
estimates store hc1
estimates table classical hc1
lincom intercept + 2.5*lnwg
test lnwg = 0
predict xb_now, xb
```

The [complete script](native_between.td) recreates the first comparison
in the [manual program](manual_inventory.md) for MMA §21.3.2, Table 21.2.
It checks the native fit against OLS and HC1 on explicit person means.
The original program labels the native slope `lnwg` and its manual
counterpart `avelnwg`. Empty coefficient cells reflect these distinct names.
The final HC1 comparison is an additional check.

## Sample and inference

- Both keys are required. Every source row must have a valid unique
  unit-time pair, even if its outcome or a predictor is missing. Time must
  be an exact finite integer. The [panel result contract](../../docs/reference/command-results.md#between-regression-results)
  gives the types and limits.
- Compute each mean on rows where the outcome and **all** predictors
  are finite together. Units with no such rows drop. Each retained unit
  contributes one equally weighted mean row, including singletons and
  units observed in different years. Time-invariant predictors are usable
  if the mean design has full rank. All fits include an intercept.
- For G units and p slopes, residual df are G−p−1. On MOM this gives
  530 df, even though the panel retains 5,320 source rows. Classical
  uncertainty assumes a common residual variance across independent unit
  means. `robust` applies HC1 with multiplier G/(G−p−1) to mean rows.
  `cluster()` is unsupported. Both use t intervals and a joint slope F
  based on the selected covariance. The mean regression's Gaussian
  profile log likelihood uses RSS/G. It is descriptive under HC1.
- Between R² uses the unit means. Within and overall values are squared
  correlations of y with Xβ after subtracting unit means and on all
  retained levels respectively. These use the same Between slopes.
  Constant vectors have no correlation. A singular slope covariance
  leaves the joint F unavailable.
- `lincom` and `test` use the retained mean regression. `intercept` and
  `_cons` identify the intercept. `predict ..., xb` evaluates the line at
  **current** predictors. Residuals subtract that value from current y.
  JSON preserves keyed mean predictions and residuals at fit time.
  The example averages the current level predictions by person and verifies
  that these equal the fitted values from the explicit mean regression.

## Reproduce

Download the original source, outside the checkout, and use a fresh directory.

```sh
p="$PWD/examples/mma21p1panel"
work=$(mktemp -d)
base=https://cameron.econ.ucdavis.edu/mmabook
curl -fsSL "$base/MOM.dat" -o "$work/MOM.dat"
curl -fsSL "$base/mma21p2panmanual.txt" -o "$work/mma21p2panmanual.txt"
sh "$p/prepare.sh" "$work/MOM.dat" "$work/MOM.csv"
cargo build --locked -p tabdat-explore-rs
bin="$PWD/target/debug/tabdat-explore-rs"
(cd "$work" && "$bin" --text -f "$p/native_between.td")
Rscript "$p/native_between_reference.R" "$work/MOM.dat" "$work/ref"
python3 "$p/check_native_between.py" "$bin" "$work" "$work/ref"
```

The final two steps are development checks. [R 4.6.2](native_between_reference.R)
uses `aggregate`, `lm`, `vcov` and `sandwich` 3.1-1 HC1. The [audit](check_native_between.py)
verifies 170 fit and inference entries, both full covariance matrices
on each sample, 95% intervals, joint F and linear combinations. It checks
every position, group key, mean, fitted value and residual, plus identical
CSV bytes in terminal and JSON runs. An [interleaved control](../../tests/fixtures/mma21_between/unbalanced.csv)
has 18 rows, 14 joint cases and eight contributing units. The independent
QR and t-tail checks use relative 2×10⁻⁹ and absolute 2×10⁻¹¹ for values
near zero. P-values use only the relative bound.

All 33 numbers and nine blank data cells in the
[author comparison](https://cameron.econ.ucdavis.edu/mmabook/mma21p2panmanual.txt)
match at printed precision. Of 20 detailed Between checks, 19 match decimal
input. The slope changes from 0.0668378461 to 0.0668378513 after rounding
inputs to binary32, giving the printed 0.0668379. Full precision is retained
in the native workflow. The [paired bootstrap](bootstrap_matrices.md) and
[manual B200 bootstrap](between_bootstrap.td) have separate sampling rules.
