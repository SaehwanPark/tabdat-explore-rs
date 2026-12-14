# Named panel Poisson comparisons

The [patents script](mixed_poisson.td) assembles P-REPORT-MIXED from
[§23.3 lines 323–324](https://cameron.econ.ucdavis.edu/mmabook/mma23p1pannonlin.do).
The [individual script](../mma24p2poiscluster/individual_mixed_poisson.td)
assembles I-REPORT-MIXED from [§24.7 lines 131–132](https://cameron.econ.ucdavis.edu/mmabook/mma24p2poiscluster.do).
Run each script in a fresh directory. They run the existing validated analyses,
including their sample guards and prediction exports, and store a snapshot after
each fit. The estimates table appears after every requested fit and export succeeds.

## What changes across columns

For patents, PAT measures the count of patents and LOGR is log R&D. The sample
covers 346 firms in 1975–79. The conditional model uses variation within firms
with positive totals. Its small negative slope contrasts with the positive
marginal slopes. This comparison alone cannot identify a causal effect.

| Stored name | Model | Firms | N | LOGR | SE | Log likelihood |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| poisfe | [Conditional FE](native_conditional_fe.md) | 324 | 1,620 | −0.037764 | 0.032552 | −3659.592559 |
| poisre | [Shared gamma RE](native_gamma_re.md) | 346 | 1,730 | 0.348783 | 0.033225 | −5553.178728 |
| poisrenormal | [Normal log intercept](native_normal_re.md) | 346 | 1,730 | 0.292988 | 0.035019 | −5554.017060 |
| poispa | [Exchangeable GEE](native_poisson_gee.md), working | 346 | 1,730 | 0.559530 | 0.004380 | unavailable |
| poispapan | Same fit, group sandwich | 346 | 1,730 | 0.559530 | 0.032644 | unavailable |

The two GEE columns use one fitted population mean. The model-based calculation
uses fixed scale 1 and the sandwich uses independent firm scores times G/(G−1).
The large SE difference matters when interpreting precision. Both use normal z.
The working correlation is 0.898367. No joint likelihood is assigned to GEE.

For [pharmacy visits](../mma24p2poiscluster/README.md), use the same ten
predictors and source order as the original individual analysis. The wholly
missing row 27,734 is excluded during preparation. The comparison then records
candidate positions in the prepared 27,765-person table. These are people
within communes. The group key carries no time interpretation.

| Stored name | Model | Communes | N | LNHHEXP | INSURANCE | Log likelihood on precise DTA |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| poisre | [Shared gamma RE](../mma24p2poiscluster/individual_gamma_re.md) | 194 | 27,765 | −0.101375 | −0.167595 | −23419.131890 |
| poisfe | [Conditional FE](../mma24p2poiscluster/individual_conditional_fe.md) | 193 | 27,671 | −0.114640 | −0.163603 | −22446.001872 |

In both examples FE conditions on group totals. It removes 22 zero-total firms
(110 rows) or one zero-total commune (94 rows) and has no common intercept.
RE integrates over the group effect and retains zero groups. A likelihood-ratio
test comparing these FE and RE log likelihoods is invalid. R² and residual df
are unavailable. Model-based uncertainty relies on the stated group model.

Gamma RE's mean-one multiplier preserves exp(Xβ) as the marginal mean.
Normal RE's intercept is conditional at a zero log effect. Its marginal log
mean adds σ²/2. The joint covariance includes the log variance coordinate
`lnalpha` or `lnsigma2` and all cross terms. Its printed z statistic tests a
variance of one. See the separate model reports for boundary tests. No table
column adds survey inference or bootstrap uncertainty.

## Run and reproduce

From the repository root, let `$src` contain local copies of the authors'
[pinned patent inputs](inventory.md) and [Vietnam inputs](../mma24p2poiscluster/README.md).
The TabDat scripts require only a prepared CSV. R, Python and the raw files
are used for development verification.

```sh
cargo build --locked --bin tabdat-explore-rs
repo=$PWD
bin="$repo/target/debug/tabdat-explore-rs"
p="$repo/examples/mma23p1pannonlin"
v="$repo/examples/mma24p2poiscluster"
audit="$repo/examples/check_mixed_poisson_reports.py"
work=$(mktemp -d)
sh "$p/prepare.sh" "$src/patr7079.asc" "$work/patents.csv"
(cd "$work" && "$bin" --json -f "$p/mixed_poisson.td" > result.jsonl)
mkdir "$work/ref"
Rscript "$p/conditional_fe_reference.R" "$src/patr7079.asc" "$work/ref/fe"
Rscript "$p/gamma_re_poisson_reference.R" "$src/patr7079.asc" "$work/ref/gamma"
Rscript "$p/normal_re_poisson_reference.R" "$src/patr7079.asc" "$work/ref/normal"
Rscript "$p/exchangeable_gee_reference.R" "$src/patr7079.asc" "$work/ref/gee"
python3 -B "$audit" "$work" "$work/ref" "$src/patr7079.asc" "$src/mma23p1pannonlin.txt" patents
```

For Vietnam, keep DTA and rounded ASCII separate.

```sh
work=$(mktemp -d)
mkdir "$work/ref"
Rscript "$v/dta_reference.R" "$src/vietnam_ex2.dta" "$work/vietnam_individual.csv" --precise
(cd "$work" && "$bin" --json -f "$v/individual_mixed_poisson.td" > result.jsonl)
Rscript "$v/conditional_fe_reference.R" "$work/vietnam_individual.csv" "$work/ref/fe" --csv
Rscript "$v/gamma_re_reference.R" "$src/vietnam_ex2.dta" "$work/ref/gamma" --dta
python3 -B "$audit" "$work" "$work/ref" "$src/vietnam_ex2.dta" "$src/mma24p2poiscluster.txt" dta

work=$(mktemp -d)
mkdir "$work/ref"
python3 "$v/prepare.py" "$src/vietnam_ex2.asc" "$work/vietnam_individual.csv"
(cd "$work" && "$bin" --json -f "$v/individual_mixed_poisson.td" > result.jsonl)
Rscript "$v/conditional_fe_reference.R" "$src/vietnam_ex2.asc" "$work/ref/fe"
Rscript "$v/gamma_re_reference.R" "$src/vietnam_ex2.asc" "$work/ref/gamma"
python3 -B "$audit" "$work" "$work/ref" "$src/vietnam_ex2.asc" "$src/mma24p2poiscluster.txt" ascii
```

Use `--text` in a fresh directory for readable results. Script effects are
ordered. A protected later target stops the comparison and preserves earlier
exports. Reusing an estimate name requires explicitly dropping the old report.

## Evidence and historical gaps

The [auditor](../check_mixed_poisson_reports.py) checks original input hashes,
prepared fields, each selected position and group, coefficient order, all joint
covariance entries, SEs, z, p, applicable likelihoods and the prediction files.
R 4.6.2 independently fits dummy-variable Poisson GLMs, a shared-gamma
likelihood and a normal model by adaptive integration. The GEE reference uses
`gee` 4.13-30 and a separate score calculation. The two-sided GEE p-values
use the normal tail of the reference z. Numerical gates are 1e−9 absolute
for fit fields, 1e−8 for summed likelihoods, 1e−8 relative for p-values and
1e−9 + 1e−10 times magnitude for predictions. These account for independent
convergence, summation and CSV rounding. Counts, memberships, transferred
fit values and names are exact.

- Patents passed 80 reference checks, 8,540 fit-time group assignments across
  five snapshots and 6,920 prediction records. The [compact log](https://cameron.econ.ucdavis.edu/mmabook/mma23p1pannonlin.txt)
  matched 31 populated and 89 empty positions. Ten normal-RE positions remain
  separate. The three estimates and likelihood differ, three SEs print as
  0.000 after missing primary inference, and three statistics are missing.
  The [normal fit audit](native_normal_re.md) explains why those entries cannot
  serve as numerical targets. The historical GEE last digits remain unresolved.
- Both Vietnam modes passed 339 reference checks each, 55,436 group assignments
  and 55,530 prediction records. All 46 printed values and six empty positions
  in the [compact log](https://cameron.econ.ucdavis.edu/mmabook/mma24p2poiscluster.txt)
  agree to half a printed unit. See the [printed Table 24.6 comparison](../mma24p2poiscluster/visit_models.md).
- Text and JSON exports agree byte for byte with each other and with the
  corresponding standalone analyses. [Offline checks](../../tests/mma_panel_poisson_reports.rs)
  use the same R programs with `tests/fixtures/mma23_conditional_fe/source.asc`
  and `tests/fixtures/mma24_individual_gamma_re/input.csv` (both Vietnam
  references with `--csv`). They include a duplicate key and an occupied later
  target. Registry tests cover 24 corrupted states and backend-free reporting.
