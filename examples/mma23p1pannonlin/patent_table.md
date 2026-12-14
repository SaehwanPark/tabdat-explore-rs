# Five estimates of the patent elasticity of R&D

[Run Table 23.1](patent_table.td) from MMA §23.3 (pp. 792–795).
The data cover 346 firms. All five methods model the expected **count**
of patents as an exponential function of log R&D. Equation (23.31) and the
[companion program](https://cameron.econ.ucdavis.edu/mmabook/mma23p1pannonlin.do)
use the count, despite the log-patents wording in the table note. Zero patent
counts enter as observed. The [log-patent figure](figure.md) is separate.

## Run from the repository root

Set `$src` to the folder with the three [pinned source files](inventory.md).
The run needs only `patr7079.asc`. The independent checks also read the
authors' program and execution log. Use a fresh directory for every run.

```sh
cargo build --locked --release --bin tabdat-explore-rs
bin="$PWD/target/release/tabdat-explore-rs"
p="$PWD/examples/mma23p1pannonlin"
work=$(mktemp -d)
sh "$p/prepare.sh" "$src/patr7079.asc" "$work/patents_decade.csv" --full-decade
(cd "$work" && "$bin" --json -f "$p/patent_table.td" > result.json)
cat "$work/patent_table.csv"
```

This takes several minutes and writes about 133 MB, mostly resampling
records. For a terminal report, repeat in a different fresh directory using
`--text`. The script constructs the full history before selecting 1975–79,
saves the selected `patents.csv` and fits all simple models with current
log R&D as the sole slope. `simple_terms` holds eight named covariance
reports. The [distributed-lag reports](distributed_lags.md) include the four
expanded fits, their uncertainty and their fitted means.
The final active relation and CSV both contain the five rows below.
No interactive step or external statistics package is needed to create the report.

## Interpret the estimates

| Model | Intercept | Elasticity | Panel SE | Bootstrap SE | Usual SE | Six-term sum | N |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| NLS | 2.52873 | 0.50847 | 0.05505 | 0.05842 | 0.01056 | — | 1,730 |
| Pooled Poisson | 1.71153 | 0.69293 | 0.04304 | 0.04925 | 0.00225 | 0.70404 | 1,730 |
| Exchangeable GEE | 2.06752 | 0.55953 | 0.03264 | 0.04189 | 0.00438 | 0.64212 | 1,730 |
| Gamma RE | 2.31270 | 0.34878 | 0.03323 | 0.11854 | 0.03323 | 0.63025 | 1,730 |
| Conditional FE | — | −0.03776 | 0.03255 | 0.10521 | 0.03255 | −0.05401 | 1,620 |

For pooled Poisson a 1% higher R&D level is associated with about 0.69%
more expected patents. The between-firm differences that contribute to this
result may reflect persistent firm characteristics. Conditional FE relies on
variation within firms. Its small negative estimate is imprecise under both
uncertainty calculations. These estimates alone cannot resolve endogeneity.

- **Panel SE.** The first three rows use independent-firm scores with
  the 346/345 correction. The last two use the model-based information
  SEs, as the program explains at lines 31–36. `panel_covariance` gives
  the actual convention. The gamma likelihood integrates a mean-one
  shared effect and estimates `lnalpha` jointly. Conditional FE has no
  common intercept and drops 22 zero-total firms.
- **Usual SE.** Independent Gaussian log-link GEE solves the NLS mean
  equations. The working dispersion is RSS/N. Poisson uses its likelihood
  information and exchangeable GEE uses fixed scale one and its working
  correlation. See [both GEE designs](gee_comparison.md).
- **Bootstrap SE.** The [four count-model workflows](bootstrap_matrices.md)
  and the [NLS resamples](exponential_nls_bootstrap.md) draw whole firms.
  Each draw has 346 copies, or 324 for FE, each with five years. Repeated
  copies receive distinct identities. All 500 draws per method must succeed.
  The SD uses one slope per replicate and denominator 499. Seed 10001
  starts a separate stream for each replicate as described in the linked
  guides. The four full samples share draws. FE uses its own eligible firms.
- **Six-term sum.** These are separate regressions of the count on current
  log R&D and its five lags. The panel, bootstrap and usual SE columns
  describe the simple slope only. Use the four `LincomResult` reports
  for SEs of the sums. NLS has no reported lag sum.

## Comparison with the first edition

The checks confirm 33 nonempty cells and both intentional blanks against
independent calculations. **24 of the 33** round to the printed values.

1. The NLS slope 0.508467 rounds to 0.508. The printed value is 0.509.
   The [authors' log](https://cameron.econ.ucdavis.edu/mmabook/mma23p1pannonlin.txt)
   gives 0.5084673. The printed NLS panel SE 0.055 agrees with the program.
2. Four bootstrap SEs differ. The historical slope SEs are 0.05413,
   0.04730, 0.10729, 0.11941 and 0.10670 in table order. All five round
   to the book. Only gamma RE also agrees for our draws. The historical
   PA/GEE table used **338 of 500** statistics. Its large gap remains
   unexplained. See [duplicate firm IDs and convergence](bootstrap_matrices.md#why-338-usable-values-matter).
   The normal RE fit with missing SEs is outside Table 23.1.
3. All four printed lag sums differ, including the sign of FE. The
   [2005 archive](https://cameron.econ.ucdavis.edu/mmabook/mma10252005.zip)
   and the individual downloads contain identical Chapter 23 program and log
   bytes. They specify no extra regressors and do not run the expanded
   regressions. The [separate audit](distributed_lags.md) keeps both sets of
   values visible. Exact reproduction of that row remains unresolved.

## Independent validation

With R 4.6.2, `gee` 4.13-30 and Python 3.10 or newer, run the checks from
the same shell. They regenerate the entire resampling stream outside TabDat
and fit all draws from the original data.

```sh
ref="$work/ref"
mkdir "$ref"
Rscript --vanilla "$p/decade_preparation_reference.R" "$src/patr7079.asc" "$ref/history"
Rscript --vanilla "$p/distributed_lags.R" "$ref/history/selected.csv" "$ref/lags"
for method in pooled_poisson gamma_re_poisson conditional_fe; do
  Rscript --vanilla "$p/${method}_reference.R" "$src/patr7079.asc" "$ref/$method"
done
Rscript --vanilla "$p/exchangeable_gee_reference.R" "$src/patr7079.asc" "$ref/gee"
Rscript --vanilla "$p/exponential_nls_reference.R" "$src/patr7079.asc" "$ref/nls"
for g in 346 324; do
  python3 -B "$p/conditional_bootstrap_draws.py" 10001 "$g" 500 "$g" "$ref/draws$g.csv"
done
for method in pooled conditional gamma_re exchangeable_gee exponential_nls; do
  g=346
  if [ "$method" = conditional ]; then g=324; fi
  Rscript --vanilla "$p/${method}_bootstrap_reference.R" "$src/patr7079.asc" \
    "$ref/draws$g.csv" "$ref/$method"
done
python3 -B "$p/check_patent_table.py" "$work" "$ref" "$src"
```

The [checker](check_patent_table.py) verifies all eight retained sample
and covariance reports, all 34 simple-model covariance entries and the
[lag and prediction checks](distributed_lags.md). It runs all five component
audits on 854,000 ordered firm selections and 2,500 fitted resamples.
The independent fits use profile NLS, GLMs, estimating equations and
integrated or conditional likelihoods. The absolute allowances of 1e−9
for estimates and 1e−10 for covariance plus 1e−10 relative cover separate
solvers and CSV precision. Printed-cell checks use three decimals separately.
Each column check identifies its own report and covariance. The [offline
tests](../../tests/mma23_distributed_lags.rs) use synthetic histories and
repeated slopes to test the reporting step. An incomplete 499-fit sample
stops publication. Existing files are protected, and earlier outputs remain
if a later step fails.

To verify text output too, set `$other` to a fresh directory and run
these commands after the two blocks above. The checker compares the final
display and all eleven exported files.

```sh
sh "$p/prepare.sh" "$src/patr7079.asc" "$other/patents_decade.csv" --full-decade
(cd "$other" && "$bin" --text -f "$p/patent_table.td" > result.text)
python3 -B "$p/check_patent_table.py" "$work" "$ref" "$src" --text "$other"
```
