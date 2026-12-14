# How much does a sustained change in R&D matter for patent counts?

The second-last row of MMA Table 23.1 (pp. 794–795) replaces log R&D
in equations (23.31) and (23.32) with six terms, current log R&D and
five annual lags. A 1% increase sustained over all six dates is associated
with approximately the sum of the six coefficients in percent more patents.
These are model associations. The regressors alone do not identify a causal effect.

[Run all four models](distributed_lags.td) with the original
[346 firm histories](https://cameron.econ.ucdavis.edu/mmabook/patr7079.asc).
Set `$src` to the directory with the [pinned data](inventory.md) and start
in the repository root.

```sh
cargo build --release --locked --bin tabdat-explore-rs
p="$PWD/examples/mma23p1pannonlin"
bin="$PWD/target/release/tabdat-explore-rs"
work=$(mktemp -d)
sh "$p/prepare.sh" "$src/patr7079.asc" "$work/patents_decade.csv" --full-decade
(cd "$work" && "$bin" --json -f "$p/distributed_lags.td" > out.jsonl)
cat "$work/lag_sums.csv"
```

Use `--text` in a second fresh directory for readable reports. The two
[preparation exports](decade_preparation.md) include all 3,460 firm-years
then the 1,730 rows for 1975–79. The 1975 row uses R&D back to 1970 within
the same firm. The outcome is the original patent **count**, including
337 zeros. The half-patent substitution in the log plot has no role here.
The script checks unique keys, complete histories and all 346 firms.
Existing exports are protected. Earlier successful writes survive a later failure.

## Reading the results

| Model | N | Current coefficient | Six-term sum | SE of sum | 95% interval | Five-lag Wald χ² | Printed sum |
| --- | ---: | ---: | ---: | ---: | --- | ---: | ---: |
| Pooled Poisson | 1,730 | 0.0096 | 0.7040 | 0.0469 | 0.6121 to 0.7959 | 17.198 | 0.486 |
| Exchangeable GEE | 1,730 | 0.1265 | 0.6421 | 0.0349 | 0.5737 to 0.7106 | 56.471 | 0.460 |
| Shared gamma RE | 1,730 | 0.1713 | 0.6303 | 0.0300 | 0.5714 to 0.6891 | 158.088 | 0.546 |
| Conditional FE | 1,620 | 0.0191 | −0.0540 | 0.0477 | −0.1474 to 0.0394 | 11.711 | 0.313 |

The [companion program](https://cameron.econ.ucdavis.edu/mmabook/mma23p1pannonlin.do)
creates the five lags at lines 128–132. It leaves `xextra` empty on line
165 and fits the simple models. It gives no fitted lag coefficients or
additional controls with which to explain the four discrepancies. The printed
FE sum even changes sign. We retain the stated six-term specification and
report the discrepancy. The NLS sum is blank in print.

After each fit, these commands answer two different questions.

```text
lincom logr + logrl1 + logrl2 + logrl3 + logrl4 + logrl5
test logrl1 logrl2 logrl3 logrl4 logrl5
```

For FE the total elasticity is imprecise (z = −1.133, two-sided p = 0.2572).
The five lag coefficients jointly differ from zero at 5% (χ² with 5 df,
p = 0.0390). Lag coefficients can have opposite signs. Rejecting the
joint exclusion does not establish a positive sum.

- Pooled and GEE inference uses firm scores with the 346/345 correction.
  GEE uses the sandwich with exchangeable working correlation 0.88733.
- The gamma model uses inverse joint observed information, including
  `_cons` and `lnalpha`. FE conditions on each firm's total and uses
  inverse conditional information. All 110 rows from the 22 zero-total
  firms are excluded only for FE. Its fitted counts allocate the observed
  totals, so they are in-sample conditional quantities.
- The normal interval uses the full quadratic form of the sum weights
  and the selected covariance. All tests use asymptotic references.
  Neither `lincom` nor `test` needs access to the current rows. A singular
  restriction leaves the retained fit available for other questions.

`lag_predictions.csv` contains the ordered design and four fitted columns,
with 110 blank FE cells. `estimates table` keeps the individual estimates
in `lag_terms`. `lag_sums.csv` records N, the current slope and the sum.
The four `LincomResult` and `TestResult` reports in `out.jsonl` supply
the uncertainty and tests. The final active table is `lag_sums`.

## Independent checks

Run the second block after the first with R 4.6.2 and `gee` 4.13-30
available to R. These programs are only used for verification.

```sh
Rscript --vanilla "$p/decade_preparation_reference.R" "$src/patr7079.asc" "$work/history"
Rscript --vanilla "$p/distributed_lags.R" "$work/history/selected.csv" "$work/reference"
python3 -B "$p/check_distributed_lags.py" "$src/patr7079.asc" "$work" "$work/reference"
Rscript --vanilla "$p/distributed_lags.R" --fixture crates/tabdat-stats/tests/fixtures/normal_poisson/multivariate
```

The [R reference](distributed_lags.R) starts from independently indexed
histories. It uses Poisson GLMs for pooled and 324 firm-intercept fits,
reconstructs GEE bread and firm scores, and maximizes a negative-binomial
firm-total likelihood times the conditional multinomial allocation. The
gamma information inverse also agrees with numerical score derivatives
within 1e−8. The [checker](check_distributed_lags.py) verifies the input hash,
row membership, coefficients, SEs, 247 covariance entries including both
GEE matrices, all 6,920 prediction cells, the four contrasts and tests.
Numeric allowances accommodate separate convergence rules and decimal
serialization. Absolute limits are 1e−12 for inputs, 1e−10 for covariance,
1e−9 for estimates and 1e−8 for fitted counts and Wald statistics, with
1e−10 relative allowance on computed values. Tail areas use only 1e−8
relative tolerance, including the smallest at about 1e−97.

The last command also reproduces the multivariate runtime test constants
for 40 synthetic firms with one to five observations each. It combines
dummy GLM and gamma fits with the [independent normal integration reference](../../crates/tabdat-stats/tests/fixtures/normal_poisson/multivariate/README.md).
For either RE model, testing the log mixing parameter against zero tests
variance one. The zero-variance boundary has its own likelihood-ratio
reference in the model report.
