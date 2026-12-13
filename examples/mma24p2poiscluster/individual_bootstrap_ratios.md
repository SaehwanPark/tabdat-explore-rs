# Three Poisson bootstrap ratio lists for Vietnamese pharmacy visits

The [combined script](individual_bootstrap_ratios.td) follows lines 134–160 of
[the Chapter 24 program](https://cameron.econ.ucdavis.edu/mmabook/mma24p2poiscluster.do).
These are supplementary displays outside the printed table. Each divides
the original coefficient by its own whole-commune pairs bootstrap standard
error. The terminal lists the ten slopes in model order, followed by any
intercept and log variance. CLI JSON links each value to the underlying
[coefficient index](../../docs/reference/command-results.md#poisson-pairs-bootstrap-ratios).

| Display | Sample used for draws | Listed entries | LNHHEXP in log, B=50 | LNHHEXP in TabDat on precise DTA, B=500 |
| --- | --- | ---: | ---: | ---: |
| [Pooled](individual_pooled_bootstrap.md) `tpois` | 27,765 people, 194 communes | 11 | 1.66 | 1.608046 |
| [Conditional FE](individual_conditional_fe_bootstrap.md) `tpoisfe` | 27,671 people, 193 positive-total communes | 10 | −2.67 | −2.889526 |
| [Shared-gamma RE](individual_gamma_re_bootstrap.md) `tpoisre` | 27,765 people, 194 communes | 12 | −2.49 | −2.452977 |

The direction for LNHHEXP differs between the pooled and within-commune
comparisons. They use different assumptions about commune effects, and the
conditional likelihood excludes one all-zero commune. LNHHEXP is the
author's renaming of `lnhhinc`. These ratios alone supply no reference
distribution or causal interpretation. The last RE entry is log alpha,
so a zero there means alpha equals one. It cannot test for no heterogeneity.

Each component loads the prepared file, checks keys and the complete-case
rule, fits its own original model, and bootstraps with seed 10001, starting
a separate stream. Every whole-commune copy is distinct for FE and RE.
The SE uses the sample variance of 500 estimates with divisor 499.
Each prediction file uses the original fit. Run in fresh directories.
Earlier component exports persist if a later command fails.

## Reproduce and audit

From the repository root, build the CLI and put the original
[ASCII or DTA data](README.md#source-design-and-execution) and
[author log](https://cameron.econ.ucdavis.edu/mmabook/mma24p2poiscluster.txt)
in a separate directory. Use a new work directory for each version.
The optional development audit requires Python 3.10+ and R with `foreign`.

```sh
cargo build --locked --bin tabdat-explore-rs
bin="$PWD/target/debug/tabdat-explore-rs"
p="$PWD/examples/mma24p2poiscluster"
src=/absolute/path/to/originals
work=$(mktemp -d)
raw="$src/vietnam_ex2.dta"
Rscript "$p/dta_reference.R" "$raw" "$work/source.csv" --precise
for format in text json; do
  mkdir "$work/$format"
  cp "$work/source.csv" "$work/$format/vietnam_individual.csv"
  (cd "$work/$format" && "$bin" "--$format" -f "$p/individual_bootstrap_ratios.td" > "result.$format") || exit 1
done
python3 -B "$p/check_bootstrap_ratios.py" "$work" "$raw" "$src/mma24p2poiscluster.txt" --dta --refit
```

For ASCII set `raw="$src/vietnam_ex2.asc"`, replace the preparation command
with `python3 "$p/prepare.py" "$raw" "$work/source.csv"` and omit `--dta`.
Without `--refit`, the [auditor](check_bootstrap_ratios.py) expects already
generated component reference directories at `$work/{pooled,conditional_fe,gamma_re}/reference`.

## How the two comparisons work

The log sets `breps` to 50 and prints 50 replications for every parameter,
despite a comment mentioning 500. The checker validates the log hash and
each label, including `b_1cons` for log alpha. It propagates half of the last
printed unit of the numerator and denominator through division and checks
for overlap with the two-decimal display. All 33 historical cells pass.
This recovers the displayed calculation only. Historical draws, handling of
repeated group IDs, and original-point discrepancies in the component
audits remain separate questions.

For each source the native audit replays 290,500 ordered draws, compares
1,500 R refits, all three covariance matrices, bias, endpoints and original
predictions, then checks every terminal and JSON ratio. The quotient bound
is `1e-8 * max(1, abs(reference))` to allow small fit and standard-error
differences amplified by division. The largest absolute difference was
2.02e−12 on DTA and 5.52e−13 on ASCII. Prediction files matched byte for
byte between output modes. The original single-model JSON values and
exports also matched after removing the new ratio lists. No source files
or historical bootstrap samples are bundled.
