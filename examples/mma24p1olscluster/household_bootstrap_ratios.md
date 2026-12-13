# Household bootstrap ratios for log health expenditure

[Run all three lists](household_bootstrap_ratios.td) from the supplementary
analysis after Table 24.4 in [the Chapter 24 program](https://cameron.econ.ucdavis.edu/mmabook/mma24p1olscluster.do).
Each entry divides an original estimate by its sample standard deviation
across 500 whole-commune pairs refits. Read the six slopes in model order
and the intercept last. The underlying covariance matrices keep their
intercept-first order.

| Model and source list | How the copied groups enter | LNHHEXP, TabDat on precise DTA | LNHHEXP, author log |
| --- | --- | ---: | ---: |
| [Pooled OLS](household_ols_bootstrap.md) `tols` | Resample whole communes, refit one common intercept | 11.764736 | 12.26 |
| [Within FE](household_fe_bootstrap.md) `tfe` | Absorb each copy and normalize the common intercept again | 10.593237 | 10.35 |
| [Feasible RE GLS](household_re_bootstrap.md) `tre` | Recompute the equal-group Between components and group-size-specific transformation for every copy | 12.830203 | 12.88 |

Each fit uses 5,006 households across 194 communes, with 993 missing
outcomes excluded from the 5,999 source rows. The estimates describe
different comparisons. FE uses variation within communes. RE combines
within- and between-commune information under an exogeneity assumption.
The ratios are descriptive. They have no assigned t or normal law.
Independence across communes is assumed. The procedure does not implement
survey strata, unequal inclusion probabilities or an adjustment for few
clusters.

The OLS command includes the [ratio list in CLI JSON](../../docs/reference/command-results.md#bootstrapolsresult)
and terminal text. After the three fits, the script reads the saved FE and
RE summaries and lists `tfe_estimate_over_se` and `tre_estimate_over_se`.
Zero SE or an unrepresentable quotient gives a missing value. The script
ends on the RE summary. Each prediction export belongs to the original
model. Earlier exports remain if a later command fails.

## Reproduce

Use a fresh directory for each source from [the preparation guide](README.md#source-and-preparation).
Obtain the [log](https://cameron.econ.ucdavis.edu/mmabook/mma24p1olscluster.txt)
separately. From the repository root with development Python 3.10+ and R
(`foreign` for DTA), run the following.

```sh
cargo build --locked --bin tabdat-explore-rs
bin="$PWD/target/debug/tabdat-explore-rs"
p="$PWD/examples/mma24p1olscluster"
src=/absolute/path/to/originals
work=$(mktemp -d)
raw="$src/vietnam_ex1.dta"
Rscript "$p/dta_reference.R" "$raw" "$work/source.csv" --precise
for format in json text; do
  mkdir "$work/$format"
  cp "$work/source.csv" "$work/$format/vietnam.csv"
  (cd "$work/$format" && "$bin" "--$format" -f "$p/household_bootstrap_ratios.td" > "result.$format") || exit 1
done
python3 -B "$p/check_household_bootstrap_ratios.py" "$work" "$raw" "$src/mma24p1olscluster.txt" --dta
```

For ASCII use `raw="$src/vietnam_ex1.asc"`, replace the preparation line
with `python3 "$p/prepare.py" "$raw" "$work/source.csv"` and omit `--dta`.
The [auditor](check_household_bootstrap_ratios.py) creates temporary R
references and reuses the component checks.

## Evidence

Both native and historical runs use 500 replications. The native OLS
stream is continuous. FE and RE seed each replication separately and
give every duplicate its own group identity. No historical draw or
duplicate-ID reconstruction is assumed. The [log check](../mma24_bootstrap_tables.py)
propagates the half-last-place intervals of each printed point and SE.
All 21 intervals overlap their own two-decimal ratio cells.

On each source, R refits all three original designs and 1,500 resamples.
For OLS the independent generator supplies 97,000 reference draws.
TabDat exposes the group sizes and all replicate observation counts.
FE and RE export 97,000 ordered draws each, checked individually.
The audit verifies full covariance matrices, all prediction rows and
all 21 terminal and JSON quotients. Division can amplify differences
in small SEs, so the ratio bound is `1e-8 * max(1, abs(reference))`.
Maximum absolute discrepancies were 3.42e−13 for DTA and 3.54e−13 for
ASCII. All nine exports matched byte for byte between output modes and
the separate component runs. A control exercises zero SE, representable
zero, overflow and underflow in both SQL lists.
