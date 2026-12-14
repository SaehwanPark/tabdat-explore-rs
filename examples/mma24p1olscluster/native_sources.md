# Vietnam source files and clustered fits

Reopen a labelled dataset and fit the same model after file conversion.
The [household script](households.td) follows program lines 55–77, and
the [individual script](../mma24p2poiscluster/individuals.td) follows the
data preparation in lines 60–86. Both then fit the corresponding pooled
model with commune clustering. See the [source inventory](inventory.md#pinned-sources)
for program and log hashes. The two surveys have no individual-to-household
link in this workflow.

## Run from the repository root

Use a fresh working directory. The scripts refuse to overwrite existing
files. They use only the two original Stata inputs. To see readable results,
choose `--text` on a separate run in a new directory.

```sh
set -eu
cargo build --locked --release -p tabdat-explore-rs
bin="$PWD/target/release/tabdat-explore-rs"
h="$PWD/examples/mma24p1olscluster"
i="$PWD/examples/mma24p2poiscluster"
work=$(mktemp -d)
base=https://cameron.econ.ucdavis.edu/mmabook
for f in vietnam_ex1.dta vietnam_ex2.dta
do
  curl -fsSL "$base/$f" -o "$work/$f"
done
(cd "$work" && "$bin" --json -f "$h/households.td" > households.jsonl)
(cd "$work" && "$bin" --json -f "$i/individuals.td" > individuals.jsonl)
(cd "$work" && "$bin" --text -c 'use households.dta' -c 'label list' \
  -c 'summarize LNEXP12M HHEXP')
printf '%s\n' "$work"
```

| Output | Purpose |
| --- | --- |
| `households.dta` | The eight renamed source fields, six variable labels, two attached dictionaries and `HHEXP = exp(LNHHEXP)`. Keep all 5,999 rows including 993 missing outcomes. |
| `households.csv` | The eight fields in the original text export order. `FARM` and `EDUC` are the decoded category names. `HHEXP` is omitted. |
| `individuals.dta` | All 12 numeric fields after six renames. The wholly missing record remains in position 27,734 of 27,766. |
| `individuals.csv` | The 12 fields in the program's export order. The wholly missing row has 11 commas. |

Each script emits `datasignature` reports before saving and after reloading. The [checker](check_native_sources.R) requires equal signatures.
The scripts use [Stata 118 storage](../../docs/reference/command-results.md#saving-stata-files)
for the binary output. The text output is CSV with a header, one record per
line and blank missing fields. It retains enough digits to recover the source
floats. The publisher's line wrapping, dot missing codes and rounded decimals
are checked separately.

## Interpret the two fits

Both regressions have an intercept and no weights. Category codes enter
numerically. The household fit uses `LNHHEXP AGE SEX HHSIZE FARM EDUC`
and outcome `LNEXP12M`. The individual Poisson log mean uses `LNHHEXP
INSURANCE SEX AGE MARRIED ILLDAYS ACTDAYS INJURY ILLNESS EDUC` for
`PHARVIS`. The program maps `lnhhinc` to `LNHHEXP` on the individual
file. That name alone does not establish a common expenditure measure
across files.

| Fit | Rows | Communes | `LNHHEXP` | Cluster SE | 95% interval |
| --- | ---: | ---: | ---: | ---: | ---: |
| Household OLS | 5,006 | 194 | 0.670233 | 0.052854 | 0.565988 to 0.774478 |
| Individual Poisson | 27,765 | 194 | 0.078686 | 0.047205 | −0.013834 to 0.171206 |

A 1% increase in the household level regressor is associated with about
0.67% higher fitted spending on the geometric scale, holding other columns
fixed. The estimated elasticity of expected pharmacy visits is 0.079 and
its interval includes zero. Clustering changes uncertainty. It supplies
neither causal identification nor survey weights.

For `G` communes, sum the row scores within each commune. OLS uses
`G/(G−1) × (N−1)/(N−K)` with seven parameters and a Student t reference
with 193 degrees of freedom. Poisson uses `G/(G−1)` with eleven parameters
and a standard normal reference. Neither model uses the generated `HHEXP`
level. See [household comparisons](household_comparisons.md),
[individual distributions](../mma24p2poiscluster/individual_distributions.md)
and [the sample differences in Table 24.3](summary.md).

## Verify the published files independently

In the same shell use R 4.6 with `readstata13` and `jsonlite`. The verifier
pins both original [household](README.md#source-and-preparation) and
[individual](../mma24p2poiscluster/README.md#source-design-and-execution)
data files, both ASCII versions and both logs by SHA-256.

```sh
for f in vietnam_ex1.asc vietnam_ex2.asc mma24p1olscluster.txt mma24p2poiscluster.txt
do
  curl -fsSL "$base/$f" -o "$work/$f"
done
Rscript --vanilla "$h/check_native_sources.R" "$work" "$work"
```

- Check all 20 source descriptors, 41 rows of variable-wise summaries,
  nine type-7 percentiles and the observed visit distribution. Use original
  float storage for the log's generated `HHEXP` and double precision for
  the native level. Printed numbers use half a displayed decimal unit
  plus one millionth of that unit for rounding.
- Compare each of the 381,184 exported positions to both the original
  data and the wrapped text, including missingness, ordering and category
  text. Check every archived input value exactly. Check the generated
  exponential with a relative allowance of `2e-15` for math libraries.
- Fit QR least squares and Poisson IRLS independently. Check complete
  cases, cluster membership, every coefficient, covariance entry, standard
  error, test statistic, p-value, Poisson limit and the two `lincom`
  intervals. Use `1e-10 + 1e-10 × |reference|` for the different linear
  solvers and score reductions. Summary reductions use `1e-10 + 1e-12 ×
  |reference|`. Maximum absolute coefficient and covariance differences
  were below `3.7e-13` on the two sources.
- [Offline tests](../../tests/mma24_native_sources.rs) reuse both synthetic
  references, exercise a missing category mapping and protect a pre-existing
  destination. An error stops later commands. Files completed earlier remain
  available. The source DTA files are read only.
