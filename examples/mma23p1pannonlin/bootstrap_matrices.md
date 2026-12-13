# Patent bootstrap standard errors in program order

[Run all four matrices](bootstrap_matrices.td) for P-BOOT-DISPLAY,
[MMA §23.3 lines 310–313](https://cameron.econ.ucdavis.edu/mmabook/mma23p1pannonlin.do).
The program lists the slope on log R&D before the intercept. Conditional
fixed effects have no common intercept. The program saves a fifth
[NLS result](exponential_nls_bootstrap.md) without listing it here.

| Name | Whole-firm resampling | Firms per draw | LOGR SE | Intercept SE | Author LOGR SE | Author intercept SE | Author usable B |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| poisbootse | [Pooled Poisson](pooled_poisson_bootstrap.md) | 346 | 0.04924894 | 0.15146818 | 0.04730061 | 0.14174498 | 500 |
| poisfebootse | [Conditional FE](conditional_fe_bootstrap.md) | 324 | 0.10520644 | — | 0.10670389 | — | 500 |
| poisrebootse | [Shared gamma RE](gamma_re_bootstrap.md) | 346 | 0.11853817 | 0.40841475 | 0.11941272 | 0.43847813 | 500 |
| poispabootse | [Exchangeable GEE](exchangeable_gee_bootstrap.md) | 346 | 0.04188961 | 0.13906249 | 0.10729042 | 0.29402327 | 338 |

All four TabDat matrices use 500 successful whole-firm draws.
The native GEE bootstrap SE for LOGR exceeds the
[firm-score sandwich](gee_comparison.md) SE of 0.032644. The gap from the
old bootstrap is much larger. Different resampling laws, group definitions
and failures can materially change the reported precision.

## Run

Set `$src` to the directory holding the [pinned original inputs](inventory.md).
Use a fresh working directory for each full run.

```sh
cargo build --locked --bin tabdat-explore-rs
repo=$PWD
p="$repo/examples/mma23p1pannonlin"
bin="$repo/target/debug/tabdat-explore-rs"
work=$(mktemp -d)
sh "$p/prepare.sh" "$src/patr7079.asc" "$work/patents.csv"
(cd "$work" && "$bin" --json -f "$p/bootstrap_matrices.td" > result.json)
```

Use `--text` instead for readable tables. This runs 2,000 refits and can
take several minutes. The script first runs the four constituent analyses.
It keeps their ordered draws in four `*_bootstrap_draws.csv` files, then
reactivates the corresponding named tables within the session. No external
analysis software is used to produce the matrices. A failure aborts the
remaining commands. Existing files are protected and earlier exports stay
in place. Run in a fresh session to avoid replacing same-named intermediate tables.

The cohort contains all 1,730 firm-years in 1975–79. Conditional FE first
excludes 22 firms with zero patent totals, leaving 1,620 rows. Each draw
samples firms with replacement, retaining all five years. Repeated selections
are distinct copies. Each component uses its established per-replicate
xoshiro256++ stream with SplitMix64 seed 10001 + r − 1 and rejection
sampling. The independent-cluster assumption is at firm level. See the
individual analyses for numerical, specification and failure limits.

A replicate's coefficient is repeated on every sampled copy. The reporting
step checks 500 distinct finite fits, one per replicate number, before
computing their sample standard deviation with denominator 499 in replicate
order. The gamma log variance is re-estimated and GEE correlation is
updated within every replication. The displayed columns follow the two
mean parameters requested by the authors.

## Independent evidence

For development, use the Python standard library, R 4.6.2 and R `gee` 4.13-30.
The checker uses each component's original gate for sample membership,
copy order, parameter definitions, uncertainty and prediction checks.
Its final matrices must equal the component SEs exactly and be within
1e−9 of independent R, allowing for the separate nonlinear solver stops.
It also checks all seven historical list entries against the more coarsely
printed bootstrap tables in the [author log](https://cameron.econ.ucdavis.edu/mmabook/mma23p1pannonlin.txt).
The historical and native random streams are separate.

```sh
mkdir "$work/ref"
for g in 346 324; do
  python3 -B "$p/conditional_bootstrap_draws.py" 10001 "$g" 500 "$g" "$work/ref/draws$g.csv"
done
for method in pooled conditional gamma_re exchangeable_gee; do
  g=346
  if [ "$method" = conditional ]; then g=324; fi
  Rscript "$p/${method}_bootstrap_reference.R" "$src/patr7079.asc" \
    "$work/ref/draws$g.csv" "$work/ref/$method"
done
python3 -B "$p/check_bootstrap_matrices.py" "$work" "$work/ref" \
  "$src/patr7079.asc" "$src/mma23p1pannonlin.txt"
```

The [auditor](check_bootstrap_matrices.py) processes 681,000 ordered
selections, 2,000 R refits and seven displayed SEs. Optional `--text DIR`
compares a second run saved in `DIR/result.text` and all four CSVs.
[Offline tests](../../tests/mma23_bootstrap_matrices.rs) use the exact
report commands with deterministic repeated entries. They check the
B−1 divisor, coefficient and matrix order, missing, nonfinite, conflicting
and shifted replicate IDs, and a duplicate firm-year in the first script.

## Why 338 usable values matter

The author's PA bootstrap table requests 500 draws and shows 338 usable
values for both coefficients. The original program does not specify an
explicit new ID for each duplicate. The [sensitivity script](gee_bootstrap_identity_probe.R)
tests two alternative conventions on the same 500 prescribed native draws.

```sh
Rscript "$p/exchangeable_gee_duplicate_probe.R" "$src/patr7079.asc" \
  "$work/ref/draws346.csv" 1 "$work/first.csv"
Rscript "$p/gee_bootstrap_identity_probe.R" "$src/patr7079.asc" \
  "$work/ref/draws346.csv" "$work/ref/exchangeable_gee/fits.csv" \
  "$work/first.csv" "$work/sensitivity.csv"
```

Let m be the number of rows in a group after assembling the draw, q the
sum of squared Pearson residuals and s their sum. The two correlation
equations agree when all group sizes are equal.

- The group-weighted correlation divides the average of
  `(s²−q)/(m(m−1))` by the average of `q/m`.
- The pair-weighted correlation divides `sum(s²−q)/sum(m(m−1))` by
  `sum(q)/sum(m)`.

The probe compares every distinct-copy fit with its independent R reference
and the first merged group-weighted fit with R `gee`. It expands every
converged merged draw into long rows and rechecks both the correlation
and estimating scores by direct block solves.

| Group and moment rule | Successful | Invalid correlation | Iteration limit | LOGR SD among successes | Intercept SD among successes |
| --- | ---: | ---: | ---: | ---: | ---: |
| Distinct copies | 500 | 0 | 0 | 0.04188961 | 0.13906249 |
| Merged IDs, group weighting | 500 | 0 | 0 | 0.06655034 | 0.20096176 |
| Merged IDs, pair weighting | 337 | 161 | 2 | 0.10753829 | 0.29255067 |

With the same step tolerance of 1e−12, extending only the two iteration
limits from 100 to 1,000 updates lets draw 88 converge at step 110.
Draw 497 still fails. The conditional spread on these 338 draws becomes
0.10783939 and 0.29368839. This matches the historical usable count.
The two SEs differ and the historical implementation and stream remain
unidentified. Conditioning on successful solves changes the distribution.
The sensitivity results retain every status and never replace the
500-draw estimates or justify silently skipping failures.
