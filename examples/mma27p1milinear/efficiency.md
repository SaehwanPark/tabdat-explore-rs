# How does the number of imputations affect efficiency?

With 10 imputations and an assumed fraction of 0.30, equation 27.19 on
p. 935 gives `1 / (1 + 0.30 / 10) = 0.9708737864`. Table 27.1 displays
0.970. Ordinary rounding gives 0.971.

## Reproduce Table 27.1

The [nine input pairs](mi_scenarios.csv) and [script](efficiency.td) are
self-contained. Run from the repository root.

```sh
set -eu
cargo build --locked --release -p tabdat-explore-rs
p="$PWD/examples/mma27p1milinear"
bin="$PWD/target/release/tabdat-explore-rs"
work=$(mktemp -d)
echo "$work"
cd "$work"
cp "$p/mi_scenarios.csv" .
"$bin" --text -f "$p/efficiency.td"
```

For a different grid, supply unique pairs of whole numbers in
`mi_scenarios.csv` in another fresh directory. Use at least two imputations
and percentages from 0 to 100, both as signed 64-bit integers.
`mi_efficiency.csv` contains every pair in ascending order. The preview
shows the first nine. Reusing a destination stops the export.

## Which precision should I use?

For `m` imputations and a percentage `p`, the script uses the ratio
`100m / (100m + p)`. Read `efficiency` for the unrounded estimate. Use
`truncated` and `rounded` to compare display conventions. All nine printed
values agree when dropping digits beyond the third decimal. Three differ
under rounding to the nearest thousandth.

| Imputations | Percentage | Truncated | Rounded |
| ---: | ---: | ---: | ---: |
| 3 | 10 | 0.967 | 0.968 |
| 10 | 30 | 0.970 | 0.971 |
| 20 | 50 | 0.975 | 0.976 |

As an extension, `at_least_95` compares the exact ratio with 0.95.
`minimum_m_for_95` is the smallest allowed integer satisfying `100m ≥ 19p`.
For 10%, 30% and 50% the respective values are 2, 6 and 10. This is a
sensitivity calculation under the supplied fraction.

The table uses hypothetical percentages missing. In an actual analysis,
[Rubin pooling](rubin_pooling.md) estimates the fraction of missing
information **for each parameter**. It can differ from the proportion of
records with missing values. Relative efficiency compares finite imputation
with the limit as the number of imputations increases. It cannot establish
that the imputation model is suitable or its chain has converged.
See the [SAS MIANALYZE variance formulas](https://support.sas.com/documentation/onlinedoc/stat/142/mianalyze.pdf#page=19)
and the [chain diagnostics](chain_diagnostics.md).

[Offline tests](../../tests/mma27_rubin_pooling_workflow.rs) check the printed
grid, then use exact integer quotients and remainders and a direct threshold
search over 6,464 scenarios. This includes 0%, 100% and the largest signed
64-bit imputation count. Counts, threshold decisions and decimal displays
must match exactly. The double calculation allows 3e-16 absolute difference
between algebraically equivalent expressions. Tests also cover invalid rows,
duplicate keys and existing exports.
