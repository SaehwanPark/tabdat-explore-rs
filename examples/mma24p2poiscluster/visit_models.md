# Why the printed pharmacy visit model changes across columns

The [companion program](https://cameron.econ.ucdavis.edu/mmabook/mma24p2poiscluster.do)
flags differences from MMA Table 24.6 (2005, p. 852) despite the same sample size.
The [frequency comparison](visits.md) gives a second sample with a concrete
source rule. Use the people before the only empty record, then retain all
observed people. The printed results match **different parts of the two runs**.

## Run from the repository root

```sh
set -eu
cargo build --locked --release -p tabdat-explore-rs
p="$PWD/examples/mma24p2poiscluster"
bin="$PWD/target/release/tabdat-explore-rs"
work=$(mktemp -d)
echo "$work"
cd "$work"
base=https://cameron.econ.ucdavis.edu/mmabook
curl -fsSL "$base/vietnam_ex2.dta" -o vietnam_ex2.dta
"$bin" --json -f "$p/visit_models.td" > visit_models.jsonl
```

[The script](visit_models.td) calls [the same five fits](visit_fits.td) twice.
Run with `--text` instead in another fresh folder to see both tables.
`first_fitted.csv` and `all_fitted.csv` retain physical source positions, the
original covariates and three fitted means. The first comparison is printed
and exported before its five stored names are released. The full sample
remains active with the gamma model and five stored estimates. Run in a fresh
session. A name or file collision stops execution. Successful prior exports
persist.

## Independent check

In the same shell use R (tested with 4.6.2), `foreign` and `jsonlite`.

```sh
curl -fsSL "$base/mma24p2poiscluster.txt" -o mma24p2poiscluster.txt
Rscript "$p/check_visit_models.R" visit_models.jsonl
```

[The checker](check_visit_models.R) pins both files by SHA-256. It runs
independent R fits from the DTA for [pooled Poisson](reference.R),
[dummy-variable Poisson with conditional inference](conditional_fe_reference.R)
and [the integrated shared-gamma likelihood](gamma_re_reference.R).
It checks the two named reports against their fits and the R references,
including the full joint covariance, log dispersion, likelihood conventions,
sample positions and group IDs. Both exports are compared row by row.
All **54 signed z statistics** in the five detailed
[Stata log](https://cameron.econ.ucdavis.edu/mmabook/mma24p2poiscluster.txt)
blocks agree at the displayed precision. See the [pooled audit](README.md)
for the last-place discrepancy in the clustered ACTDAYS standard error.

Positions, counts, group labels, codes and missingness are exact. Decimal
readback of original binary32 age and log expenditure allows 4e-16 times
`max(1, abs(x))`. The existing independent-fit bounds are 1e-9 absolute for
point estimates, fitted means, covariance cells, SEs and z, 1e-8 absolute for
summed log likelihoods and 1e-8 relative for normal tail probabilities.
They accommodate different likelihood solvers, summation order and decimal
round trips. Variance multipliers agree to 1e-14. Small
[CLI controls](../../tests/mma24_visit_models.rs) check differing FE exclusions,
failed fits, protected exports and matching text and JSON results.

## What each comparison can explain

The three pooled columns use one mean and report information-based,
individual-score and commune-score inference. The two sandwich estimates
apply `n/(n-1)` and `G/(G-1)` respectively. Use the book's order of FE then
RE here. The companion program displays RE first.

| Sample and fit | N | Log likelihood | Log household measure | Insurance |
| --- | ---: | ---: | ---: | ---: |
| First segment, pooled | 27,733 | −25,266.718 | 0.0782 | −0.2455 |
| First segment, conditional FE | 27,639 | −22,431.198 | −0.1149 | −0.1601 |
| First segment, gamma RE | 27,733 | −23,404.315 | −0.1017 | −0.1641 |
| All observed, pooled | 27,765 | −25,281.786 | 0.0787 | −0.2486 |
| All observed, conditional FE | 27,671 | −22,446.002 | −0.1146 | −0.1636 |
| All observed, gamma RE | 27,765 | −23,419.132 | −0.1014 | −0.1676 |

The first segment recovers **all 11 printed pooled coefficients** when
truncated toward zero at three decimals. Only three agree under nearest
rounding. The complete sample explains all three printed observation counts
and the integer parts of all three negative log likelihoods. Nearest-integer
rounding gives 25,282 for the pooled model.

| Printed comparison | First segment | All observed |
| --- | ---: | ---: |
| Coefficients, nearest thousandth, pooled / FE / RE | 3 / 2 / 2 | 3 / 2 / 4 |
| Coefficients, truncate, pooled / FE / RE | 11 / 2 / 2 | 6 / 4 / 2 |
| Pooled absolute z, nearest hundredth, information / row / commune | 2 / 2 / 0 | 10 / 11 / 0 |
| FE / RE absolute z, nearest hundredth | 0 / 0 | 0 / 0 |

There are 11 mean parameters each in pooled and RE, and 10 slopes in FE.
The RE dispersion parameter is additional. The only full-sample ordinary
z discrepancy is education (10.89 versus 11.10). Omitting the finite-group
factor in the score sandwich of equation (24.45) still matches zero of eleven
cluster statistics in each sample. For every printed absolute statistic `t`
and computed magnitude `z`, a common multiplier must lie between
`(t - 0.005)/z` and `(t + 0.005)/z`. For all observed people the largest lower
bound exceeds 1.150 while the smallest upper bound is below 0.966.
No common adjustment can reconcile this column.

## Interpretation

The household log measure changes sign between the pooled and the conditional
model on both samples. FE conditions on each commune total, leaving 193
communes and no intercept. One zero-total commune with 94 people has missing
FE predictions. RE integrates a shared mean-one gamma effect and retains
all 194 communes. Its exported fitted means are marginal. The three
likelihoods treat totals differently, so do not rank these columns by raw
likelihood. The [source definitions](../mma24p1olscluster/summary.md) also
limit interpretation of the log measure and age. These comparisons establish
neither the historical estimation procedure nor a causal income effect.
